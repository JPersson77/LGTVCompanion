//! End-to-end tests: run the `lgtvcli` binary with a temporary config file
//! (via `LGTVC_CONFIG`) and compare stdout byte for byte.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const CONFIG: &str = r#"{
    "Device1": {
        "Name": "[LG] webOS TV OLED42C2", "IP": "192.168.1.10",
        "MAC": ["a8:23:fe:01:02:03"], "SessionKey": ""
    },
    "Device2": { "Name": "Bedroom", "IP": "192.168.1.11", "SessionKey": "", "Enabled": false },
    "LGTV Companion": { "Version": 3 }
}"#;
// Device2 is disabled: the CLI still targets it, as C++ does (plan.md §4).

// No device has a pairing key, so every TV command fails at once without network
// (plan.md decision M8); the output still shows which devices were selected.
const NO_KEY: &str =
    r#"{"error":"No pairing key. Check the device configuration in LGTV Companion UI"}"#;

/// Run lgtvcli with `config` as the config file contents (None = no file).
fn run(config: Option<&str>, args: &[&str]) -> String {
    run_program(env!("CARGO_BIN_EXE_lgtvcli"), config, args)
}

/// Run `program` (lgtvcli or lgtvcliw) with `config` as the config file contents.
fn run_program(program: &str, config: Option<&str>, args: &[&str]) -> String {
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
    let output = Command::new(program)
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

// lgtvcliw (Windows subsystem, no console) writes the same output when it is captured,
// e.g. by a script or a redirect (plan.md decision M9).
#[test]
fn windowless_program_output_can_be_captured() {
    let windowless = |config: Option<&str>, args: &[&str]| {
        run_program(env!("CARGO_BIN_EXE_lgtvcliw"), config, args)
    };
    for args in [
        &["-button", "INFO", "Device2"][..],
        &["-of", "-poweron", "-ok", "error", "-mute"][..],
        &["-volume", "abc"][..],
    ] {
        assert_eq!(windowless(Some(CONFIG), args), cli(args));
    }
    assert_eq!(windowless(None, &["-poweron"]), run(None, &["-poweron"]));
    assert!(windowless(Some(CONFIG), &[]).starts_with("LGTV Companion CLI v"));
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
    // all devices, including the disabled Device2
    assert_eq!(
        cli(&["-button", "INFO"]),
        format!("{{\"Device1\":{NO_KEY},\"Device2\":{NO_KEY}}}\n")
    );
    assert_eq!(
        cli(&["-button", "INFO", "oled42c2"]),
        format!("{{\"Device1\":{NO_KEY}}}\n")
    );
    assert_eq!(
        cli(&["-button", "INFO", "DEVICE2"]),
        format!("{{\"Device2\":{NO_KEY}}}\n")
    );
    assert_eq!(
        cli(&["-button", "INFO", "NoSuchTV"]),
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
fn requests_without_pairing_key_send_nothing() {
    // fails at once, before connecting (as C++ SendRequest()); needs no network
    assert_eq!(
        cli(&["-volume", "10", "Device2", "-start_app", "x", "Bedroom"]),
        format!("{{\"Device2\":{NO_KEY}}}\n{{\"Device2\":{NO_KEY}}}\n")
    );
}

#[test]
fn several_commands_one_line_each() {
    assert_eq!(
        cli(&["-foo", "-volume", "-button", "INFO", "Device1"]),
        format!(
            "{{\"command\":\"foo\",\"error\":\"Invalid command.\"}}\n\
             {{\"command\":\"volume\",\"error\":\"Missing argument.\"}}\n\
             {{\"Device1\":{NO_KEY}}}\n"
        )
    );
}

#[test]
fn friendly_output() {
    assert_eq!(
        cli(&["-of", "-button", "INFO", "Device1"]),
        "{\n    \"Device1\": {\n        \"error\": \"No pairing key. Check the device configuration in LGTV Companion UI\"\n    }\n}\n"
    );
    // -od switches back
    assert_eq!(
        cli(&["-of", "-od", "-button", "INFO", "Device1"]),
        format!("{{\"Device1\":{NO_KEY}}}\n")
    );
}

#[test]
fn key_output() {
    assert_eq!(
        cli(&["-ok", "error", "-button", "INFO"]),
        "\"No pairing key. Check the device configuration in LGTV Companion UI\"\n\"No pairing key. Check the device configuration in LGTV Companion UI\"\n"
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
        // valid: reaches the device (Device2 has no key, so no network is needed)
        cli(&["-backlight", "50", "Device2"]),
        format!("{{\"Device2\":{NO_KEY}}}\n")
    );
}

/// -add_device cases that are settled from the config alone (no TV, no network).
#[test]
fn add_device_without_tv() {
    // Runs without configured devices (no "No devices configured" error)
    assert_eq!(
        run(None, &["-add_device", "192.168.1"]),
        "{\"command\":\"add_device\",\"error\":\"The IP address is invalid.\"}\n"
    );
    assert_eq!(
        cli(&[
            "-add_device",
            "192.168.1.10",
            "A8-23-FE-01-02-03",
            "Some",
            "name"
        ]),
        "{\"Device1\":{\"info\":\"Device already configured.\"}}\n"
    );
    assert_eq!(
        cli(&["-add_device", "192.168.1.20", "a823fe010203"]),
        "{\"Device1\":{\"info\":\"Device already configured; IP address updated.\",\"warning\":\"Run lgtvcli -restart to apply the change.\"}}\n"
    );
    assert_eq!(
        cli(&["-add_device", "192.168.1.11", "11:22:33:44:55:66"]),
        "{\"error\":\"The IP address is already used by Device2.\"}\n"
    );
}

/// `-setup` checks before the wizard starts: it must be alone, and it needs a
/// terminal (`Command::output()` gives the child no console input). Exit code 1,
/// unlike the other commands.
#[test]
fn setup_refuses_other_commands_and_non_terminals() {
    let setup = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_lgtvcli"))
            .args(args)
            .env("LGTVC_CONFIG", "does-not-exist.json")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        String::from_utf8(output.stdout).unwrap()
    };
    assert_eq!(
        setup(&["-setup", "-poweron", "Device1"]),
        "-setup must be used on its own.\n"
    );
    assert_eq!(
        setup(&["-setup"]),
        "-setup is interactive: run it in a terminal, or use -scan, -add_device and -pair.\n"
    );
}
