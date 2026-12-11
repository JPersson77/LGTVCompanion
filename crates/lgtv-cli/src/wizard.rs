//! `-setup`: the interactive setup wizard (plan.md decisions 2026-12-11). Plain text
//! for people, not JSON: scan, choose or type a TV, pair, find its MACs, name it,
//! save; then offer another TV and (Windows) a restart of LGTV Companion.
//!
//! The steps that touch the network or the OS go through the [`Actions`] trait, so
//! the tests can run the whole dialogue against scripted answers. The decisions
//! (what to save, how to match existing devices) are in `lgtv-core`.

use crate::restart::{DaemonResult, ServiceResult};
use crate::{neighbour, restart};
use lgtv_core::config::{Config, Device};
use lgtv_core::discovery::{self, FoundTv};
use lgtv_core::pairing::{self, SetupPairReport, SetupPairing};
use lgtv_core::setup::{self, PairedDevice, SaveOutcome};
use lgtv_core::ssap::{SsapClient, SsapError, Timeouts};
use std::io::Write;
use std::net::Ipv4Addr;
use std::path::Path;
use tokio::io::{AsyncBufRead, AsyncBufReadExt};

/// The wizard's side effects. A trait is like a C++ abstract base class used as a
/// template parameter: [`Network`] is the real implementation, the tests have a
/// scripted one. (`async fn` in a trait works because it's only used with generics,
/// i.e. resolved at compile time, like a template.)
pub trait Actions {
    /// Search the network for TVs (5 seconds).
    async fn scan(&self) -> Vec<FoundTv>;
    /// The name of the TV at `ip`, if it answers the search.
    async fn tv_name(&self, ip: Ipv4Addr) -> Option<String>;
    /// `NewSockConnect` for a TV that isn't configured yet.
    async fn detect_ssl(&self, ip: Ipv4Addr) -> bool;
    /// Connect and pair; `on_prompt` is called when the TV shows the pairing prompt.
    async fn pair(
        &self,
        ip: Ipv4Addr,
        ssl: bool,
        stored_key: &str,
        on_prompt: impl FnOnce(),
    ) -> Result<SetupPairReport, SsapError>;
    /// The TV's MAC from the OS neighbour table (only for IPs on a local subnet).
    async fn neighbour_mac(&self, ip: Ipv4Addr) -> Option<String>;
    /// Whether there is a service and daemon to restart on this OS.
    fn can_restart(&self) -> bool;
    /// Restart them (see `-restart`).
    async fn restart(&self) -> Option<(ServiceResult, DaemonResult)>;
}

/// The real network, OS neighbour table and service manager.
pub struct Network;

impl Actions for Network {
    async fn scan(&self) -> Vec<FoundTv> {
        discovery::scan(discovery::LISTEN_TIME).await
    }

    async fn tv_name(&self, ip: Ipv4Addr) -> Option<String> {
        discovery::scan_one(ip, discovery::SCAN_ONE_TIME)
            .await
            .map(|tv| tv.name)
            .filter(|name| !name.is_empty())
    }

    async fn detect_ssl(&self, ip: Ipv4Addr) -> bool {
        setup::detect_ssl(ip).await
    }

    async fn pair(
        &self,
        ip: Ipv4Addr,
        ssl: bool,
        stored_key: &str,
        on_prompt: impl FnOnce(),
    ) -> Result<SetupPairReport, SsapError> {
        let client = SsapClient::connect_tv(&ip.to_string(), ssl, Timeouts::default()).await?;
        pairing::pair_for_setup(client, stored_key, on_prompt).await
    }

    async fn neighbour_mac(&self, ip: Ipv4Addr) -> Option<String> {
        // `?` on an Option: return None if the IP is on none of this PC's subnets.
        setup::local_subnet_mask(ip)?;
        // The lookup blocks (SendARP waits for an answer), so it runs on tokio's
        // thread pool for blocking work.
        tokio::task::spawn_blocking(move || neighbour::mac_for(ip))
            .await
            .unwrap_or(None)
    }

    fn can_restart(&self) -> bool {
        cfg!(windows)
    }

    async fn restart(&self) -> Option<(ServiceResult, DaemonResult)> {
        tokio::task::spawn_blocking(restart::restart_parts)
            .await
            .unwrap_or(None)
    }
}

/// What the wizard has saved so far; kept outside the wizard so it survives a
/// Ctrl+C (which drops the running wizard).
#[derive(Debug, Default)]
pub struct Progress {
    /// IDs of the devices saved or updated, in order.
    pub saved: Vec<String>,
}

/// The user ended the input (Ctrl+Z / Ctrl+D).
#[derive(Debug, PartialEq, Eq)]
pub struct Cancelled;

/// Run the wizard. `Err(Cancelled)` at end of input; otherwise `Ok`, whether or
/// not anything was saved (see `progress`).
pub async fn run<A: Actions, R: AsyncBufRead + Unpin, W: Write>(
    actions: &A,
    config_path: &Path,
    input: &mut R,
    out: &mut W,
    progress: &mut Progress,
) -> Result<(), Cancelled> {
    say(out, "LGTV Companion setup\n\n");
    say(
        out,
        &format!(
            "Searching for LG TVs on the network ({} seconds)...",
            discovery::LISTEN_TIME.as_secs()
        ),
    );
    let found = actions.scan().await;
    if found.is_empty() {
        say(
            out,
            "\nNo TVs found. Only TVs that are switched on answer.\n",
        );
    } else {
        say(out, &format!(" found {}\n", found.len()));
    }

    loop {
        let (ip, name_hint) = choose(&found, config_path, input, out).await?;
        setup_one(actions, config_path, ip, name_hint, input, out, progress).await?;
        say(out, "\n");
        if !ask_yes_no(input, out, "Set up another TV? [y/N]: ", false).await? {
            break;
        }
    }

    let Some(last) = progress.saved.last().cloned() else {
        return Ok(());
    };
    if actions.can_restart() {
        let question = "Restart LGTV Companion now to apply the changes? [Y/n]: ";
        if ask_yes_no(input, out, question, true).await? {
            if let Some((service, daemon)) = actions.restart().await {
                say(
                    out,
                    &format!("  {}\n  {}\n", service_line(service), daemon_line(daemon)),
                );
            }
        } else {
            say(out, "Run lgtvcli -restart later to apply the changes.\n");
        }
    }
    say(
        out,
        &format!("\nAll done! Try it: lgtvcli -screenoff {last}\n"),
    );
    Ok(())
}

/// Show the scan list (or nothing, if empty) and ask for a TV. Returns its IP and
/// the name from the scan, if it was one of the listed TVs.
async fn choose<R: AsyncBufRead + Unpin, W: Write>(
    found: &[FoundTv],
    config_path: &Path,
    input: &mut R,
    out: &mut W,
) -> Result<(Ipv4Addr, Option<String>), Cancelled> {
    say(out, "\n");
    if found.is_empty() {
        loop {
            let answer = ask(input, out, "IP address of the TV: ").await?;
            match setup::parse_ip(&answer) {
                Some(ip) => return Ok((ip, None)),
                None if answer.is_empty() => {}
                None => say(out, "That is not a valid IP address.\n"),
            }
        }
    }

    // Read again each time: a TV saved in the previous round is marked now.
    let config = Config::load(config_path).unwrap_or_default();
    say(out, &scan_list(found, &config.devices));
    say(out, "\n");
    let range = if found.len() == 1 {
        "1".to_string()
    } else {
        format!("1-{}", found.len())
    };
    let name_of = |ip: Ipv4Addr| {
        found
            .iter()
            .find(|tv| tv.ip == ip)
            .map(|tv| tv.name.clone())
            .filter(|name| !name.is_empty())
    };
    loop {
        let question = format!("Choose a TV ({range}), or type an IP address: ");
        let answer = ask(input, out, &question).await?;
        if answer.is_empty() {
            continue;
        }
        if let Ok(number) = answer.parse::<usize>()
            && (1..=found.len()).contains(&number)
        {
            let ip = found[number - 1].ip;
            return Ok((ip, name_of(ip)));
        }
        if let Some(ip) = setup::parse_ip(&answer) {
            return Ok((ip, name_of(ip)));
        }
        say(
            out,
            &format!(
                "Please enter a number from 1 to {}, or an IP address.\n",
                found.len()
            ),
        );
    }
}

/// The numbered list of found TVs, in aligned columns: name, IP, model and, for a
/// TV already in the configuration, "configured as DeviceN".
fn scan_list(found: &[FoundTv], devices: &[Device]) -> String {
    let name_width = found
        .iter()
        .map(|tv| tv.name.chars().count())
        .max()
        .unwrap_or(0);
    let model_width = found
        .iter()
        .map(|tv| tv.model.chars().count())
        .max()
        .unwrap_or(0);
    let number_width = found.len().to_string().len();
    let mut text = String::new();
    for (index, tv) in found.iter().enumerate() {
        let ip = tv.ip.to_string();
        let configured = devices
            .iter()
            .find(|device| device.ip.trim() == ip)
            .map(|device| format!("configured as {}", device.id))
            .unwrap_or_default();
        let line = format!(
            "  {:>number_width$}  {:<name_width$}  {:<15}  {:<model_width$}  {}",
            index + 1,
            tv.name,
            ip,
            tv.model,
            configured,
        );
        text.push_str(line.trim_end());
        text.push('\n');
    }
    text
}

/// Pair with one TV and save it. Failures are reported and end this TV only
/// (`Ok`); only the end of input stops the wizard.
async fn setup_one<A: Actions, R: AsyncBufRead + Unpin, W: Write>(
    actions: &A,
    config_path: &Path,
    ip: Ipv4Addr,
    name_hint: Option<String>,
    input: &mut R,
    out: &mut W,
    progress: &mut Progress,
) -> Result<(), Cancelled> {
    say(out, "\n");
    let Ok(config) = Config::load(config_path) else {
        say(
            out,
            "✗ Could not load the configuration file. Nothing was saved.\n",
        );
        return Ok(());
    };
    // A configured TV is re-paired with its own key and keeps its NewSockConnect
    let existing = config
        .devices
        .iter()
        .find(|device| device.ip.trim() == ip.to_string())
        .cloned();
    let known_name = existing
        .as_ref()
        .map(|device| device.name.clone())
        .filter(|name| !name.is_empty())
        .or(name_hint);
    let header = match (&known_name, &existing) {
        (Some(name), Some(device)) => format!("Pairing with {name} ({ip}, {})", device.id),
        (Some(name), None) => format!("Pairing with {name} ({ip})"),
        (None, Some(device)) => format!("Pairing with {ip} ({})", device.id),
        (None, None) => format!("Pairing with {ip}"),
    };
    say(out, &format!("{header}\n"));

    let stored_key = existing
        .as_ref()
        .map(|device| device.session_key.clone())
        .unwrap_or_default();
    let known_ssl = existing.as_ref().map(|device| device.ssl);
    let prompt_seconds = Timeouts::default().pairing_prompt.as_secs();

    // The name lookup (up to 3 s, only for a typed IP) runs while pairing.
    // `tokio::join!` waits for both, like two std::async calls and two get()s.
    let name_lookup = async {
        match &known_name {
            Some(name) => name.clone(),
            None => actions
                .tv_name(ip)
                .await
                .unwrap_or_else(|| format!("LG TV {ip}")),
        }
    };
    let pair = async {
        let ssl = match known_ssl {
            Some(ssl) => ssl,
            None => actions.detect_ssl(ip).await,
        };
        let notice = || {
            say(
                out,
                &format!(
                    "  → Accept the prompt on the TV screen (waiting up to {prompt_seconds} seconds)\n"
                ),
            )
        };
        (ssl, actions.pair(ip, ssl, &stored_key, notice).await)
    };
    let (default_name, (ssl, report)) = tokio::join!(name_lookup, pair);

    let pairing = match report {
        Ok(SetupPairReport::Paired(pairing)) => pairing,
        Ok(SetupPairReport::Rejected(detail)) => {
            let detail = detail.map(|d| format!(" ({d})")).unwrap_or_default();
            say(
                out,
                &format!("  ✗ Pairing was rejected on the TV{detail}. Nothing was saved.\n"),
            );
            return Ok(());
        }
        Ok(SetupPairReport::PromptTimedOut) => {
            say(
                out,
                &format!(
                    "  ✗ No response to the pairing prompt within {prompt_seconds} seconds. \
                     Nothing was saved.\n"
                ),
            );
            return Ok(());
        }
        Err(error) => {
            say(
                out,
                &format!("  ✗ {} Nothing was saved.\n", sentence(&error.to_string())),
            );
            return Ok(());
        }
    };
    say(out, &paired_lines(&pairing));

    let macs = find_macs(actions, ip, &pairing, existing.as_ref(), input, out).await?;

    say(out, "\n");
    let answer = ask(input, out, &format!("Name for this TV [{default_name}]: ")).await?;
    let name = if answer.is_empty() {
        default_name
    } else {
        answer
    };

    let tv = PairedDevice {
        ip,
        macs,
        name: name.clone(),
        key: pairing.key,
        ssl,
    };
    match setup::save_paired_device(config_path, &tv) {
        Ok(SaveOutcome::Added(id)) => {
            say(out, &format!("✓ Saved as {id} \"{name}\"\n"));
            progress.saved.push(id);
        }
        Ok(SaveOutcome::Updated(id)) => {
            say(out, &format!("✓ Updated {id}\n"));
            progress.saved.push(id);
        }
        Ok(SaveOutcome::IpInUse(id)) => say(
            out,
            &format!("✗ The IP address is already used by {id}. Nothing was saved.\n"),
        ),
        Err(error) => say(
            out,
            &format!("✗ {} Nothing was saved.\n", sentence(&error.to_string())),
        ),
    }
    Ok(())
}

/// "✓ Paired" (plus the Wake-on-LAN result) or "✓ Already paired".
fn paired_lines(pairing: &SetupPairing) -> String {
    if !pairing.new_key {
        return "  ✓ Already paired\n".to_string();
    }
    let wake = if pairing.wake_on_lan_enabled {
        "  ✓ Wake-on-LAN enabled on the TV\n"
    } else {
        "  ! Could not enable Wake-on-LAN on the TV.\n"
    };
    format!("  ✓ Paired\n{wake}")
}

/// The TV's MACs (plan.md decision 2026-12-11): from the TV, else those already in
/// the configuration (a configured TV), else the neighbour table, else asked.
async fn find_macs<A: Actions, R: AsyncBufRead + Unpin, W: Write>(
    actions: &A,
    ip: Ipv4Addr,
    pairing: &SetupPairing,
    existing: Option<&Device>,
    input: &mut R,
    out: &mut W,
) -> Result<Vec<String>, Cancelled> {
    let mut macs = pairing.macs.clone();
    if macs.is_empty()
        && let Some(device) = existing
    {
        macs = device
            .mac_addresses
            .iter()
            .filter_map(|mac| setup::normalize_mac(mac))
            .collect();
    }
    if macs.is_empty()
        && let Some(mac) = actions
            .neighbour_mac(ip)
            .await
            .and_then(|m| setup::normalize_mac(&m))
    {
        macs.push(mac);
    }
    if !macs.is_empty() {
        let label = if macs.len() == 1 {
            "MAC address"
        } else {
            "MAC addresses"
        };
        say(out, &format!("  ✓ {label} {}\n", macs.join(", ")));
        return Ok(macs);
    }
    loop {
        let answer = ask(input, out, "  MAC address of the TV: ").await?;
        if let Some(mac) = setup::normalize_mac(&answer) {
            return Ok(vec![mac]);
        }
        if !answer.is_empty() {
            say(out, "  That is not a valid MAC address.\n");
        }
    }
}

fn service_line(result: ServiceResult) -> &'static str {
    match result {
        ServiceResult::Restarted => "✓ Service restarted",
        ServiceResult::NotInstalled => "✗ The LGTV Companion service is not installed.",
        ServiceResult::Failed => "✗ The LGTV Companion service could not be restarted.",
        ServiceResult::TimedOut => {
            "✗ The LGTV Companion service could not be stopped within 30 seconds."
        }
    }
}

fn daemon_line(result: DaemonResult) -> &'static str {
    match result {
        DaemonResult::Restarted => "✓ Daemon restarted",
        DaemonResult::Started => "✓ Daemon started",
        DaemonResult::Failed => "✗ The LGTV Companion daemon could not be started.",
    }
}

/// `text` ending with a full stop (error texts end with or without one).
fn sentence(text: &str) -> String {
    let text = text.trim_end();
    if text.ends_with('.') {
        text.to_string()
    } else {
        format!("{text}.")
    }
}

/// Write and flush; errors (e.g. a closed pipe) are ignored, like elsewhere in lgtvcli.
fn say(out: &mut impl Write, text: &str) {
    let _ = out.write_all(text.as_bytes());
    let _ = out.flush();
}

/// Show `question` and read one line, trimmed. End of input → `Cancelled`.
async fn ask<R: AsyncBufRead + Unpin, W: Write>(
    input: &mut R,
    out: &mut W,
    question: &str,
) -> Result<String, Cancelled> {
    say(out, question);
    let mut line = String::new();
    match input.read_line(&mut line).await {
        Ok(0) | Err(_) => Err(Cancelled),
        Ok(_) => Ok(line.trim().to_string()),
    }
}

/// A yes/no question; Enter gives `default`.
async fn ask_yes_no<R: AsyncBufRead + Unpin, W: Write>(
    input: &mut R,
    out: &mut W,
    question: &str,
    default: bool,
) -> Result<bool, Cancelled> {
    loop {
        let answer = ask(input, out, question).await?.to_lowercase();
        match answer.as_str() {
            "" => return Ok(default),
            "y" | "yes" => return Ok(true),
            "n" | "no" => return Ok(false),
            _ => say(out, "Please answer y or n.\n"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::cell::RefCell;
    use std::collections::VecDeque;

    const WIRED: &str = "AA:BB:CC:DD:EE:01";
    const WIFI: &str = "AA:BB:CC:DD:EE:02";

    /// Scripted answers for the wizard's side effects; records the pair calls.
    struct Script {
        found: Vec<FoundTv>,
        tv_name: Option<String>,
        ssl: bool,
        /// Whether the TV shows the prompt during pairing.
        prompt: bool,
        pair_results: RefCell<VecDeque<Result<SetupPairReport, SsapError>>>,
        pair_calls: RefCell<Vec<(Ipv4Addr, bool, String)>>,
        neighbour: Option<String>,
        can_restart: bool,
    }

    impl Script {
        fn new(found: Vec<FoundTv>, results: Vec<Result<SetupPairReport, SsapError>>) -> Self {
            Script {
                found,
                tv_name: None,
                ssl: true,
                prompt: true,
                pair_results: RefCell::new(results.into()),
                pair_calls: RefCell::default(),
                neighbour: None,
                can_restart: false,
            }
        }
    }

    impl Actions for Script {
        async fn scan(&self) -> Vec<FoundTv> {
            self.found.clone()
        }
        async fn tv_name(&self, _ip: Ipv4Addr) -> Option<String> {
            self.tv_name.clone()
        }
        async fn detect_ssl(&self, _ip: Ipv4Addr) -> bool {
            self.ssl
        }
        async fn pair(
            &self,
            ip: Ipv4Addr,
            ssl: bool,
            stored_key: &str,
            on_prompt: impl FnOnce(),
        ) -> Result<SetupPairReport, SsapError> {
            self.pair_calls
                .borrow_mut()
                .push((ip, ssl, stored_key.to_string()));
            if self.prompt {
                on_prompt();
            }
            self.pair_results
                .borrow_mut()
                .pop_front()
                .expect("unexpected pair call")
        }
        async fn neighbour_mac(&self, _ip: Ipv4Addr) -> Option<String> {
            self.neighbour.clone()
        }
        fn can_restart(&self) -> bool {
            self.can_restart
        }
        async fn restart(&self) -> Option<(ServiceResult, DaemonResult)> {
            Some((ServiceResult::Restarted, DaemonResult::Restarted))
        }
    }

    fn tv(ip: [u8; 4], name: &str, model: &str) -> FoundTv {
        FoundTv {
            ip: Ipv4Addr::from(ip),
            name: name.into(),
            model: model.into(),
            udn: String::new(),
        }
    }

    fn paired(key: &str, new_key: bool, macs: &[&str]) -> Result<SetupPairReport, SsapError> {
        Ok(SetupPairReport::Paired(SetupPairing {
            key: key.into(),
            new_key,
            wake_on_lan_enabled: new_key,
            macs: macs.iter().map(|m| m.to_string()).collect(),
        }))
    }

    /// A config file in its own temporary folder, removed when dropped.
    struct TempConfig(std::path::PathBuf);
    impl TempConfig {
        fn new(name: &str, contents: Option<Value>) -> Self {
            let dir =
                std::env::temp_dir().join(format!("lgtvc-wizard-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            if let Some(contents) = contents {
                std::fs::write(dir.join("config.json"), contents.to_string()).unwrap();
            }
            TempConfig(dir)
        }
        fn path(&self) -> std::path::PathBuf {
            self.0.join("config.json")
        }
        fn read(&self) -> Value {
            serde_json::from_slice(&std::fs::read(self.path()).unwrap()).unwrap()
        }
    }
    impl Drop for TempConfig {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn living_room() -> Value {
        json!({
            "Device1": {"IP": "192.168.1.56", "MAC": [WIRED], "Name": "OLED65CX6LA",
                        "SessionKey": "STOREDKEY", "NewSockConnect": false},
            "LGTV Companion": {"Version": 3}
        })
    }

    /// Run the wizard with `typed` as the user's input; returns the result and the
    /// text shown.
    async fn wizard(
        script: &Script,
        config: &TempConfig,
        typed: &str,
        progress: &mut Progress,
    ) -> (Result<(), Cancelled>, String) {
        let mut input = typed.as_bytes();
        let mut out = Vec::new();
        let result = run(script, &config.path(), &mut input, &mut out, progress).await;
        (result, String::from_utf8(out).unwrap())
    }

    /// The agreed mock-up, end to end: the line breaks after each answer come from
    /// the terminal's echo, so they're missing here.
    #[tokio::test]
    async fn new_tv_as_in_the_mockup() {
        let config = TempConfig::new("mockup", Some(living_room()));
        let mut script = Script::new(
            vec![
                tv([192, 168, 1, 56], "OLED65CX6LA", "OLED65CX6LA"),
                tv([192, 168, 1, 70], "Bedroom TV", "43UN7300"),
            ],
            vec![paired(
                "NEWKEY",
                true,
                &[WIRED.replace("01", "11").as_str(), WIFI],
            )],
        );
        script.can_restart = true;
        let mut progress = Progress::default();
        let (result, shown) = wizard(&script, &config, "2\n\nn\n\n", &mut progress).await;
        assert_eq!(result, Ok(()));
        assert_eq!(
            shown,
            "LGTV Companion setup\n\
             \n\
             Searching for LG TVs on the network (5 seconds)... found 2\n\
             \n\
             \x20 1  OLED65CX6LA  192.168.1.56     OLED65CX6LA  configured as Device1\n\
             \x20 2  Bedroom TV   192.168.1.70     43UN7300\n\
             \n\
             Choose a TV (1-2), or type an IP address: \n\
             Pairing with Bedroom TV (192.168.1.70)\n\
             \x20 → Accept the prompt on the TV screen (waiting up to 60 seconds)\n\
             \x20 ✓ Paired\n\
             \x20 ✓ Wake-on-LAN enabled on the TV\n\
             \x20 ✓ MAC addresses AA:BB:CC:DD:EE:11, AA:BB:CC:DD:EE:02\n\
             \n\
             Name for this TV [Bedroom TV]: \
             ✓ Saved as Device2 \"Bedroom TV\"\n\
             \n\
             Set up another TV? [y/N]: \
             Restart LGTV Companion now to apply the changes? [Y/n]: \
             \x20 ✓ Service restarted\n\
             \x20 ✓ Daemon restarted\n\
             \n\
             All done! Try it: lgtvcli -screenoff Device2\n"
        );
        assert_eq!(progress.saved, ["Device2"]);
        let saved = config.read();
        assert_eq!(saved["Device2"]["SessionKey"], "NEWKEY");
        assert_eq!(saved["Device2"]["MAC"], json!(["AA:BB:CC:DD:EE:11", WIFI]));
        assert_eq!(saved["Device2"]["NewSockConnect"], true);
        assert_eq!(
            *script.pair_calls.borrow(),
            [(Ipv4Addr::new(192, 168, 1, 70), true, String::new())]
        );
    }

    /// A configured TV: its stored key and NewSockConnect are used, no prompt; the
    /// name can be changed; missing MACs are added.
    #[tokio::test]
    async fn configured_tv_is_repaired_and_updated() {
        let config = TempConfig::new("configured", Some(living_room()));
        let mut script = Script::new(
            vec![tv([192, 168, 1, 56], "OLED65CX6LA", "OLED65CX6LA")],
            vec![paired("STOREDKEY", false, &[WIRED, WIFI])],
        );
        script.prompt = false;
        let mut progress = Progress::default();
        let typed = "5\n1\nLiving room\nno\n";
        let (result, shown) = wizard(&script, &config, typed, &mut progress).await;
        assert_eq!(result, Ok(()));
        assert!(shown.contains("Please enter a number from 1 to 1, or an IP address.\n"));
        assert!(shown.contains("Choose a TV (1), or type an IP address: "));
        assert!(shown.contains(
            "Pairing with OLED65CX6LA (192.168.1.56, Device1)\n  ✓ Already paired\n  ✓ MAC addresses"
        ));
        assert!(shown.contains("Name for this TV [OLED65CX6LA]: ✓ Updated Device1\n"));
        // No restart question where there's nothing to restart
        assert!(shown.ends_with("[y/N]: \nAll done! Try it: lgtvcli -screenoff Device1\n"));
        assert_eq!(
            *script.pair_calls.borrow(),
            [(
                Ipv4Addr::new(192, 168, 1, 56),
                false,
                "STOREDKEY".to_string()
            )]
        );
        let device = &config.read()["Device1"];
        assert_eq!(device["Name"], "Living room");
        assert_eq!(device["MAC"], json!([WIRED, WIFI]));
    }

    /// Nothing found: the IP is asked (until valid); a rejected prompt saves nothing
    /// and the user can try another TV.
    #[tokio::test]
    async fn typed_ip_rejected_then_another_tv() {
        let config = TempConfig::new("rejected", None);
        let mut script = Script::new(
            vec![],
            vec![
                Ok(SetupPairReport::Rejected(Some(
                    "403 User rejected pairing".into(),
                ))),
                Ok(SetupPairReport::PromptTimedOut),
            ],
        );
        script.tv_name = Some("Kitchen".into());
        let mut progress = Progress::default();
        let typed = "10.0.0\n10.0.0.5\ny\n10.0.0.6\n\n";
        let (result, shown) = wizard(&script, &config, typed, &mut progress).await;
        assert_eq!(result, Ok(()));
        assert!(shown.contains(
            "(5 seconds)...\nNo TVs found. Only TVs that are switched on answer.\n\nIP address of the TV: "
        ));
        assert!(shown.contains("That is not a valid IP address.\n"));
        // The name of a typed IP is looked up while pairing, so the header has none
        assert!(shown.contains("Pairing with 10.0.0.5\n"));
        assert!(shown.contains(
            "  ✗ Pairing was rejected on the TV (403 User rejected pairing). Nothing was saved.\n"
        ));
        assert!(shown.contains(
            "  ✗ No response to the pairing prompt within 60 seconds. Nothing was saved.\n"
        ));
        assert!(shown.ends_with("Set up another TV? [y/N]: "));
        assert!(progress.saved.is_empty());
        assert!(!config.path().exists());
    }

    /// No MAC from the TV or the neighbour table: asked until valid. The name comes
    /// from the search for a typed IP.
    #[tokio::test]
    async fn mac_is_asked_when_unknown() {
        let config = TempConfig::new("mac", None);
        let mut script = Script::new(vec![], vec![paired("KEY", true, &[])]);
        script.tv_name = Some("Kitchen".into());
        let mut progress = Progress::default();
        let typed = "10.0.0.5\nzz:zz\naa-bb-cc-dd-ee-0f\n\n\n";
        let (result, shown) = wizard(&script, &config, typed, &mut progress).await;
        assert_eq!(result, Ok(()));
        assert!(shown.contains(
            "  MAC address of the TV:   That is not a valid MAC address.\n  MAC address of the TV: "
        ));
        assert!(shown.contains("Name for this TV [Kitchen]: ✓ Saved as Device1 \"Kitchen\"\n"));
        assert_eq!(
            config.read()["Device1"]["MAC"],
            json!(["AA:BB:CC:DD:EE:0F"])
        );
    }

    /// The neighbour table fills in a MAC the TV didn't report.
    #[tokio::test]
    async fn mac_from_neighbour_table() {
        let config = TempConfig::new("neighbour", None);
        let mut script = Script::new(vec![], vec![paired("KEY", true, &[])]);
        script.neighbour = Some("aa-bb-cc-dd-ee-0f".into());
        let mut progress = Progress::default();
        let (_, shown) = wizard(&script, &config, "10.0.0.5\n\n\n", &mut progress).await;
        assert!(shown.contains("  ✓ MAC address AA:BB:CC:DD:EE:0F\n"));
        assert!(shown.contains("Name for this TV [LG TV 10.0.0.5]: "));
        assert_eq!(progress.saved, ["Device1"]);
    }

    #[tokio::test]
    async fn connection_errors_save_nothing() {
        let config = TempConfig::new("error", None);
        let script = Script::new(vec![], vec![Err(SsapError::ConnectTimeout)]);
        let mut progress = Progress::default();
        let (_, shown) = wizard(&script, &config, "10.0.0.5\n\n", &mut progress).await;
        assert!(
            shown.contains("  ✗ Could not connect to the device: timed out. Nothing was saved.\n")
        );
        assert!(progress.saved.is_empty());
    }

    /// End of input at any question cancels; what was saved before stays saved.
    #[tokio::test]
    async fn end_of_input_cancels() {
        let config = TempConfig::new("eof", None);
        let script = Script::new(vec![tv([10, 0, 0, 5], "TV", "M")], vec![]);
        let mut progress = Progress::default();
        let (result, _) = wizard(&script, &config, "", &mut progress).await;
        assert_eq!(result, Err(Cancelled));

        let script = Script::new(vec![], vec![paired("KEY", true, &[WIRED])]);
        let (result, _) = wizard(&script, &config, "10.0.0.5\n\n", &mut progress).await;
        assert_eq!(result, Err(Cancelled));
        assert_eq!(progress.saved, ["Device1"]);
    }

    #[test]
    fn list_columns() {
        let found = [
            tv([10, 0, 0, 5], "A", "LONGMODEL"),
            tv([192, 168, 100, 200], "Longer name", "M"),
        ];
        assert_eq!(
            scan_list(&found, &[]),
            "  1  A            10.0.0.5         LONGMODEL\n\
             \x20 2  Longer name  192.168.100.200  M\n"
        );
    }

    #[test]
    fn sentences() {
        assert_eq!(
            sentence("No response from the device."),
            "No response from the device."
        );
        assert_eq!(
            sentence("refused (os error 10061)"),
            "refused (os error 10061)."
        );
    }
}
