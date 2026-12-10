//! Running parsed commands against the configured TVs.
//!
//! Behind the [`Executor`] trait so that, later, commands can be sent through the
//! service when it is running instead of connecting to the TV directly
//! (CLAUDE.md improvement 3). A Rust trait is like a C++ abstract base class with
//! only pure virtual functions.

use lgtv_core::command::{Command, ParsedCommand};
use lgtv_core::config::{Config, Device};
use lgtv_core::pairing::{self, PairReport};
use lgtv_core::power::{self, PowerOnOutcome};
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
        match command {
            Command::PowerOn => {
                // PORT-NOTE: C++ CLI powers the devices on one after the other (and,
                // because `bTerminateThread` is never reset, only the first one gets
                // magic packets). Like the service, all selected devices are powered
                // on at once (plan.md decision 2026-12-09).
                let timeout = power_on_timeout(self.config);
                // A JoinSet is a group of tasks running side by side on the runtime,
                // like a list of std::future you wait on in completion order.
                let mut tasks = JoinSet::new();
                for device in devices {
                    // Each task gets its own copy of the device: a spawned task may
                    // outlive this function, so it can't borrow from `self`.
                    let device = device.clone();
                    tasks.spawn(async move {
                        let result = power_on(&device, timeout).await;
                        (device.id, result)
                    });
                }
                while let Some(joined) = tasks.join_next().await {
                    let (id, result) = joined.expect("power-on task panicked");
                    response.insert(id, result);
                }
            }
            Command::Pair => {
                // One device at a time, so two TVs never show prompts at once
                // (plan.md decision 2026-12-11).
                for device in devices {
                    let result = pair(device, self.config_path).await;
                    response.insert(device.id.clone(), result);
                }
            }
            _ => {
                for device in devices {
                    response.insert(device.id.clone(), execute_on(command, device));
                }
            }
        }
        Value::Object(response).to_string()
    }
}

impl Executor for DirectExecutor<'_> {
    async fn execute(&mut self, parsed: &ParsedCommand) -> String {
        match &parsed.command {
            // -set_curvature: run every step, print only the last result (as in C++)
            Command::Sequence(steps) => {
                let mut last = String::new();
                for step in steps {
                    last = self.for_each_device(step, &parsed.devices).await;
                }
                last
            }
            command => self.for_each_device(command, &parsed.devices).await,
        }
    }
}

/// `PowerOnTimeOut` (already clamped to 5-100 by the config reader) as a duration.
fn power_on_timeout(config: &Config) -> Duration {
    Duration::from_secs(u64::try_from(config.power_on_timeout).unwrap_or(0))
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
    match power::power_on(device, timeout).await {
        // Milestone M2 (temporary, plan.md decision 2026-12-09): M5 prints the
        // getPowerState payload here, as C++ does.
        PowerOnOutcome::Answered => json!({
            "info": "TV answered on its network port (power state check comes in M5)."
        }),
        PowerOnOutcome::TimedOut => json!({
            "error": "Could not power on device.",
            "timeOut": timeout.as_secs()
        }),
    }
}

/// `-pair` for one device. Output texts: plan.md decision 2026-12-11. The pairing
/// key is never printed.
async fn pair(device: &Device, config_path: &Path) -> Value {
    let timeouts = Timeouts::default();
    match pairing::pair_device(device, config_path, timeouts).await {
        Ok(PairReport::Paired {
            wake_on_lan_enabled: true,
        }) => json!({ "info": "Paired. Wake-on-LAN enabled on the TV." }),
        Ok(PairReport::Paired {
            wake_on_lan_enabled: false,
        }) => json!({
            "info": "Paired.",
            "warning": "Could not enable Wake-on-LAN on the TV."
        }),
        Ok(PairReport::AlreadyPaired) => json!({ "info": "Already paired." }),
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

fn execute_on(_command: &Command, device: &Device) -> Value {
    if let Some(error) = missing_key_error(device) {
        return error;
    }
    // Talking to the TV comes in later milestones.
    json!({ "error": "Not implemented yet." })
}
