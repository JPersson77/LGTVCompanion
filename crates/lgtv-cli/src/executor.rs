//! Running parsed commands against the configured TVs.
//!
//! Behind the [`Executor`] trait so that, later, commands can be sent through the
//! service when it is running instead of connecting to the TV directly
//! (CLAUDE.md improvement 3). A Rust trait is like a C++ abstract base class with
//! only pure virtual functions.

use crate::{neighbour, restart};
use lgtv_core::button::{self, ButtonResult};
use lgtv_core::command::{Command, ParsedCommand};
use lgtv_core::config::{Config, Device};
use lgtv_core::discovery::{self, FoundTv};
use lgtv_core::pairing::{self, PairReport};
use lgtv_core::power::{self, OffAction, OffOutcome, PowerOnOutcome};
use lgtv_core::session::{self, LunaResult, Outcome};
use lgtv_core::setup::{self, AddError, AddOutcome, AddRequest};
use lgtv_core::ssap::Timeouts;
use serde_json::{Map, Value, json};
use std::path::Path;
use std::time::Duration;
use tokio::task::JoinSet;

pub trait Executor {
    /// Run a command that talks to TVs and return the JSON text to print.
    /// `async fn`: calling it returns a future; `.await` runs it to completion.
    async fn execute(&mut self, parsed: &ParsedCommand) -> String;
}

/// Connects to the TVs directly.
pub struct DirectExecutor<'a> {
    // `'a` is a lifetime: the executor borrows the config (and its path) and must not
    // outlive them.
    config: &'a Config,
    /// Where `config` was loaded from; `-pair` writes new keys there.
    config_path: &'a Path,
}

impl<'a> DirectExecutor<'a> {
    pub fn new(config: &'a Config, config_path: &'a Path) -> Self {
        DirectExecutor {
            config,
            config_path,
        }
    }

    /// Port of: LGTV Companion Console/Console.cpp ProcessEvent()
    async fn for_each_device(&self, command: &Command, selectors: &[String]) -> String {
        let devices = self.config.select_devices(selectors);
        if devices.is_empty() {
            // PORT-NOTE: typo ("Mo") kept from C++, scripts may match on it.
            return json!({ "error": "Mo matching devices." }).to_string();
        }
        // `Map` keeps its keys sorted, so the output order doesn't depend on the
        // order in which the devices finish.
        let mut response = Map::new();
        if let Some(job) = tv_job(command, self.config) {
            // PORT-NOTE: C++ CLI handles the devices one after the other (and, for
            // power-on, because `bTerminateThread` is never reset, only the first
            // one gets magic packets). Like the service, all selected devices run
            // at once (plan.md decisions 2026-12-09, M5, M6, M7).
            // A JoinSet is a group of tasks running side by side on the runtime,
            // like a list of std::future you wait on in completion order.
            let mut tasks = JoinSet::new();
            for device in devices {
                // Each task gets its own copy of the device: a spawned task may
                // outlive this function, so it can't borrow from `self`.
                let device = device.clone();
                let job = job.clone();
                tasks.spawn(async move {
                    let result = match job {
                        TvJob::PowerOn(timeout) => power_on(&device, timeout).await,
                        TvJob::Off(action) => power_off(&device, action).await,
                        TvJob::Request(message) => request(&device, &message).await,
                        TvJob::Luna(messages) => luna(&device, &messages).await,
                        TvJob::Button(name) => press(&device, &name).await,
                    };
                    (device.id, result)
                });
            }
            while let Some(joined) = tasks.join_next().await {
                let (id, result) = joined.expect("device task panicked");
                response.insert(id, result);
            }
        } else if *command == Command::Pair {
            // One device at a time, so two TVs never show prompts at once
            // (plan.md decision 2026-12-11).
            for device in devices {
                let result = pair(device, self.config_path).await;
                response.insert(device.id.clone(), result);
            }
        } else {
            // Not a TV command (those are handled before devices are selected).
            for device in devices {
                response.insert(device.id.clone(), execute_on(command, device));
            }
        }
        Value::Object(response).to_string()
    }
}

impl Executor for DirectExecutor<'_> {
    async fn execute(&mut self, parsed: &ParsedCommand) -> String {
        match &parsed.command {
            // Not about configured devices: runs once, whatever the selectors
            Command::Scan => {
                let found = discovery::scan(discovery::LISTEN_TIME).await;
                let macs = current_macs(&found).await;
                scan_result(&found, &macs, self.config).to_string()
            }
            // Blocks while the service stops (up to 30 s), so it runs on tokio's
            // thread pool for blocking work.
            Command::Restart => tokio::task::spawn_blocking(restart::restart)
                .await
                .expect("restart task panicked")
                .to_string(),
            Command::AddDevice { ip, mac, name } => {
                let request = AddRequest {
                    ip: *ip,
                    mac: mac.clone(),
                    name: name.clone(),
                };
                let outcome =
                    setup::add_device(self.config_path, request, neighbour::mac_for).await;
                add_device_result(outcome).to_string()
            }
            command => self.for_each_device(command, &parsed.devices).await,
        }
    }
}

/// `PowerOnTimeOut` (already clamped to 5-100 by the config reader) as a duration.
fn power_on_timeout(config: &Config) -> Duration {
    Duration::from_secs(u64::try_from(config.power_on_timeout).unwrap_or(0))
}

/// The MAC each TV uses now, from the neighbour table (same order as `found`). The
/// lookups block (Windows may send an ARP request), so they run on tokio's blocking
/// threads, all at once.
async fn current_macs(found: &[FoundTv]) -> Vec<Option<String>> {
    // `spawn_blocking` runs a plain (non-async) function on a separate thread pool,
    // like std::async(std::launch::async, …); awaiting its handle gets the result.
    let lookups: Vec<_> = found
        .iter()
        .map(|tv| {
            let ip = tv.ip;
            tokio::task::spawn_blocking(move || neighbour::mac_for(ip))
        })
        .collect();
    let mut macs = Vec::new();
    for lookup in lookups {
        macs.push(lookup.await.unwrap_or(None));
    }
    macs
}

/// The `-scan` output: `{"devices":[{"ip","name","model","udn","mac","device"}]}`.
/// `mac` (WinUI format) is left out when unknown, `device` (the ID of the configured
/// device with that IP) when there is none (plan.md decisions 2026-12-11).
fn scan_result(found: &[FoundTv], macs: &[Option<String>], config: &Config) -> Value {
    let devices: Vec<Value> = found
        .iter()
        .zip(macs)
        .map(|(tv, mac)| {
            let ip = tv.ip.to_string();
            let mut entry = json!({
                "ip": ip,
                "name": tv.name,
                "model": tv.model,
                "udn": tv.udn,
            });
            if let Some(mac) = mac {
                entry["mac"] = Value::String(mac.clone());
            }
            if let Some(device) = config.devices.iter().find(|d| d.ip.trim() == ip) {
                entry["device"] = Value::String(device.id.clone());
            }
            entry
        })
        .collect();
    json!({ "devices": devices })
}

/// Shown after every config write until the IPC stage (plan.md decision 2026-12-11).
const RESTART_WARNING: &str = "Run lgtvcli -restart to apply the change.";

/// The `-add_device` output (plan.md decisions 2026-12-11), keyed by device ID like the
/// results of other commands; errors are top-level.
fn add_device_result(outcome: Result<AddOutcome, AddError>) -> Value {
    match outcome {
        Ok(AddOutcome::Added(id)) => json!({ id.clone(): {
            "info": format!("Device added. Pair it with: lgtvcli -pair {id}"),
            "warning": RESTART_WARNING,
        }}),
        Ok(AddOutcome::IpUpdated(id)) => json!({ id: {
            "info": "Device already configured; IP address updated.",
            "warning": RESTART_WARNING,
        }}),
        Ok(AddOutcome::AlreadyConfigured(id)) => {
            json!({ id: { "info": "Device already configured." } })
        }
        Ok(AddOutcome::IpInUse(id)) => {
            json!({ "error": format!("The IP address is already used by {id}.") })
        }
        Err(error) => json!({ "error": error.to_string() }),
    }
}

/// Port of: Console.cpp SendRequest() / SendButtonRequest() / PowerOnDevice()
/// (all start with this check)
fn missing_key_error(device: &Device) -> Option<Value> {
    if device.session_key.is_empty() {
        return Some(json!({
            "error": "No pairing key. Check the device configuration in LGTV Companion UI"
        }));
    }
    None
}

/// `-poweron` / `-screenon` for one device.
///
/// Port of: LGTV Companion Console/Console.cpp PowerOnDevice() (output format)
async fn power_on(device: &Device, timeout: Duration) -> Value {
    if let Some(error) = missing_key_error(device) {
        return error;
    }
    power_on_result(power::power_on(device, timeout).await, timeout)
}

/// What `-poweron` prints: the last getPowerState payload, as C++ does.
///
/// Port of: LGTV Companion Console/Console.cpp PowerOnDevice() (output format)
fn power_on_result(outcome: PowerOnOutcome, timeout: Duration) -> Value {
    match outcome {
        PowerOnOutcome::PoweredOn(payload) => json!({ "payload": payload }),
        PowerOnOutcome::InvalidKey => json!({ "error": "Invalid pairing key." }),
        PowerOnOutcome::Failed => json!({
            "error": "Could not power on device.",
            "timeOut": timeout.as_secs()
        }),
    }
}

/// What a device task does (each task gets its own copy).
#[derive(Debug, Clone, PartialEq)]
enum TvJob {
    /// `-poweron` / `-screenon`, with `PowerOnTimeOut`.
    PowerOn(Duration),
    /// `-poweroff` / `-screenoff`.
    Off(OffAction),
    /// A plain SSAP request (`-request`, `-start_app`, `-volume`, …): the message.
    Request(Value),
    /// Luna calls (settings, `-set_input_type`, …): the createAlert requests, run in
    /// order (several only for `-set_curvature`).
    Luna(Vec<Value>),
    /// `-button` / `-button_nocheck`: the button name.
    Button(String),
}

/// The job `command` is for each selected device; None for `-pair` and commands that
/// don't talk to TVs.
fn tv_job(command: &Command, config: &Config) -> Option<TvJob> {
    let job = match command {
        Command::PowerOn => TvJob::PowerOn(power_on_timeout(config)),
        Command::PowerOff => TvJob::Off(OffAction::PowerOff),
        Command::ScreenOff => TvJob::Off(OffAction::ScreenOff),
        Command::Request { uri, payload } => {
            TvJob::Request(session::request_message(uri, payload.as_ref()))
        }
        Command::Button(name) => TvJob::Button(name.clone()),
        // -set_curvature: all steps on one connection, stopping at the first failure
        // (plan.md decision M7). PORT-NOTE: C++ runs them as separate commands.
        // (Collecting `Option`s into `Option<Vec<_>>` gives None if any step is None.)
        Command::Sequence(steps) => TvJob::Luna(
            steps
                .iter()
                .map(session::luna_command_message)
                .collect::<Option<Vec<_>>>()?,
        ),
        // the luna commands; None for anything else
        other => TvJob::Luna(vec![session::luna_command_message(other)?]),
    };
    Some(job)
}

/// `-poweroff` / `-screenoff` for one device.
async fn power_off(device: &Device, action: OffAction) -> Value {
    if let Some(error) = missing_key_error(device) {
        return error;
    }
    off_result(power::power_off(device, action).await)
}

/// What `-poweroff` / `-screenoff` print (plan.md M5 decisions): the TV's reply to
/// the request, or the getPowerState reply when nothing had to be done.
fn off_result(outcome: OffOutcome) -> Value {
    match outcome {
        Outcome::Done(reply) => reply_result(&reply.frame),
        other => failure_result(other),
    }
}

/// A plain request to one device (`-request`, `-start_app`, `-volume`, …).
async fn request(device: &Device, message: &Value) -> Value {
    if let Some(error) = missing_key_error(device) {
        return error;
    }
    request_result(session::request(device, message).await)
}

/// What a plain request prints: the TV's reply as C++ `SendRequest()` prints it.
fn request_result(outcome: Outcome<Value>) -> Value {
    match outcome {
        Outcome::Done(frame) => reply_result(&frame),
        other => failure_result(other),
    }
}

/// A luna command for one device.
async fn luna(device: &Device, messages: &[Value]) -> Value {
    if let Some(error) = missing_key_error(device) {
        return error;
    }
    luna_output(session::luna(device, messages).await)
}

/// What a luna command prints. The TV never reports the luna call's own result.
///
/// Port of: Console.cpp SendRequest() (luna path output)
// PORT-NOTE: C++ prints {"info":"Cannot relay luna response."}, which users read as a
// failure; new text, same key (plan.md decision M7).
fn luna_output(outcome: Outcome<LunaResult>) -> Value {
    match outcome {
        Outcome::Done(LunaResult::Sent) => json!({ "info": LUNA_SENT }),
        Outcome::Done(LunaResult::InvalidAlertId) => json!({ "error": "Invalid LUNA response." }),
        Outcome::Done(LunaResult::Refused(frame)) => reply_result(&frame),
        other => failure_result(other),
    }
}

/// Printed after a luna command (plan.md decision M7).
const LUNA_SENT: &str = "Command sent. The TV does not report back for this type of command, so check the result on the TV.";

/// `-button` / `-button_nocheck` for one device.
async fn press(device: &Device, name: &str) -> Value {
    if let Some(error) = missing_key_error(device) {
        return error;
    }
    button_output(button::press(device, name).await, name)
}

/// What a button press prints.
///
/// Port of: Console.cpp SendButtonRequest() (output)
fn button_output(outcome: Outcome<ButtonResult>, name: &str) -> Value {
    match outcome {
        Outcome::Done(ButtonResult::Pressed) => json!({ "button": name }),
        Outcome::Done(ButtonResult::InvalidResourcePath) => {
            json!({ "error": "Invalid resource path." })
        }
        Outcome::Done(ButtonResult::InvalidResponse) => {
            json!({ "error": "Invalid response from device." })
        }
        other => failure_result(other),
    }
}

/// The output when a TV job didn't get a reply (plan.md decisions M5, M6).
fn failure_result<T>(outcome: Outcome<T>) -> Value {
    match outcome {
        Outcome::Done(_) => unreachable!("only called for failures"),
        Outcome::InvalidKey => json!({ "error": "Invalid pairing key." }),
        Outcome::Unreachable => {
            json!({ "error": "The device did not answer; it is probably off." })
        }
        Outcome::Failed(error) => json!({ "error": error.to_string() }),
    }
}

/// A TV reply as the C++ CLI prints it: the payload of a response, the text of an
/// error.
///
/// Port of: LGTV Companion Console/Console.cpp SendRequest() (reply handling, not luna)
fn reply_result(frame: &Value) -> Value {
    match frame["type"].as_str() {
        Some("response") => json!({ "payload": frame["payload"] }),
        Some("error") => match frame["error"].as_str() {
            Some(text) => json!({ "error": text }),
            // PORT-NOTE: typo ("occured") kept from C++.
            None => json!({ "error": "An unknown error occured" }),
        },
        _ => json!({ "error": "Invalid response from device." }),
    }
}

/// `-pair` for one device. Output texts: plan.md decision 2026-12-11. The pairing
/// key is never printed.
async fn pair(device: &Device, config_path: &Path) -> Value {
    let timeouts = Timeouts::default();
    match pairing::pair_device(device, config_path, timeouts).await {
        Ok(PairReport::Paired {
            wake_on_lan_enabled,
            macs_added,
        }) => {
            let mut result = if wake_on_lan_enabled {
                json!({ "info": "Paired. Wake-on-LAN enabled on the TV." })
            } else {
                json!({
                    "info": "Paired.",
                    "warning": "Could not enable Wake-on-LAN on the TV."
                })
            };
            note_macs_added(&mut result, macs_added);
            result
        }
        Ok(PairReport::AlreadyPaired { macs_added }) => {
            let mut result = json!({ "info": "Already paired." });
            note_macs_added(&mut result, macs_added);
            result
        }
        Ok(PairReport::Rejected(detail)) => {
            let mut result = json!({ "error": "Pairing was rejected on the TV." });
            // The TV's own error text, when it sent one (decision 2026-12-11).
            if let Some(detail) = detail {
                result["detail"] = Value::String(detail);
            }
            result
        }
        Ok(PairReport::PromptTimedOut) => json!({
            "error": format!(
                "No response to the pairing prompt within {} seconds.",
                timeouts.pairing_prompt.as_secs()
            )
        }),
        Err(error) => json!({ "error": error.to_string() }),
    }
}

/// Report MACs that `-pair` added to the config: a `macAdded` list plus the restart
/// warning, joined with any warning already there (plan.md decision 2026-12-11).
fn note_macs_added(result: &mut Value, macs_added: Vec<String>) {
    if macs_added.is_empty() {
        return;
    }
    result["macAdded"] = json!(macs_added);
    let warning = match result["warning"].as_str() {
        Some(existing) => format!("{existing} {RESTART_WARNING}"),
        None => RESTART_WARNING.to_string(),
    };
    result["warning"] = Value::String(warning);
}

fn execute_on(_command: &Command, device: &Device) -> Value {
    if let Some(error) = missing_key_error(device) {
        return error;
    }
    // Every TV command is handled by tv_job() or -pair; nothing should get here.
    json!({ "error": "Not implemented yet." })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn tv(last: u8, name: &str) -> FoundTv {
        FoundTv {
            ip: Ipv4Addr::new(192, 168, 1, last),
            name: name.into(),
            model: "OLED65CX6LA".into(),
            udn: format!("uuid:{last}"),
        }
    }

    #[test]
    fn scan_result_marks_configured_tvs() {
        let config = Config::from_value(json!({
            "Device1": {"IP": "192.168.1.56", "Name": "Living room"},
            "LGTV Companion": {"Version": 3}
        }))
        .unwrap();
        let found = [tv(56, "OLED65CX6LA"), tv(57, "")];
        let macs = [Some("A8:23:FE:01:02:03".to_string()), None];
        assert_eq!(
            scan_result(&found, &macs, &config).to_string(),
            r#"{"devices":[{"device":"Device1","ip":"192.168.1.56","mac":"A8:23:FE:01:02:03","model":"OLED65CX6LA","name":"OLED65CX6LA","udn":"uuid:56"},{"ip":"192.168.1.57","model":"OLED65CX6LA","name":"","udn":"uuid:57"}]}"#
        );
    }

    #[test]
    fn power_on_results() {
        let timeout = Duration::from_secs(40);
        let payload = json!({"returnValue": true, "state": "Active"});
        assert_eq!(
            power_on_result(PowerOnOutcome::PoweredOn(payload), timeout).to_string(),
            r#"{"payload":{"returnValue":true,"state":"Active"}}"#
        );
        assert_eq!(
            power_on_result(PowerOnOutcome::Failed, timeout).to_string(),
            r#"{"error":"Could not power on device.","timeOut":40}"#
        );
        assert_eq!(
            power_on_result(PowerOnOutcome::InvalidKey, timeout).to_string(),
            r#"{"error":"Invalid pairing key."}"#
        );
    }

    #[test]
    fn off_results() {
        use lgtv_core::power::OffReply;
        let reply =
            |frame: Value| off_result(Outcome::Done(OffReply { acted: true, frame })).to_string();
        assert_eq!(
            reply(json!({"type": "response", "id": "x", "payload": {"returnValue": true}})),
            r#"{"payload":{"returnValue":true}}"#
        );
        assert_eq!(
            reply(json!({"type": "error", "error": "500 Application error"})),
            r#"{"error":"500 Application error"}"#
        );
        assert_eq!(
            reply(json!({"type": "error"})),
            r#"{"error":"An unknown error occured"}"#
        );
        assert_eq!(
            reply(json!({"type": "registered"})),
            r#"{"error":"Invalid response from device."}"#
        );
        assert_eq!(
            off_result(Outcome::Unreachable).to_string(),
            r#"{"error":"The device did not answer; it is probably off."}"#
        );
        assert_eq!(
            off_result(Outcome::Failed(lgtv_core::ssap::SsapError::ReplyTimeout)).to_string(),
            r#"{"error":"No response from the device."}"#
        );
    }

    fn job(words: &[&str]) -> Option<TvJob> {
        let words: Vec<String> = words.iter().map(|w| w.to_string()).collect();
        let parsed = lgtv_core::command::parse_command(&words).unwrap();
        tv_job(&parsed.command, &Config::default())
    }

    #[test]
    fn jobs_per_command() {
        assert_eq!(
            job(&["-button", "home"]),
            Some(TvJob::Button("HOME".into()))
        );
        assert_eq!(
            job(&["-button_nocheck", "anything"]),
            Some(TvJob::Button("anything".into()))
        );
        assert_eq!(job(&["-screenoff"]), Some(TvJob::Off(OffAction::ScreenOff)));
        assert!(matches!(job(&["-backlight", "50"]), Some(TvJob::Luna(m)) if m.len() == 1));
        // -set_curvature: one job, all four steps on one connection (plan.md M7)
        assert!(matches!(job(&["-set_curvature", "40"]), Some(TvJob::Luna(m)) if m.len() == 4));
        assert!(matches!(job(&["-set_curvature", "flat"]), Some(TvJob::Luna(m)) if m.len() == 1));
        assert_eq!(job(&["-pair"]), None);
        assert_eq!(job(&["-help"]), None);
    }

    #[test]
    fn button_results() {
        let output = |result| button_output(Outcome::Done(result), "HOME").to_string();
        assert_eq!(output(ButtonResult::Pressed), r#"{"button":"HOME"}"#);
        assert_eq!(
            output(ButtonResult::InvalidResourcePath),
            r#"{"error":"Invalid resource path."}"#
        );
        assert_eq!(
            output(ButtonResult::InvalidResponse),
            r#"{"error":"Invalid response from device."}"#
        );
    }

    #[test]
    fn luna_results() {
        assert_eq!(
            luna_output(Outcome::Done(LunaResult::Sent)).to_string(),
            r#"{"info":"Command sent. The TV does not report back for this type of command, so check the result on the TV."}"#
        );
        assert_eq!(
            luna_output(Outcome::Done(LunaResult::InvalidAlertId)).to_string(),
            r#"{"error":"Invalid LUNA response."}"#
        );
        let refused = json!({"type": "error", "error": "500 Application error"});
        assert_eq!(
            luna_output(Outcome::Done(LunaResult::Refused(refused))).to_string(),
            r#"{"error":"500 Application error"}"#
        );
        assert_eq!(
            luna_output(Outcome::InvalidKey).to_string(),
            r#"{"error":"Invalid pairing key."}"#
        );
    }

    #[test]
    fn add_device_results() {
        let text = |outcome| add_device_result(outcome).to_string();
        assert_eq!(
            text(Ok(AddOutcome::Added("Device2".into()))),
            r#"{"Device2":{"info":"Device added. Pair it with: lgtvcli -pair Device2","warning":"Run lgtvcli -restart to apply the change."}}"#
        );
        assert_eq!(
            text(Ok(AddOutcome::IpUpdated("Device1".into()))),
            r#"{"Device1":{"info":"Device already configured; IP address updated.","warning":"Run lgtvcli -restart to apply the change."}}"#
        );
        assert_eq!(
            text(Ok(AddOutcome::AlreadyConfigured("Device1".into()))),
            r#"{"Device1":{"info":"Device already configured."}}"#
        );
        assert_eq!(
            text(Ok(AddOutcome::IpInUse("Device3".into()))),
            r#"{"error":"The IP address is already used by Device3."}"#
        );
        assert_eq!(
            text(Err(AddError::MacNotFound(Ipv4Addr::new(192, 168, 1, 56)))),
            r#"{"error":"Could not find the MAC address of 192.168.1.56. Turn the TV on, or give the MAC: -add_device <ip> <mac> [name]"}"#
        );
    }

    #[test]
    fn pair_reports_added_macs() {
        let mut result = json!({ "info": "Already paired." });
        note_macs_added(&mut result, vec![]);
        assert_eq!(result.to_string(), r#"{"info":"Already paired."}"#);

        note_macs_added(&mut result, vec!["AA:BB:CC:DD:EE:02".into()]);
        assert_eq!(
            result.to_string(),
            r#"{"info":"Already paired.","macAdded":["AA:BB:CC:DD:EE:02"],"warning":"Run lgtvcli -restart to apply the change."}"#
        );

        let mut result =
            json!({ "info": "Paired.", "warning": "Could not enable Wake-on-LAN on the TV." });
        note_macs_added(&mut result, vec!["AA:BB:CC:DD:EE:02".into()]);
        assert_eq!(
            result["warning"],
            "Could not enable Wake-on-LAN on the TV. Run lgtvcli -restart to apply the change."
        );
    }

    #[test]
    fn scan_result_empty() {
        let config = Config::default();
        assert_eq!(
            scan_result(&[], &[], &config).to_string(),
            r#"{"devices":[]}"#
        );
    }
}
