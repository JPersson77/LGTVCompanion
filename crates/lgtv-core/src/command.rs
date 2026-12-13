//! The command-line language of `lgtvcli` (`Docs/Commandline.md`):
//! `-command [arguments…] [devices…] -command …`.
//!
//! Parsing turns each command's words into a typed [`Command`] plus the device
//! selectors it applies to. Executing commands is up to the caller.

use crate::lg_api::*;
use crate::tools::{atoi, validate_argument};
use serde_json::{Map, Value, json};

/// Output formatting chosen by `-output`, `-od`, `-of`, `-ok`.
#[derive(Debug, Clone, PartialEq)]
pub enum OutputFormat {
    Default,
    Friendly,
    /// Only print the values of this key. Holds the raw argument; the CLI applies
    /// the C++ rule that only its first space-separated word is used.
    Key(String),
}

/// A parsed command. Like a C++ `std::variant` of structs: each variant carries
/// its own data, and `match` handles each case.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// `-help`, `-h`, `-?`
    Help,
    /// Changes how the results of later commands are printed. Prints nothing itself.
    Output(OutputFormat),
    /// `-poweron`, and `-screenon` (identical in the C++ CLI)
    PowerOn,
    /// `-poweroff`
    PowerOff,
    /// `-screenoff`
    ScreenOff,
    /// `-pair`: register with the TV, showing the pairing prompt if needed, and save
    /// the new key. New in the Rust port (approved addition, plan.md).
    Pair,
    /// `-scan`: find webOS TVs on the network (SSDP). Takes no devices. New in the
    /// Rust port (approved addition, plan.md).
    Scan,
    /// `-add_device <ip> [mac] [name]`: add a TV to the configuration. A missing MAC or
    /// name is looked up when the command runs. New in the Rust port (plan.md).
    AddDevice {
        ip: std::net::Ipv4Addr,
        /// Normalised (WinUI format).
        mac: Option<String>,
        name: Option<String>,
    },
    /// `-restart`: restart the LGTV Companion service and daemon so they read the
    /// configuration again. Takes no devices. New in the Rust port (plan.md).
    Restart,
    /// `-setup`: the interactive setup wizard (scan, pair, save). Must be alone on the
    /// command line; run by the CLI itself, not the executor. New in the Rust port.
    Setup,
    /// A plain SSAP request to `ssap://<uri>`; `payload` None means no payload key.
    Request { uri: String, payload: Option<Value> },
    /// One setting from the settings table, sent via luna `setSystemSettings`.
    /// `int_format`: send the value as a JSON number (`ValFormat: int`).
    LunaSetSystemSetting {
        category: String,
        setting: String,
        value: String,
        int_format: bool,
    },
    /// Several settings of one category at once (e.g. `-settings_picture {…}`).
    LunaSetSystemSettings { category: String, settings: Value },
    /// `-set_input_type`
    LunaSetDeviceInfo {
        input: String,
        icon: String,
        label: String,
    },
    /// Any other luna call: `uri` is a full `luna://…` URI.
    Luna { uri: String, params: Value },
    /// A virtual remote button press.
    Button(String),
    /// Several commands run in order; only the last result is printed
    /// (`-set_curvature`).
    Sequence(Vec<Command>),
}

impl Command {
    /// Commands that work before any device is configured (new in the Rust port;
    /// everything else first gets C++'s "No devices configured" error, even -help).
    pub fn is_setup(&self) -> bool {
        matches!(
            self,
            Command::Scan | Command::AddDevice { .. } | Command::Restart | Command::Setup
        )
    }
}

/// The names (lowercase, without `-`) of the commands for which [`Command::is_setup`] is
/// true, so a setup command with bad arguments still runs without devices and can
/// report its own error.
pub fn is_setup_name(name: &str) -> bool {
    matches!(name, "scan" | "add_device" | "restart" | "setup")
}

/// A command plus the device selectors (IDs or names) it applies to.
/// No selectors means all devices.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedCommand {
    pub command: Command,
    pub devices: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParseErrorKind {
    MissingArgument,
    /// The JSON parser's message.
    InvalidJson(String),
    /// Holds the list of valid arguments (`ValidArgs`).
    InvalidArgument(String),
    /// A specific problem with an argument; the text is the error message.
    Invalid(String),
    InvalidCommand,
}

/// A command that could not be parsed. Printed as a JSON object, like the C++ CLI.
#[derive(Debug, Clone, PartialEq)]
pub struct ParseError {
    pub kind: ParseErrorKind,
    /// The command name, lowercased and without the leading `-`.
    pub command: String,
}

impl ParseError {
    /// Port of: LGTV Companion Console/Console.cpp ProcessCommand() (error output)
    pub fn to_json(&self) -> Value {
        let mut err = Map::new();
        let message = match &self.kind {
            ParseErrorKind::MissingArgument => "Missing argument.".to_string(),
            // PORT-NOTE: the parser message differs from nlohmann's
            // ("[json.exception.parse_error.101] …"); only the prefix is the same.
            ParseErrorKind::InvalidJson(e) => format!("Invalid JSON: {e}"),
            ParseErrorKind::InvalidArgument(valid) => {
                err.insert("ValidArgs".into(), valid.clone().into());
                "Invalid argument.".to_string()
            }
            ParseErrorKind::InvalidCommand => "Invalid command.".to_string(),
            ParseErrorKind::Invalid(message) => message.clone(),
        };
        err.insert("error".into(), message.into());
        err.insert("command".into(), self.command.clone().into());
        Value::Object(err)
    }
}

/// Group the command-line arguments (without the program name) into commands:
/// every argument that starts with `-` starts a new command.
///
/// Port of: LGTV Companion Console/Console.cpp main() (argument grouping)
// PORT-NOTE: this means a negative number can't be passed as an argument
// (`-colortemperature -10` is two commands), even when quoted, because the shell
// removes the quotes. Kept for parity.
pub fn split_command_line(args: &[String]) -> Vec<Vec<String>> {
    let mut commands = Vec::new();
    let mut words: Vec<String> = Vec::new();
    for arg in args {
        if arg.starts_with('-') && !words.is_empty() {
            commands.push(std::mem::take(&mut words));
        }
        words.push(arg.clone());
    }
    if !words.is_empty() {
        commands.push(words);
    }
    commands
}

/// The words from `offset` on are device selectors.
///
/// Port of: LGTV Companion Console/Console.cpp _Devices()
fn devices_from(words: &[String], offset: usize) -> Vec<String> {
    words
        .get(offset..)
        .map(<[String]>::to_vec)
        .unwrap_or_default()
}

/// The single byte at `index` as text, like C++ `substr(index, 1)`. Not a char
/// boundary (non-ASCII) gives a replacement character, which never validates.
fn byte_at(text: &str, index: usize) -> String {
    text.as_bytes()
        .get(index..index + 1)
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .unwrap_or_default()
}

fn parse_json(text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|e| e.to_string())
}

fn words_of(list: &[&str], devices: Vec<String>) -> Vec<String> {
    list.iter().map(|s| s.to_string()).chain(devices).collect()
}

/// Parse one command (its first word starts with `-`).
///
/// Port of: LGTV Companion Console/Console.cpp ProcessCommand()
pub fn parse_command(words: &[String]) -> Result<ParsedCommand, ParseError> {
    let first = words.first().map(String::as_str).unwrap_or_default();
    let command = first.get(1..).unwrap_or_default().to_ascii_lowercase();
    let n = words.len();

    let error = |kind| ParseError {
        kind,
        command: command.clone(),
    };
    let missing = || Err(error(ParseErrorKind::MissingArgument));
    let invalid_argument = |valid: &str| Err(error(ParseErrorKind::InvalidArgument(valid.into())));
    let invalid_json = |e: String| error(ParseErrorKind::InvalidJson(e));
    let parsed = |command: Command, offset: usize| {
        Ok(ParsedCommand {
            command,
            devices: devices_from(words, offset),
        })
    };
    let request = |uri: &str, payload: Option<Value>, offset: usize| {
        parsed(
            Command::Request {
                uri: uri.to_string(),
                payload,
            },
            offset,
        )
    };

    match command.as_str() {
        "help" | "?" | "h" => parsed(Command::Help, n),

        // OUTPUT FORMATTING
        "output" => {
            if n < 2 {
                return missing();
            }
            match words[1].to_ascii_lowercase().as_str() {
                "friendly" => parsed(Command::Output(OutputFormat::Friendly), n),
                "default" => parsed(Command::Output(OutputFormat::Default), n),
                "key" if n > 2 => parsed(Command::Output(OutputFormat::Key(words[2].clone())), n),
                "key" => missing(),
                _ => invalid_argument("default friendly key"),
            }
        }
        "of" => parsed(Command::Output(OutputFormat::Friendly), n),
        "od" => parsed(Command::Output(OutputFormat::Default), n),
        "ok" if n > 1 => parsed(Command::Output(OutputFormat::Key(words[1].clone())), n),
        "ok" => missing(),

        // POWER
        "poweron" | "screenon" => parsed(Command::PowerOn, 1),
        "poweroff" => parsed(Command::PowerOff, 1),
        "screenoff" => parsed(Command::ScreenOff, 1),

        // SETUP (new in the Rust port)
        "pair" => parsed(Command::Pair, 1),
        // Arguments after -scan are ignored, like after -help
        "scan" => parsed(Command::Scan, n),
        "restart" => parsed(Command::Restart, n),
        "setup" => parsed(Command::Setup, n),
        "add_device" => parse_add_device(words)
            .map_err(error)
            .and_then(|c| parsed(c, n)),

        // SET HDMI INPUT: -sethdmiX … or -sethdmi X …
        c if c.starts_with("sethdmi") => {
            let (argument, offset) = if c.len() > 7 {
                (byte_at(c, 7), 1)
            } else if n > 1 {
                (byte_at(&words[1], 0), 2)
            } else {
                (String::new(), 1)
            };
            if argument.is_empty() {
                return missing();
            }
            let argument = validate_argument(&argument, "1 2 3 4");
            if argument.is_empty() {
                return invalid_argument("1 2 3 4");
            }
            let payload = json!({ "id": format!("com.webos.app.hdmi{argument}") });
            request(LG_URI_LAUNCH, Some(payload), offset)
        }

        // AUDIO
        "volume" => {
            if n < 2 {
                return missing();
            }
            let volume = atoi(&words[1]).clamp(0, 100);
            request(LG_URI_SETVOLUME, Some(json!({ "volume": volume })), 2)
        }
        // PORT-NOTE: the C++ CLI sends the string "true", not a boolean. Kept.
        "mute" => request(LG_URI_SETMUTE, Some(json!({ "mute": "true" })), 1),
        "unmute" => request(LG_URI_SETMUTE, None, 1),

        // SERVICE MENU (rewritten to other commands, as in C++)
        "servicemenu" => {
            let rewritten = words_of(
                &[
                    "-start_app_with_param",
                    "com.webos.app.factorywin",
                    "{\"irKey\":\"inStart\"}",
                ],
                devices_from(words, 1),
            );
            parse_command(&rewritten)
        }
        "servicemenu_legacy_enable" | "servicemenu_legacy_disable" => {
            let flag = if command == "servicemenu_legacy_enable" {
                "{\"svcMenuFlag\":false}"
            } else {
                "{\"svcMenuFlag\":true}"
            };
            let rewritten = words_of(&["-settings_other", flag], devices_from(words, 1));
            parse_command(&rewritten)
        }
        "servicemenu_tpc_enable" | "servicemenu_tpc_disable" => parsed(
            Command::Luna {
                uri: LG_LUNA_SET_TPC.into(),
                params: json!({ "enable": command == "servicemenu_tpc_enable" }),
            },
            1,
        ),
        "servicemenu_gsr_enable" | "servicemenu_gsr_disable" => parsed(
            Command::Luna {
                uri: LG_LUNA_SET_GSR.into(),
                params: json!({ "enable": command == "servicemenu_gsr_enable" }),
            },
            1,
        ),
        "freesyncinfo" => {
            let rewritten = words_of(
                &[
                    "-start_app_with_param",
                    "com.webos.app.tvhotkey",
                    "{\"activateType\":\"freesync-info\"}",
                ],
                devices_from(words, 1),
            );
            parse_command(&rewritten)
        }

        // BUTTONS
        "button" => {
            if n < 2 {
                return missing();
            }
            let button = validate_argument(&words[1], buttons());
            if button.is_empty() {
                return invalid_argument(buttons());
            }
            parsed(Command::Button(button), 2)
        }
        "button_nocheck" => {
            if n < 2 {
                return missing();
            }
            parsed(Command::Button(words[1].clone()), 2)
        }

        // LUNA SETTINGS WITH A JSON PAYLOAD
        "settings_picture" | "settings_other" | "settings_options" => {
            if n < 2 {
                return missing();
            }
            let settings = parse_json(&words[1]).map_err(invalid_json)?;
            let category = match command.as_str() {
                "settings_picture" => "picture",
                "settings_other" => "other",
                _ => "option",
            };
            parsed(
                Command::LunaSetSystemSettings {
                    category: category.into(),
                    settings,
                },
                2,
            )
        }

        // GENERIC REQUESTS
        "request" => {
            if n < 2 {
                return missing();
            }
            request(&words[1], None, 2)
        }
        "request_with_param" => {
            if n < 3 {
                return missing();
            }
            let payload = parse_json(&words[2]).map_err(invalid_json)?;
            request(&words[1], Some(payload), 3)
        }
        "start_app" => {
            if n < 2 {
                return missing();
            }
            request(LG_URI_LAUNCH, Some(json!({ "id": words[1] })), 2)
        }
        "start_app_with_param" => {
            if n < 3 {
                return missing();
            }
            let params = parse_json(&words[2]).map_err(invalid_json)?;
            request(
                LG_URI_LAUNCH,
                Some(json!({ "id": words[1], "params": params })),
                3,
            )
        }
        "close_app" => {
            if n < 2 {
                return missing();
            }
            request(LG_URI_CLOSE, Some(json!({ "id": words[1] })), 2)
        }
        "set_input_type" => {
            if n < 4 {
                return missing();
            }
            parsed(
                Command::LunaSetDeviceInfo {
                    input: words[1].clone(),
                    icon: words[2].clone(),
                    label: words[3].clone(),
                },
                4,
            )
        }

        // CURVATURE (LG OLED Flex)
        "set_curve_preset" => {
            if n < 2 {
                return missing();
            }
            let preset = match words[1].as_str() {
                "0" | "flat" | "Flat" => "flat".to_string(),
                p @ ("1" | "2" | "3") => format!("curvature{p}"),
                _ => return invalid_argument("Flat 1 2 3"),
            };
            parsed(
                Command::Luna {
                    uri: LG_LUNA_SET_CURVE_PRESET.into(),
                    params: json!({ "type": preset, "reason": "com.pal.app.settings" }),
                },
                2,
            )
        }
        "adjust_curve_preset" => {
            if n < 3 {
                return missing();
            }
            let preset = match words[1].as_str() {
                p @ ("1" | "2" | "3") => format!("curvature{p}"),
                _ => return invalid_argument("[1,2,3] [0-100]"),
            };
            let curve = atoi(&words[2]).clamp(0, 100);
            parsed(
                Command::Luna {
                    uri: LG_LUNA_ADJUST_CURVE_PRESET.into(),
                    params: json!({ "type": preset, "value": format!("{curve}%") }),
                },
                3,
            )
        }
        "set_curvature" => {
            if n < 2 {
                return missing();
            }
            let argument = if words[1] == "flat" || words[1] == "Flat" {
                "flat".to_string()
            } else {
                atoi(&words[1]).clamp(0, 100).to_string()
            };
            let devices = devices_from(words, 2);
            if argument == "flat" || argument == "0" {
                return parse_command(&words_of(&["-set_curve_preset", "flat"], devices));
            }
            // Adjust presets 2 and 3 to the value, then select 3 and 2 (in that order).
            let steps = [
                words_of(&["-adjust_curve_preset", "2", &argument], devices.clone()),
                words_of(&["-adjust_curve_preset", "3", &argument], devices.clone()),
                words_of(&["-set_curve_preset", "3"], devices.clone()),
                words_of(&["-set_curve_preset", "2"], devices.clone()),
            ];
            let mut commands = Vec::new();
            for step in &steps {
                commands.push(parse_command(step)?.command);
            }
            Ok(ParsedCommand {
                command: Command::Sequence(commands),
                devices,
            })
        }

        "get_system_settings" => {
            if n < 3 {
                return missing();
            }
            let keys = parse_json(&words[2]).map_err(invalid_json)?;
            request(
                LG_URI_GET_SYSTEM_SETTINGS,
                Some(json!({ "category": words[1], "keys": keys })),
                3,
            )
        }

        // EVERYTHING ELSE: the settings table (lg_api_commands.h)
        _ => match setting_command(&command) {
            Some(setting) => parse_setting(&setting, words).map_err(error),
            None => Err(error(ParseErrorKind::InvalidCommand)),
        },
    }
}

/// Port of: LGTV Companion Console/Console.cpp ProcessCommand() (settings table branch)
/// `-add_device <ip> [mac] [name]` (plan.md decisions 2026-12-11): the word after the
/// IP is the MAC if it is one; a word that looks like a MAC but isn't valid is an
/// error; otherwise it starts the name, and all remaining words form the name
/// (joined with spaces, so an unquoted `Living room` works).
fn parse_add_device(words: &[String]) -> Result<Command, ParseErrorKind> {
    use crate::setup::{looks_like_mac, normalize_mac, parse_ip};
    let ip_text = words.get(1).ok_or(ParseErrorKind::MissingArgument)?;
    let ip = parse_ip(ip_text)
        .ok_or_else(|| ParseErrorKind::Invalid("The IP address is invalid.".into()))?;
    let mut rest = words.get(2..).unwrap_or_default();
    let mut mac = None;
    if let Some(first) = rest.first() {
        if let Some(normalized) = normalize_mac(first) {
            mac = Some(normalized);
            rest = &rest[1..];
        } else if looks_like_mac(first) {
            return Err(ParseErrorKind::Invalid(
                "The MAC address is invalid.".into(),
            ));
        }
    }
    let name = rest.join(" ");
    Ok(Command::AddDevice {
        ip,
        mac,
        name: (!name.is_empty()).then_some(name),
    })
}

fn parse_setting(
    setting: &SettingCommand,
    words: &[String],
) -> Result<ParsedCommand, ParseErrorKind> {
    if words.len() < 2 {
        return Err(ParseErrorKind::MissingArgument);
    }
    let argument = if setting.min != -1 {
        // numeric setting: clamp to [min, max] (in this order, as C++ does)
        let mut value = atoi(&words[1]);
        if value < setting.min {
            value = setting.min;
        }
        if value > setting.max {
            value = setting.max;
        }
        value.to_string()
    } else {
        validate_argument(&words[1], &setting.arguments)
    };
    if argument.is_empty() {
        return Err(ParseErrorKind::InvalidArgument(setting.arguments.clone()));
    }
    let int_format = setting.format == "int";
    let devices = devices_from(words, 2);

    // Settings named `<name>_hdmiN` are sent nested: {"<name>":{"hdmiN":<value>}}
    if let Some(pos) = setting.setting.find("_hdmi") {
        let name = &setting.setting[..pos];
        let input = byte_at(&setting.setting, pos + 5);
        let value = if int_format {
            // PORT-NOTE: C++ inserts the text into a JSON template and parses it;
            // a non-number would crash there. Numeric settings always give a number.
            argument
                .parse::<i64>()
                .map(Value::from)
                .unwrap_or(Value::String(argument))
        } else {
            Value::String(argument)
        };
        let mut inner = Map::new();
        inner.insert(format!("hdmi{input}"), value);
        let mut settings = Map::new();
        settings.insert(name.to_string(), Value::Object(inner));
        return Ok(ParsedCommand {
            command: Command::LunaSetSystemSettings {
                category: setting.category.clone(),
                settings: Value::Object(settings),
            },
            devices,
        });
    }
    Ok(ParsedCommand {
        command: Command::LunaSetSystemSetting {
            category: setting.category.clone(),
            setting: setting.setting.clone(),
            value: argument,
            int_format,
        },
        devices,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &[&str]) -> Vec<String> {
        line.iter().map(|s| s.to_string()).collect()
    }

    fn parse(line: &[&str]) -> Result<ParsedCommand, ParseError> {
        parse_command(&words(line))
    }

    fn error_json(line: &[&str]) -> String {
        parse(line).unwrap_err().to_json().to_string()
    }

    fn devices(line: &[&str]) -> Vec<String> {
        parse(line).unwrap().devices
    }

    #[test]
    fn splits_at_hyphens() {
        let groups =
            split_command_line(&words(&["-of", "-poweron", "Device1", "OLED 42", "-mute"]));
        assert_eq!(
            groups,
            [
                words(&["-of"]),
                words(&["-poweron", "Device1", "OLED 42"]),
                words(&["-mute"])
            ]
        );
        assert!(split_command_line(&[]).is_empty());
        // a negative number starts a new command (C++ behaviour)
        assert_eq!(
            split_command_line(&words(&["-colortemperature", "-10"])).len(),
            2
        );
    }

    #[test]
    fn error_json_matches_cpp() {
        assert_eq!(
            error_json(&["-foo"]),
            r#"{"command":"foo","error":"Invalid command."}"#
        );
        assert_eq!(
            error_json(&["-Volume"]),
            r#"{"command":"volume","error":"Missing argument."}"#
        );
        assert_eq!(
            error_json(&["-picturemode", "nope"]),
            format!(
                r#"{{"ValidArgs":"{}","command":"picturemode","error":"Invalid argument."}}"#,
                setting_command("picturemode").unwrap().arguments
            )
        );
        assert!(
            error_json(&["-request_with_param", "a/b", "{x"])
                .starts_with(r#"{"command":"request_with_param","error":"Invalid JSON: "#)
        );
        assert_eq!(
            error_json(&["-"]),
            r#"{"command":"","error":"Invalid command."}"#
        );
    }

    #[test]
    fn output_commands() {
        let out = |line: &[&str]| parse(line).unwrap().command;
        assert_eq!(out(&["-of"]), Command::Output(OutputFormat::Friendly));
        assert_eq!(
            out(&["-OUTPUT", "Default"]),
            Command::Output(OutputFormat::Default)
        );
        assert_eq!(
            out(&["-ok", "backlight"]),
            Command::Output(OutputFormat::Key("backlight".into()))
        );
        assert_eq!(
            out(&["-output", "key", "x"]),
            Command::Output(OutputFormat::Key("x".into()))
        );
        assert!(error_json(&["-ok"]).contains("Missing argument."));
        assert!(error_json(&["-output", "key"]).contains("Missing argument."));
        assert!(
            error_json(&["-output", "pretty"]).contains(r#""ValidArgs":"default friendly key""#)
        );
    }

    #[test]
    fn power_commands_take_devices() {
        let p = parse(&["-screenon", "Device1", "OLED"]).unwrap();
        assert_eq!(p.command, Command::PowerOn);
        assert_eq!(p.devices, ["Device1", "OLED"]);
        assert!(devices(&["-poweroff"]).is_empty());
    }

    #[test]
    fn pair_takes_devices() {
        let p = parse(&["-PAIR", "Device2", "Bedroom TV"]).unwrap();
        assert_eq!(p.command, Command::Pair);
        assert_eq!(p.devices, ["Device2", "Bedroom TV"]);
        assert!(devices(&["-pair"]).is_empty());
    }

    #[test]
    fn scan_takes_no_devices() {
        let p = parse(&["-Scan", "Device1"]).unwrap();
        assert_eq!(p.command, Command::Scan);
        assert!(p.devices.is_empty());
    }

    fn add_device(line: &[&str]) -> Command {
        parse(line).unwrap().command
    }

    #[test]
    fn add_device_arguments() {
        let ip = std::net::Ipv4Addr::new(192, 168, 1, 56);
        let mac = Some("A8:23:FE:01:02:03".to_string());
        assert_eq!(
            add_device(&["-add_device", "192.168.1.56"]),
            Command::AddDevice {
                ip,
                mac: None,
                name: None
            }
        );
        assert_eq!(
            add_device(&["-ADD_DEVICE", "192.168.1.56", "a8-23-fe-01-02-03"]),
            Command::AddDevice {
                ip,
                mac: mac.clone(),
                name: None
            }
        );
        assert_eq!(
            add_device(&[
                "-add_device",
                "192.168.1.56",
                "a823fe010203",
                "Living",
                "room"
            ]),
            Command::AddDevice {
                ip,
                mac: mac.clone(),
                name: Some("Living room".into())
            }
        );
        assert_eq!(
            add_device(&["-add_device", "192.168.1.56", "Living room"]),
            Command::AddDevice {
                ip,
                mac: None,
                name: Some("Living room".into())
            }
        );
        // Device selectors don't apply: every word is part of the name
        assert!(
            parse(&["-add_device", "192.168.1.56", "TV", "Device1"])
                .unwrap()
                .devices
                .is_empty()
        );
    }

    #[test]
    fn add_device_errors() {
        assert_eq!(
            error_json(&["-add_device"]),
            r#"{"command":"add_device","error":"Missing argument."}"#
        );
        assert_eq!(
            error_json(&["-add_device", "192.168.1"]),
            r#"{"command":"add_device","error":"The IP address is invalid."}"#
        );
        assert_eq!(
            error_json(&["-add_device", "0.0.0.0"]),
            r#"{"command":"add_device","error":"The IP address is invalid."}"#
        );
        assert_eq!(
            error_json(&["-add_device", "192.168.1.56", "AA:BB:CC:DD:EE:F", "TV"]),
            r#"{"command":"add_device","error":"The MAC address is invalid."}"#
        );
    }

    #[test]
    fn setup_commands() {
        assert!(parse(&["-scan"]).unwrap().command.is_setup());
        assert!(parse(&["-restart"]).unwrap().command.is_setup());
        assert_eq!(parse(&["-setup"]).unwrap().command, Command::Setup);
        assert!(Command::Setup.is_setup() && is_setup_name("setup"));
        assert!(
            parse(&["-add_device", "10.0.0.2"])
                .unwrap()
                .command
                .is_setup()
        );
        for line in [
            &["-pair"][..],
            &["-help"],
            &["-of"],
            &["-poweron"],
            &["-mute"],
        ] {
            assert!(!parse(line).unwrap().command.is_setup(), "{line:?}");
        }
    }

    #[test]
    fn sethdmi_variants() {
        let hdmi = |n: &str| Command::Request {
            uri: LG_URI_LAUNCH.into(),
            payload: Some(json!({ "id": format!("com.webos.app.hdmi{n}") })),
        };
        let p = parse(&["-sethdmi2", "Device1"]).unwrap();
        assert_eq!((p.command, p.devices), (hdmi("2"), words(&["Device1"])));
        let p = parse(&["-setHDMI", "3x", "Device2"]).unwrap();
        assert_eq!((p.command, p.devices), (hdmi("3"), words(&["Device2"])));
        // only the first character counts
        assert_eq!(parse(&["-sethdmi12"]).unwrap().command, hdmi("1"));
        assert!(error_json(&["-sethdmi"]).contains("Missing argument."));
        assert!(error_json(&["-sethdmi5"]).contains(r#""ValidArgs":"1 2 3 4""#));
        assert!(error_json(&["-sethdmié"]).contains("Invalid argument."));
    }

    #[test]
    fn audio_commands() {
        let req = |line: &[&str]| match parse(line).unwrap().command {
            Command::Request { uri, payload } => (uri, payload),
            other => panic!("not a request: {other:?}"),
        };
        assert_eq!(req(&["-volume", "150"]).1, Some(json!({ "volume": 100 })));
        assert_eq!(req(&["-volume", "abc"]).1, Some(json!({ "volume": 0 })));
        assert_eq!(
            req(&["-mute"]),
            (LG_URI_SETMUTE.into(), Some(json!({ "mute": "true" })))
        );
        assert_eq!(req(&["-unmute"]), (LG_URI_SETMUTE.into(), None));
        assert_eq!(devices(&["-volume", "5", "Device1"]), ["Device1"]);
    }

    #[test]
    fn rewritten_commands() {
        let p = parse(&["-servicemenu", "Device1"]).unwrap();
        assert_eq!(
            p.command,
            Command::Request {
                uri: LG_URI_LAUNCH.into(),
                payload: Some(
                    json!({ "id": "com.webos.app.factorywin", "params": { "irKey": "inStart" } })
                ),
            }
        );
        assert_eq!(p.devices, ["Device1"]);
        assert_eq!(
            parse(&["-servicemenu_legacy_enable"]).unwrap().command,
            Command::LunaSetSystemSettings {
                category: "other".into(),
                settings: json!({ "svcMenuFlag": false })
            }
        );
        assert_eq!(
            parse(&["-servicemenu_gsr_disable"]).unwrap().command,
            Command::Luna {
                uri: LG_LUNA_SET_GSR.into(),
                params: json!({ "enable": false })
            }
        );
    }

    #[test]
    fn buttons() {
        assert_eq!(
            parse(&["-button", "info"]).unwrap().command,
            Command::Button("INFO".into())
        );
        assert_eq!(
            parse(&["-button_nocheck", "foo"]).unwrap().command,
            Command::Button("foo".into())
        );
        let err = parse(&["-button", "nope"]).unwrap_err();
        assert_eq!(
            err.kind,
            ParseErrorKind::InvalidArgument(crate::lg_api::buttons().into())
        );
    }

    #[test]
    fn json_commands() {
        let p = parse(&[
            "-settings_options",
            "{\"quickStartMode\":\"on\"}",
            "Device1",
        ])
        .unwrap();
        assert_eq!(
            p.command,
            Command::LunaSetSystemSettings {
                category: "option".into(),
                settings: json!({ "quickStartMode": "on" })
            }
        );
        assert_eq!(p.devices, ["Device1"]);
        assert_eq!(
            parse(&["-get_system_settings", "picture", "[\"backlight\"]"])
                .unwrap()
                .command,
            Command::Request {
                uri: LG_URI_GET_SYSTEM_SETTINGS.into(),
                payload: Some(json!({ "category": "picture", "keys": ["backlight"] })),
            }
        );
        assert_eq!(
            parse(&["-request", "audio/volumeUp", "Device2"]).unwrap(),
            ParsedCommand {
                command: Command::Request {
                    uri: "audio/volumeUp".into(),
                    payload: None
                },
                devices: words(&["Device2"]),
            }
        );
        assert!(error_json(&["-request_with_param", "a/b"]).contains("Missing argument."));
        // Command names are case-insensitive, their arguments are passed on unchanged
        assert_eq!(
            parse(&["-REQUEST_with_PARAM", "Audio/SetVolume", "{\"Volume\":5}"])
                .unwrap()
                .command,
            Command::Request {
                uri: "Audio/SetVolume".into(),
                payload: Some(json!({ "Volume": 5 })),
            }
        );
        assert_eq!(
            parse(&["-Settings_Picture", "{\"BackLight\":\"x\"}"])
                .unwrap()
                .command,
            Command::LunaSetSystemSettings {
                category: "picture".into(),
                settings: json!({ "BackLight": "x" })
            }
        );
    }

    #[test]
    fn set_input_type() {
        let p = parse(&["-set_input_type", "HDMI_1", "pc", "PC", "Device1"]).unwrap();
        assert_eq!(
            p.command,
            Command::LunaSetDeviceInfo {
                input: "HDMI_1".into(),
                icon: "pc".into(),
                label: "PC".into()
            }
        );
        assert_eq!(p.devices, ["Device1"]);
        assert!(error_json(&["-set_input_type", "HDMI_1", "pc"]).contains("Missing argument."));
    }

    #[test]
    fn curvature() {
        let preset = |p: &str| Command::Luna {
            uri: LG_LUNA_SET_CURVE_PRESET.into(),
            params: json!({ "type": p, "reason": "com.pal.app.settings" }),
        };
        let adjust = |p: &str, v: &str| Command::Luna {
            uri: LG_LUNA_ADJUST_CURVE_PRESET.into(),
            params: json!({ "type": p, "value": v }),
        };
        assert_eq!(
            parse(&["-set_curve_preset", "Flat"]).unwrap().command,
            preset("flat")
        );
        assert!(error_json(&["-set_curve_preset", "FLAT"]).contains(r#""ValidArgs":"Flat 1 2 3""#));
        // C++ accepts 0, flat and Flat (but not FLAT), and 1-3
        for flat in ["0", "flat"] {
            assert_eq!(
                parse(&["-set_curve_preset", flat]).unwrap().command,
                preset("flat")
            );
        }
        for n in ["1", "2", "3"] {
            assert_eq!(
                parse(&["-set_curve_preset", n]).unwrap().command,
                preset(&format!("curvature{n}"))
            );
        }
        assert!(error_json(&["-set_curve_preset", "4"]).contains("Invalid argument."));
        assert_eq!(
            parse(&["-adjust_curve_preset", "1", "150"])
                .unwrap()
                .command,
            adjust("curvature1", "100%")
        );
        assert_eq!(
            parse(&["-set_curvature", "abc"]).unwrap().command,
            preset("flat")
        );
        let p = parse(&["-set_curvature", "40", "Device1"]).unwrap();
        assert_eq!(
            p.command,
            Command::Sequence(vec![
                adjust("curvature2", "40%"),
                adjust("curvature3", "40%"),
                preset("curvature3"),
                preset("curvature2"),
            ])
        );
        assert_eq!(p.devices, ["Device1"]);
    }

    #[test]
    fn settings_table_commands() {
        assert_eq!(
            parse(&["-backlight", "150", "Device1"]).unwrap(),
            ParsedCommand {
                command: Command::LunaSetSystemSetting {
                    category: "picture".into(),
                    setting: "backlight".into(),
                    value: "100".into(),
                    int_format: false,
                },
                devices: words(&["Device1"]),
            }
        );
        let value = |line: &[&str]| match parse(line).unwrap().command {
            Command::LunaSetSystemSetting { value, .. } => value,
            other => panic!("unexpected {other:?}"),
        };
        assert_eq!(value(&["-colortemperature", "-99"]), "-50");
        assert_eq!(value(&["-HdrDynamicToneMapping", "hgig"]), "HGIG");
        match parse(&["-blackstabilizer", "5"]).unwrap().command {
            Command::LunaSetSystemSetting { int_format, .. } => assert!(int_format),
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(
            parse(&["-gamemode_hdmi2", "ON"]).unwrap().command,
            Command::LunaSetSystemSettings {
                category: "other".into(),
                settings: json!({ "gameMode": { "hdmi2": "on" } })
            }
        );
        // uppercase HDMI in the setting name is not nested
        assert!(matches!(
            parse(&["-uhddeepcolor_hdmi1", "on"]).unwrap().command,
            Command::LunaSetSystemSetting { .. }
        ));
        assert!(error_json(&["-backlight"]).contains("Missing argument."));
        // Commandline.md lists the arcperapp values with a leading "_" (_21x9), but the
        // settings table, and so C++, accepts them without it
        assert!(parse(&["-arcperapp", "21x9"]).is_ok());
        assert!(error_json(&["-arcperapp", "_21x9"]).contains("Invalid argument."));
    }

    /// Every table entry parses with a valid argument (catches table changes on merge).
    #[test]
    fn every_setting_parses() {
        for name in crate::lg_api::setting_command_names() {
            let setting = setting_command(name).unwrap();
            let argument = if setting.min != -1 {
                setting.min.to_string()
            } else {
                crate::tools::stringsplit(&setting.arguments, " ")[0].clone()
            };
            let line = words(&[&format!("-{name}"), &argument]);
            assert!(parse_command(&line).is_ok(), "-{name} {argument}");
        }
    }
}
