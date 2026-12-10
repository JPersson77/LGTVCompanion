//! Registering with a TV (the SSAP handshake) and pairing (`-pair`).

use crate::config::{Device, save_session_key};
use crate::lg_api::{
    JSON_LUNA_CLOSE_ALERT, JSON_LUNA_SET_WOL, LG_HANDSHAKE_NOTPAIRED_V3, LG_HANDSHAKE_PAIRED_V3,
};
use crate::ssap::{SsapClient, SsapError, Timeouts, receive};
use serde_json::Value;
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
            _ => prompt_shown = true,
        }
    };
    client.unroute(REGISTER_ID);
    result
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

/// How `-pair` ended for one device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairReport {
    /// New key received and saved; `wake_on_lan_enabled` says whether turning on the
    /// TV's network-wake setting worked.
    Paired {
        wake_on_lan_enabled: bool,
    },
    AlreadyPaired,
    /// With the TV's error text, if it sent one.
    Rejected(Option<String>),
    PromptTimedOut,
}

#[derive(Debug)]
pub enum PairError {
    Ssap(SsapError),
    /// The TV paired, but the key could not be written to the configuration file.
    SaveKey(std::io::Error),
}

impl fmt::Display for PairError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PairError::Ssap(error) => write!(f, "{error}"),
            PairError::SaveKey(error) => {
                write!(f, "Paired, but the pairing key could not be saved: {error}")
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
/// to `config_path` and turn on network wake on the TV.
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
        Registration::KeyAccepted => PairReport::AlreadyPaired,
        Registration::Rejected(detail) => PairReport::Rejected(detail),
        Registration::PromptTimedOut => PairReport::PromptTimedOut,
        Registration::NewKey(key) => {
            save_session_key(config_path, &device.id, &key).map_err(PairError::SaveKey)?;
            let wake_on_lan_enabled = enable_wake_on_lan(&mut client).await;
            PairReport::Paired {
                wake_on_lan_enabled,
            }
        }
    };
    client.close().await;
    Ok(report)
}
