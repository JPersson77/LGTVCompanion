//! Smoke tests: the `lgtvcli` binary against a real TV (plan.md M9). Ignored by default.
//! The TV must be on. Tests that change something put it back.
//!
//! Environment:
//! - `LGTV_IP` and `LGTV_KEY` (the device's `SessionKey`): every test.
//! - `LGTV_MAC`: the `power` group (Wake-on-LAN).
//! - `LGTV_SUBNET` (default `255.255.255.0`); `LGTV_TLS=0` for plain ws on port 3000.
//!
//! Groups, picked by name filter (each group is a module):
//! `read::`, `screen::`, `settings::`, `button::`, `power::` (slow, about a minute).
//!
//! ```text
//! cargo test -p lgtv-cli --test real_tv -- --ignored           # every group
//! cargo test -p lgtv-cli --test real_tv -- --ignored read::    # one group
//! ```
//!
//! Each test writes a temporary config with one device (Device1) in Cargo's temp folder
//! and deletes it afterwards; the real config.json is never touched. The key is never
//! printed (lgtvcli never prints it). The tests run one at a time (a lock), so they
//! never send the TV two things at once.

use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// One TV in a temporary config. Dropping it deletes the config and lets the next
/// test run.
struct Tv {
    dir: PathBuf,
    config: PathBuf,
    // Last field: dropped after the config is deleted.
    _one_at_a_time: MutexGuard<'static, ()>,
}

impl Tv {
    fn new() -> Tv {
        // A `static Mutex` is like a global std::mutex. If a test panicked while holding
        // it the mutex is "poisoned"; the next test takes it anyway (nothing to repair).
        static LOCK: Mutex<()> = Mutex::new(());
        let guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);

        let ip = env("LGTV_IP").expect("set LGTV_IP to the TV's IP address");
        let key = env("LGTV_KEY").expect("set LGTV_KEY to the device's SessionKey");
        let tls = env("LGTV_TLS").as_deref() != Some("0");
        let subnet = env("LGTV_SUBNET").unwrap_or_else(|| "255.255.255.0".into());
        let macs: Vec<String> = env("LGTV_MAC").into_iter().collect();
        let config = json!({
            "Device1": {
                "Name": "Smoke test TV", "IP": ip, "MAC": macs, "SessionKey": key,
                "NewSockConnect": tls, "Subnet": subnet
            },
            "LGTV Companion": { "Version": 3 }
        });

        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("real-tv-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(&path, config.to_string()).unwrap();
        Tv {
            dir,
            config: path,
            _one_at_a_time: guard,
        }
    }

    /// Run lgtvcli; one JSON value per output line.
    fn run(&self, args: &[&str]) -> Vec<Value> {
        let output = Command::new(env!("CARGO_BIN_EXE_lgtvcli"))
            .args(args)
            .env("LGTVC_CONFIG", &self.config)
            .output()
            .unwrap();
        assert!(output.status.success());
        let text = String::from_utf8(output.stdout).unwrap();
        text.lines()
            .map(|line| serde_json::from_str(line).unwrap_or_else(|_| panic!("not JSON: {line}")))
            .collect()
    }

    /// Run one TV command; Device1's result.
    fn result(&self, args: &[&str]) -> Value {
        let lines = self.run(args);
        assert_eq!(lines.len(), 1, "{args:?} printed {lines:?}");
        lines[0]["Device1"].clone()
    }

    /// Run one TV command that must succeed with a reply payload.
    fn payload(&self, args: &[&str]) -> Value {
        let result = self.result(args);
        assert!(result["payload"].is_object(), "{args:?} gave {result}");
        result["payload"].clone()
    }

    /// The TV's power state, or None if it doesn't answer.
    fn try_power_state(&self) -> Option<String> {
        let result = self.result(&["-request", POWER_STATE]);
        result["payload"]["state"].as_str().map(str::to_string)
    }

    fn power_state(&self) -> String {
        let payload = self.payload(&["-request", POWER_STATE]);
        payload["state"].as_str().unwrap().to_string()
    }

    /// The picture backlight setting (the TV sends it as a string).
    fn backlight(&self) -> i64 {
        let payload = self.payload(&["-get_system_settings", "picture", "[\"backlight\"]"]);
        let value = &payload["settings"]["backlight"];
        value
            .as_i64()
            .or_else(|| value.as_str().and_then(|s| s.parse().ok()))
            .unwrap_or_else(|| panic!("no backlight in {payload}"))
    }

    fn require_on(&self) {
        assert_eq!(self.power_state(), "Active", "turn the TV on first");
    }
}

impl Drop for Tv {
    fn drop(&mut self) {
        // The config holds the pairing key: don't leave it on disk.
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const POWER_STATE: &str = lgtv_core::lg_api::LG_URI_GETPOWERSTATE;

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

fn wait(seconds: f64) {
    std::thread::sleep(Duration::from_secs_f64(seconds));
}

/// Requests that only read.
mod read {
    use super::*;

    #[test]
    #[ignore]
    fn power_state() {
        let tv = Tv::new();
        let payload = tv.payload(&["-request", POWER_STATE]);
        assert_eq!(payload["returnValue"], true, "{payload}");
        assert_eq!(payload["state"], "Active", "turn the TV on first");
        // -ok prints only the value (JSON-encoded, so with quotes)
        assert_eq!(
            tv.run(&["-ok", "state", "-request", POWER_STATE]),
            [json!("Active")]
        );
    }

    #[test]
    #[ignore]
    fn system_info() {
        let tv = Tv::new();
        let payload = tv.payload(&["-request", "system/getSystemInfo"]);
        assert!(payload["modelName"].is_string(), "{payload}");
    }

    #[test]
    #[ignore]
    fn system_settings() {
        let tv = Tv::new();
        let backlight = tv.backlight();
        assert!((0..=100).contains(&backlight), "backlight {backlight}");
    }

    #[test]
    #[ignore]
    fn unknown_uri_is_an_error() {
        let tv = Tv::new();
        let result = tv.result(&["-request", "com.webos.nothing/here"]);
        assert!(result["error"].is_string(), "{result}");
    }
}

/// `-screenoff`, then `-screenon`.
mod screen {
    use super::*;

    #[test]
    #[ignore]
    fn off_and_on() {
        let tv = Tv::new();
        tv.require_on();
        let off = tv.result(&["-screenoff"]);
        assert!(off["payload"].is_object(), "{off}");
        wait(2.0);
        assert_eq!(tv.power_state(), "Screen Off");
        let on = tv.payload(&["-screenon"]);
        assert_eq!(on["state"], "Active", "{on}");
    }
}

/// A luna setting: change it, read it back, put it back.
mod settings {
    use super::*;

    #[test]
    #[ignore]
    fn backlight_round_trip() {
        let tv = Tv::new();
        let original = tv.backlight();
        let changed = if original <= 90 {
            original + 10
        } else {
            original - 10
        };
        let sent = tv.result(&["-backlight", &changed.to_string()]);
        assert!(sent["info"].is_string(), "{sent}");
        wait(1.0);
        let read_back = tv.backlight();
        // Restore before checking, so a failed check still leaves the TV as it was.
        let restored = tv.result(&["-backlight", &original.to_string()]);
        wait(1.0);
        assert_eq!(read_back, changed, "the TV didn't apply the change");
        assert!(restored["info"].is_string(), "{restored}");
        assert_eq!(
            tv.backlight(),
            original,
            "the original value wasn't restored"
        );
    }
}

/// Button presses that cancel out.
mod button {
    use super::*;

    #[test]
    #[ignore]
    fn volume_up_and_down() {
        let tv = Tv::new();
        assert_eq!(
            tv.result(&["-button", "VOLUMEUP"]),
            json!({ "button": "VOLUMEUP" })
        );
        wait(0.5);
        assert_eq!(
            tv.result(&["-button", "volumedown"]),
            json!({ "button": "VOLUMEDOWN" })
        );
        // Not checked against the list: sent as typed (the TV ignores it)
        assert_eq!(
            tv.result(&["-button_nocheck", "NOSUCHBUTTON"]),
            json!({ "button": "NOSUCHBUTTON" })
        );
    }
}

/// `-poweroff`, a second `-poweroff` that must not turn it on again, then `-poweron`.
mod power {
    use super::*;

    #[test]
    #[ignore]
    fn off_and_on() {
        let tv = Tv::new();
        env("LGTV_MAC").expect("set LGTV_MAC for Wake-on-LAN");
        tv.require_on();

        let off = tv.result(&["-poweroff"]);
        assert!(off["payload"].is_object(), "{off}");
        wait(5.0);

        // The TV is now in standby or off the network. A second -poweroff does nothing
        // (a turnOff to a TV in standby would turn it on).
        let again = tv.result(&["-poweroff"]);
        let state = again["payload"]["state"].as_str();
        assert!(
            again["error"] == "The device did not answer; it is probably off."
                || (state.is_some() && state != Some("Active")),
            "{again}"
        );
        wait(5.0);
        assert_ne!(
            tv.try_power_state().as_deref(),
            Some("Active"),
            "it came back on"
        );

        // Long enough for a TV without Always Ready to leave the network (about 30 s),
        // so -poweron needs Wake-on-LAN.
        wait(30.0);
        let on = tv.payload(&["-poweron"]);
        assert_eq!(on["state"], "Active", "{on}");
    }
}
