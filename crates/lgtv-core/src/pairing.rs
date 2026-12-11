//! Registering with a TV (the SSAP handshake) and pairing (`-pair`).

use crate::config::{Device, add_macs, save_session_key};
use crate::lg_api::{
    JSON_LUNA_CLOSE_ALERT, JSON_LUNA_SET_WOL, LG_HANDSHAKE_NOTPAIRED_V3, LG_HANDSHAKE_PAIRED_V3,
};
use crate::setup::normalize_mac;
use crate::ssap::{SsapClient, SsapError, Timeouts, receive};
use serde_json::{Value, json};
use std::fmt;
use std::path::Path;

/// The `id` of the register message in the V3 manifests.
const REGISTER_ID: &str = "register_0";

/// How registering ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Registration {
    /// The stored key was accepted.
    KeyAccepted,
    /// The user accepted the prompt; the TV sent this new key.
    NewKey(String),
    /// The user rejected or cancelled the prompt, or the TV answered with an error.
    /// Holds the TV's error text (e.g. "403 too many pairing requests"), if any.
    Rejected(Option<String>),
    /// The prompt was shown but not answered within [`Timeouts::pairing_prompt`].
    PromptTimedOut,
}

/// The register message: with the key if there is one, else the prompt version.
fn handshake(key: &str) -> String {
    if key.is_empty() {
        LG_HANDSHAKE_NOTPAIRED_V3.to_string()
    } else {
        LG_HANDSHAKE_PAIRED_V3.replace("#CLIENTKEY#", key)
    }
}

/// Register on an open connection. With a valid stored key the TV accepts it
/// silently; without a key, or with a wrong one, the TV shows the pairing prompt and
/// this waits for the user.
///
/// Port of: LGTV Companion Service/web_os_client.cpp Impl() (choice of handshake),
/// onWinsockHandshake() (send), onRead() (`register_0` branch)
// PORT-NOTE: for a wrong key, C++ sends a second register without key on the same
// connection ("Pairing key was invalid. Re-pairing..."). Captured on a real TV
// (plan.md decision 2026-12-11): the TV already shows the prompt for the keyed
// register and answers the second one with "409 register already in progress",
// which C++ then treats as a rejection, so re-pairing fails. Here no second register
// is sent: a PROMPT answer means the prompt is on screen, and the following
// `registered` carries the new key.
pub async fn register(
    client: &mut SsapClient,
    stored_key: &str,
) -> Result<Registration, SsapError> {
    register_with_notice(client, stored_key, || {}).await
}

/// [`register`], calling `on_prompt` once when the TV shows the pairing prompt (so
/// `-setup` can tell the user to look at the TV). `impl FnOnce()` accepts any
/// closure that may be called once, like a templated callback parameter in C++.
pub async fn register_with_notice(
    client: &mut SsapClient,
    stored_key: &str,
    on_prompt: impl FnOnce(),
) -> Result<Registration, SsapError> {
    // In an Option so it can be taken out and called exactly once.
    let mut on_prompt = Some(on_prompt);
    let timeouts = client.timeouts();
    let mut replies = client.route(REGISTER_ID);
    client.send_text(handshake(stored_key)).await?;
    let mut prompt_shown = false;
    let result = loop {
        let limit = if prompt_shown {
            timeouts.pairing_prompt
        } else {
            timeouts.reply
        };
        let frame = match receive(&mut replies, limit).await {
            Ok(frame) => frame,
            Err(SsapError::ReplyTimeout) if prompt_shown => break Ok(Registration::PromptTimedOut),
            Err(error) => break Err(error),
        };
        match frame["type"].as_str() {
            Some("registered") => {
                // The stored key was accepted without a prompt.
                if !stored_key.is_empty() && !prompt_shown {
                    break Ok(Registration::KeyAccepted);
                }
                match frame["payload"]["client-key"].as_str() {
                    Some(new_key) => break Ok(Registration::NewKey(new_key.to_string())),
                    // PORT-NOTE: C++ carries on without a key in this case; treated
                    // here as registered (nothing to save).
                    None => break Ok(Registration::KeyAccepted),
                }
            }
            // C++ logs the TV's error text, or "User rejected or cancelled the
            // pairing prompt" when there is none.
            Some("error") => {
                let detail = frame["error"].as_str().filter(|text| !text.is_empty());
                break Ok(Registration::Rejected(detail.map(String::from)));
            }
            // The TV is showing the prompt ({"type":"response",
            // "payload":{"pairingType":"PROMPT"}}), with or without a (wrong) key:
            // wait for the user.
            _ => {
                prompt_shown = true;
                if let Some(notify) = on_prompt.take() {
                    notify();
                }
            }
        }
    };
    client.unroute(REGISTER_ID);
    result
}

/// Register with the stored key, as the C++ CLI does before every TV command: true
/// if the TV's first answer is "registered". Anything else (for a wrong key, the
/// TV's "PROMPT" answer) means the key isn't valid; unlike [`register`] this never
/// waits for the user. The caller then closes the connection.
///
/// Port of: LGTV Companion Console/Console.cpp SendRequest(), PowerOnDevice()
/// (register, first read, `type != "registered"` → "Invalid pairing key.")
pub async fn register_existing(client: &mut SsapClient, key: &str) -> Result<bool, SsapError> {
    let timeouts = client.timeouts();
    let mut replies = client.route(REGISTER_ID);
    let result = match client.send_text(handshake(key)).await {
        Ok(()) => receive(&mut replies, timeouts.reply).await,
        Err(error) => Err(error),
    };
    client.unroute(REGISTER_ID);
    Ok(result?["type"] == "registered")
}

/// Turn on "wake via network" on the TV (setting `wolwowlOnOff`), as the service
/// does right after pairing: create an alert whose close action changes the setting,
/// then close the alert. Returns whether both steps succeeded.
///
/// Port of: web_os_client.cpp onRead() (after a new key: enqueue JSON_LUNA_SET_WOL;
/// WORK_REQUEST branch: `luna_request` → JSON_LUNA_CLOSE_ALERT → `closeLunaAlert`)
pub async fn enable_wake_on_lan(client: &mut SsapClient) -> bool {
    let create: Value = serde_json::from_str(JSON_LUNA_SET_WOL).expect("valid JSON in lg_api");
    let Ok(reply) = client.request(create).await else {
        return false;
    };
    let payload = &reply["payload"];
    if reply["type"] != "response" || payload["returnValue"] != true {
        return false;
    }
    // "com.webos.service.apiadapter-1234" → "1234" (C++: text after the first '-')
    let Some(alert_id) = payload["alertId"]
        .as_str()
        .and_then(|id| id.split_once('-'))
        .map(|(_, rest)| rest)
        .filter(|rest| !rest.is_empty())
    else {
        return false;
    };
    let close_text = JSON_LUNA_CLOSE_ALERT.replace("#ARG#", alert_id);
    let Ok(close) = serde_json::from_str::<Value>(&close_text) else {
        return false;
    };
    matches!(client.request(close).await, Ok(reply) if reply["type"] == "response")
}

/// The request that returns the TV's network interfaces and their MACs (needs the
/// `READ_NETWORK_STATE` permission, which the V3 manifest has; checked on a real TV).
const URI_GETINFO: &str = "ssap://com.webos.service.connectionmanager/getinfo";

/// The TV's wired and Wi-Fi MACs in WinUI format, wired first; the Wi-Fi Direct
/// (`p2pInfo`) MAC is left out (plan.md decision 2026-12-11). Empty if the request
/// fails. New in the Rust port (`-pair`, `-setup`).
pub async fn tv_macs(client: &mut SsapClient) -> Vec<String> {
    let request = json!({ "type": "request", "uri": URI_GETINFO });
    let Ok(reply) = client.request(request).await else {
        return Vec::new();
    };
    if reply["type"] != "response" {
        return Vec::new();
    }
    let mut macs = Vec::new();
    for interface in ["wiredInfo", "wifiInfo"] {
        let mac = reply["payload"][interface]["macAddress"]
            .as_str()
            .and_then(normalize_mac);
        if let Some(mac) = mac
            && mac != "00:00:00:00:00:00"
            && !macs.contains(&mac)
        {
            macs.push(mac);
        }
    }
    macs
}

/// How `-pair` ended for one device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairReport {
    /// New key received and saved; `wake_on_lan_enabled` says whether turning on the
    /// TV's network-wake setting worked.
    /// `macs_added`: MACs from the TV that were missing in the device's list and have
    /// been added to the configuration file.
    Paired {
        wake_on_lan_enabled: bool,
        macs_added: Vec<String>,
    },
    /// The stored key was accepted (`macs_added` as for `Paired`).
    AlreadyPaired {
        macs_added: Vec<String>,
    },
    /// With the TV's error text, if it sent one.
    Rejected(Option<String>),
    PromptTimedOut,
}

#[derive(Debug)]
pub enum PairError {
    Ssap(SsapError),
    /// The TV paired, but the key could not be written to the configuration file.
    SaveKey(std::io::Error),
    /// The MACs from the TV could not be written to the configuration file.
    SaveMacs(std::io::Error),
}

impl fmt::Display for PairError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PairError::Ssap(error) => write!(f, "{error}"),
            PairError::SaveKey(error) => {
                write!(f, "Paired, but the pairing key could not be saved: {error}")
            }
            PairError::SaveMacs(error) => {
                write!(
                    f,
                    "Paired, but the MAC addresses could not be saved: {error}"
                )
            }
        }
    }
}

impl std::error::Error for PairError {}

// Lets `?` turn an `SsapError` into a `PairError` automatically.
impl From<SsapError> for PairError {
    fn from(error: SsapError) -> Self {
        PairError::Ssap(error)
    }
}

/// `-pair` for one device: connect, register (prompting if needed), save a new key
/// to `config_path`, turn on network wake on the TV, and add the TV's missing MACs.
pub async fn pair_device(
    device: &Device,
    config_path: &Path,
    timeouts: Timeouts,
) -> Result<PairReport, PairError> {
    let client = SsapClient::connect_device(device, timeouts).await?;
    pair_on(client, device, config_path).await
}

/// [`pair_device`] on an already open connection (tests connect to a mock TV).
pub async fn pair_on(
    mut client: SsapClient,
    device: &Device,
    config_path: &Path,
) -> Result<PairReport, PairError> {
    let report = match register(&mut client, &device.session_key).await? {
        Registration::KeyAccepted => PairReport::AlreadyPaired {
            macs_added: add_tv_macs(&mut client, device, config_path).await?,
        },
        Registration::Rejected(detail) => PairReport::Rejected(detail),
        Registration::PromptTimedOut => PairReport::PromptTimedOut,
        Registration::NewKey(key) => {
            save_session_key(config_path, &device.id, &key).map_err(PairError::SaveKey)?;
            let wake_on_lan_enabled = enable_wake_on_lan(&mut client).await;
            PairReport::Paired {
                wake_on_lan_enabled,
                macs_added: add_tv_macs(&mut client, device, config_path).await?,
            }
        }
    };
    client.close().await;
    Ok(report)
}

/// After a successful `-pair`: add the TV's MACs that the device doesn't have yet
/// (plan.md decision 2026-12-11). If the TV doesn't answer getinfo, nothing happens.
async fn add_tv_macs(
    client: &mut SsapClient,
    device: &Device,
    config_path: &Path,
) -> Result<Vec<String>, PairError> {
    let macs = tv_macs(client).await;
    if macs.is_empty() {
        return Ok(Vec::new());
    }
    add_macs(config_path, &device.id, &macs).map_err(PairError::SaveMacs)
}

/// A TV that `-setup` paired with; nothing has been saved yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupPairing {
    /// The key to save: the new one, or the stored one the TV accepted.
    pub key: String,
    /// True if the user accepted the prompt (a new key), false if the stored key
    /// was accepted.
    pub new_key: bool,
    /// Only tried after a new key (like `-pair`); false otherwise.
    pub wake_on_lan_enabled: bool,
    /// The TV's wired and Wi-Fi MACs ([`tv_macs`]); empty if it didn't answer.
    pub macs: Vec<String>,
}

/// How pairing in `-setup` ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetupPairReport {
    Paired(SetupPairing),
    /// With the TV's error text, if it sent one.
    Rejected(Option<String>),
    PromptTimedOut,
}

/// `-setup`: register with `stored_key` (empty for a new TV), turn on network wake
/// after a new key, and ask for the TV's MACs. Unlike [`pair_on`] nothing is
/// written: `-setup` saves the device only after pairing worked (plan.md decision
/// 2026-12-11). `on_prompt` is called when the TV shows the prompt.
pub async fn pair_for_setup(
    mut client: SsapClient,
    stored_key: &str,
    on_prompt: impl FnOnce(),
) -> Result<SetupPairReport, SsapError> {
    let (key, new_key) = match register_with_notice(&mut client, stored_key, on_prompt).await? {
        Registration::KeyAccepted => (stored_key.to_string(), false),
        Registration::NewKey(key) => (key, true),
        Registration::Rejected(detail) => {
            client.close().await;
            return Ok(SetupPairReport::Rejected(detail));
        }
        Registration::PromptTimedOut => {
            client.close().await;
            return Ok(SetupPairReport::PromptTimedOut);
        }
    };
    let wake_on_lan_enabled = new_key && enable_wake_on_lan(&mut client).await;
    let macs = tv_macs(&mut client).await;
    client.close().await;
    Ok(SetupPairReport::Paired(SetupPairing {
        key,
        new_key,
        wake_on_lan_enabled,
        macs,
    }))
}
