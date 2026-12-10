//! End-to-end tests: run the `lgtvcli` binary with a temporary config file
//! (via `LGTVC_CONFIG`) and compare stdout byte for byte.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const CONFIG: &str = r#"{
    "Device1": {
        "Name": "[LG] webOS TV OLED42C2", "IP": "192.168.1.10",
        "MAC": ["a8:23:fe:01:02:03"], "SessionKey": "abc"
    },
    "Device2": { "Name": "Bedroom", "IP": "192.168.1.11", "SessionKey": "" },
    "LGTV Companion": { "Version": 3 }
}"#;

const NOT_IMPLEMENTED: &str = r#"{"error":"Not implemented yet."}"#;
const NO_KEY: &str =
    r#"{"error":"No pairing key. Check the device configuration in LGTV Companion UI"}"#;

/// Run lgtvcli with `config` as the config file contents (None = no file).
fn run(config: Option<&str>, args: &[&str]) -> String {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("cli-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.json");
    let _ = std::fs::remove_file(&path);
    if let Some(contents) = config {
        std::fs::write(&path, contents).unwrap();
    }
    let output = Command::new(env!("CARGO_BIN_EXE_lgtvcli"))
        .args(args)
        .env("LGTVC_CONFIG", &path)
        .output()
        .unwrap();
    assert!(output.status.success(), "exit code must always be 0");
    String::from_utf8(output.stdout).unwrap()
}

fn cli(args: &[&str]) -> String {
    run(Some(CONFIG), args)
}

#[test]
fn no_arguments_prints_usage() {
    let out = cli(&[]);
    assert!(out.starts_with("LGTV Companion CLI v"));
    assert!(out.contains("Use -help for an overview of commands"));
}

#[test]
fn first_argument_must_be_a_command() {
    assert_eq!(
        cli(&["poweron"]),
        "{\"error\":\"Invalid command line format.Please prefix command with '-'.\"}\n"
    );
    // checked before the config is loaded
    assert_eq!(run(Some("{broken"), &["poweron"]), cli(&["poweron"]));
}

#[test]
fn config_errors() {
    assert_eq!(
        run(None, &["-poweron"]),
        "{\"error\":\"No devices configured. Please start LGTV Companion UI to configure your devices.\"}\n"
    );
    assert_eq!(
        run(Some("{broken"), &["-poweron"]),
        "{\"error\":\"Could not load the configuration file.\"}\n"
    );
    // even -help needs a configuration (as in C++)
    assert!(run(None, &["-help"]).contains("No devices configured."));
}

#[test]
fn device_selection() {
    assert_eq!(
        cli(&["-mute"]),
        format!("{{\"Device1\":{NOT_IMPLEMENTED},\"Device2\":{NO_KEY}}}\n")
    );
    assert_eq!(
        cli(&["-mute", "oled42c2"]),
        format!("{{\"Device1\":{NOT_IMPLEMENTED}}}\n")
    );
    assert_eq!(
        cli(&["-mute", "DEVICE2"]),
        format!("{{\"Device2\":{NO_KEY}}}\n")
    );
    assert_eq!(
        cli(&["-mute", "NoSuchTV"]),
        "{\"error\":\"Mo matching devices.\"}\n"
    );
}

#[test]
fn poweron_without_pairing_key_sends_nothing() {
    // fails at once, before any Wake-on-LAN (as C++); needs no network
    assert_eq!(
        cli(&["-poweron", "Device2"]),
        format!("{{\"Device2\":{NO_KEY}}}\n")
    );
    assert_eq!(
        cli(&["-screenon", "Bedroom"]),
        format!("{{\"Device2\":{NO_KEY}}}\n")
    );
}

#[test]
fn several_commands_one_line_each() {
    assert_eq!(
        cli(&["-foo", "-volume", "-mute", "Device1"]),
        format!(
            "{{\"command\":\"foo\",\"error\":\"Invalid command.\"}}\n\
             {{\"command\":\"volume\",\"error\":\"Missing argument.\"}}\n\
             {{\"Device1\":{NOT_IMPLEMENTED}}}\n"
        )
    );
}

#[test]
fn friendly_output() {
    assert_eq!(
        cli(&["-of", "-mute", "Device1"]),
        "{\n    \"Device1\": {\n        \"error\": \"Not implemented yet.\"\n    }\n}\n"
    );
    // -od switches back
    assert_eq!(
        cli(&["-of", "-od", "-mute", "Device1"]),
        format!("{{\"Device1\":{NOT_IMPLEMENTED}}}\n")
    );
}

#[test]
fn key_output() {
    assert_eq!(
        cli(&["-ok", "error", "-poweroff"]),
        "\"Not implemented yet.\"\n\"No pairing key. Check the device configuration in LGTV Companion UI\"\n"
    );
}

#[test]
fn help() {
    let out = cli(&["-help"]);
    assert!(out.contains("Command Line Interface v "));
    assert!(out.contains("-powerOn"));
    assert_eq!(cli(&["-?"]), out);
    assert_eq!(cli(&["-H"]), out);
}

#[test]
fn settings_validation() {
    assert_eq!(
        cli(&["-backlight"]),
        "{\"command\":\"backlight\",\"error\":\"Missing argument.\"}\n"
    );
    assert_eq!(
        cli(&["-gamma", "max"]),
        "{\"ValidArgs\":\"low medium high1 high2\",\"command\":\"gamma\",\"error\":\"Invalid argument.\"}\n"
    );
    assert_eq!(
        cli(&["-backlight", "50", "Device1"]),
        format!("{{\"Device1\":{NOT_IMPLEMENTED}}}\n")
    );
}
