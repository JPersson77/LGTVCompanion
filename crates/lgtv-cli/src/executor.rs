//! Running parsed commands against the configured TVs.
//!
//! Behind the [`Executor`] trait so that, later, commands can be sent through the
//! service when it is running instead of connecting to the TV directly
//! (CLAUDE.md improvement 3). A Rust trait is like a C++ abstract base class with
//! only pure virtual functions.

use lgtv_core::command::{Command, ParsedCommand};
use lgtv_core::config::{Config, Device};
use serde_json::{Map, Value, json};

pub trait Executor {
    /// Run a command that talks to TVs and return the JSON text to print.
    fn execute(&mut self, parsed: &ParsedCommand) -> String;
}

/// Connects to the TVs directly.
pub struct DirectExecutor<'a> {
    // `'a` is a lifetime: the executor borrows the config and must not outlive it.
    config: &'a Config,
}

impl<'a> DirectExecutor<'a> {
    pub fn new(config: &'a Config) -> Self {
        DirectExecutor { config }
    }

    /// Port of: LGTV Companion Console/Console.cpp ProcessEvent()
    fn for_each_device(&self, command: &Command, selectors: &[String]) -> String {
        let mut response = Map::new();
        for device in self.config.select_devices(selectors) {
            response.insert(device.id.clone(), self.execute_on(command, device));
        }
        if response.is_empty() {
            // PORT-NOTE: typo ("Mo") kept from C++, scripts may match on it.
            return json!({ "error": "Mo matching devices." }).to_string();
        }
        Value::Object(response).to_string()
    }

    fn execute_on(&self, _command: &Command, device: &Device) -> Value {
        // Port of: Console.cpp SendRequest() / SendButtonRequest() / PowerOnDevice()
        // (all start with this check)
        if device.session_key.is_empty() {
            return json!({
                "error": "No pairing key. Check the device configuration in LGTV Companion UI"
            });
        }
        // Milestone M1: talking to the TV comes in later milestones.
        json!({ "error": "Not implemented yet." })
    }
}

impl Executor for DirectExecutor<'_> {
    fn execute(&mut self, parsed: &ParsedCommand) -> String {
        match &parsed.command {
            // -set_curvature: run every step, print only the last result (as in C++)
            Command::Sequence(steps) => {
                let mut last = String::new();
                for step in steps {
                    last = self.for_each_device(step, &parsed.devices);
                }
                last
            }
            command => self.for_each_device(command, &parsed.devices),
        }
    }
}
