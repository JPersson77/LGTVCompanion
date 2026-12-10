//! LG API constants and tables shared with the C++ app.
//!
//! The settings table (`lg_api_commands.h`) and the button list (`lg_api_buttons.h`)
//! are C++ raw string literals containing JSON. They are embedded here unchanged from
//! `Common/`, so settings and buttons added on `master` reach the Rust CLI on merge.

use serde_json::{Map, Value};
use std::sync::OnceLock;

// SSAP endpoints. Port of: Common/lg_api.h
pub const LG_URI_SCREENON: &str = "com.webos.service.tvpower/power/turnOnScreen";
pub const LG_URI_SCREENOFF: &str = "com.webos.service.tvpower/power/turnOffScreen";
pub const LG_URI_POWEROFF: &str = "system/turnOff";
pub const LG_URI_CREATEALERT: &str = "system.notifications/createAlert";
pub const LG_URI_CLOSEALERT: &str = "system.notifications/closeAlert";
pub const LG_URI_GETPOWERSTATE: &str = "com.webos.service.tvpower/power/getPowerState";
pub const LG_URI_GETFOREGROUNDAPP: &str = "com.webos.applicationManager/getForegroundAppInfo";
pub const LG_URI_GETINPUTSOCKET: &str = "com.webos.service.networkinput/getPointerInputSocket";
pub const LG_URI_LAUNCH: &str = "system.launcher/launch";
pub const LG_URI_CLOSE: &str = "system.launcher/close";
pub const LG_URI_SETMUTE: &str = "audio/setMute";
pub const LG_URI_SETVOLUME: &str = "audio/setVolume";
pub const LG_URI_GET_SYSTEM_SETTINGS: &str = "settings/getSystemSettings";
pub const LG_LUNA_SET_SYSTEM_SETT: &str = "luna://com.webos.settingsservice/setSystemSettings";
pub const LG_LUNA_SET_DEVICE_INFO: &str = "luna://com.webos.service.eim/setDeviceInfo";
pub const LG_LUNA_SET_CURVE_PRESET: &str = "luna://com.webos.service.rollingscreen/changeCurve";
pub const LG_LUNA_ADJUST_CURVE_PRESET: &str =
    "luna://com.webos.service.rollingscreen/updateCurvature";
pub const LG_LUNA_SET_TPC: &str = "luna://com.webos.service.oledepl/setTemporalPeakControl";
pub const LG_LUNA_SET_GSR: &str = "luna://com.webos.service.oledepl/setGlobalStressReduction";

// Requests defined as C++ string literals (`#define`s in Common/lg_api.h). Copied
// verbatim; the test `cpp_string_defines_match_lg_api_h` fails if lg_api.h changes.
// Port of: Common/lg_api.h LG_HANDSHAKE_NOTPAIRED_V3, LG_HANDSHAKE_PAIRED_V3
// (generic, signature-free V3 manifest; V1/V2 are legacy and not ported),
// JSON_LUNA_SET_WOL, JSON_LUNA_CLOSE_ALERT.
/// Register without a pairing key: the TV shows the pairing prompt.
pub const LG_HANDSHAKE_NOTPAIRED_V3: &str = r##"{"type":"register","id":"register_0","payload":{"forcePairing":false,"pairingType":"PROMPT","manifest":{"manifestVersion":1,"permissions":["LAUNCH","LAUNCH_WEBAPP","APP_TO_APP","CLOSE","TEST_OPEN","TEST_PROTECTED","CONTROL_AUDIO","CONTROL_DISPLAY","CONTROL_INPUT_JOYSTICK","CONTROL_INPUT_MEDIA_RECORDING","CONTROL_INPUT_MEDIA_PLAYBACK","CONTROL_INPUT_TV","CONTROL_POWER","CONTROL_TV_SCREEN","READ_APP_STATUS","READ_CURRENT_CHANNEL","READ_INPUT_DEVICE_LIST","READ_NETWORK_STATE","READ_RUNNING_APPS","READ_TV_CHANNEL_LIST","WRITE_NOTIFICATION_TOAST","READ_POWER_STATE","READ_COUNTRY_INFO","READ_SETTINGS","CONTROL_INPUT_TEXT","CONTROL_MOUSE_AND_KEYBOARD","WRITE_SETTINGS","WRITE_NOTIFICATION_ALERT","READ_INSTALLED_APPS","READ_RUNNING_APPS","READ_UPDATE_INFO"]}}}"##;
/// Register with a pairing key; `#CLIENTKEY#` is replaced by the key.
pub const LG_HANDSHAKE_PAIRED_V3: &str = r##"{"type":"register","id":"register_0","payload":{"forcePairing":false,"pairingType":"PROMPT","client-key":"#CLIENTKEY#","manifest":{"manifestVersion":1,"permissions":["LAUNCH","LAUNCH_WEBAPP","APP_TO_APP","CLOSE","TEST_OPEN","TEST_PROTECTED","CONTROL_AUDIO","CONTROL_DISPLAY","CONTROL_INPUT_JOYSTICK","CONTROL_INPUT_MEDIA_RECORDING","CONTROL_INPUT_MEDIA_PLAYBACK","CONTROL_INPUT_TV","CONTROL_POWER","CONTROL_TV_SCREEN","READ_APP_STATUS","READ_CURRENT_CHANNEL","READ_INPUT_DEVICE_LIST","READ_NETWORK_STATE","READ_RUNNING_APPS","READ_TV_CHANNEL_LIST","WRITE_NOTIFICATION_TOAST","READ_POWER_STATE","READ_COUNTRY_INFO","READ_SETTINGS","CONTROL_INPUT_TEXT","CONTROL_MOUSE_AND_KEYBOARD","WRITE_SETTINGS","WRITE_NOTIFICATION_ALERT","READ_INSTALLED_APPS","READ_RUNNING_APPS","READ_UPDATE_INFO"]}}}"##;
/// Turn on "wake via network" (`wolwowlOnOff`): an alert whose close action sets it.
pub const JSON_LUNA_SET_WOL: &str = r##"{"id":"luna_request","payload":{"buttons":[{"label":"","onClick":"luna://com.webos.settingsservice/setSystemSettings","params":{"category":"network","settings":{"wolwowlOnOff":"true"}}}],"message":" ","onclose":{"params":{"category":"network","settings":{"wolwowlOnOff":"true"}},"uri":"luna://com.webos.settingsservice/setSystemSettings"},"onfail":{"params":{"category":"network","settings":{"wolwowlOnOff":"true"}},"uri":"luna://com.webos.settingsservice/setSystemSettings"}},"type":"request","uri":"ssap://system.notifications/createAlert"}"##;
/// Close that alert; `#ARG#` is replaced by the alert ID (after its first `-`).
pub const JSON_LUNA_CLOSE_ALERT: &str = r##"{"type":"request","id":"closeLunaAlert","uri":"ssap://system.notifications/closeAlert","payload":{"alertId":"com.webos.service.apiadapter-#ARG#"}}"##;

const COMMANDS_H: &str = include_str!("../../../Common/lg_api_commands.h");
const BUTTONS_H: &str = include_str!("../../../Common/lg_api_buttons.h");

/// Return the text inside a C++ raw string literal `R"( ... )"`.
/// Line endings are normalised to `\n`, as the C++ compiler does for source files.
pub(crate) fn raw_string_literal(header: &str) -> String {
    let normalized = header.replace("\r\n", "\n");
    normalized
        .trim()
        .strip_prefix("R\"(")
        .and_then(|s| s.strip_suffix(")\""))
        .expect("embedded header is not a C++ raw string literal R\"( ... )\"")
        .to_string()
}

/// One entry of the settings table, with the C++ defaults for missing fields.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingCommand {
    pub category: String,
    pub setting: String,
    /// Space-separated list of valid values (enum settings), or "".
    pub arguments: String,
    /// -1 when not present (as in C++).
    pub max: i32,
    /// -1 when not present; a numeric setting is one whose `min` is not -1.
    pub min: i32,
    /// "int" or "".
    pub format: String,
}

// `OnceLock` is a thread-safe "initialise on first use" static, like a C++
// function-local `static` variable.
fn settings_table() -> &'static Map<String, Value> {
    static TABLE: OnceLock<Map<String, Value>> = OnceLock::new();
    TABLE.get_or_init(
        || match serde_json::from_str(&raw_string_literal(COMMANDS_H)) {
            Ok(Value::Object(map)) => map,
            _ => panic!("Common/lg_api_commands.h does not contain a JSON object"),
        },
    )
}

/// Look up a settings command by its (lowercase) command name, e.g. "backlight".
///
/// Port of: LGTV Companion Console/Console.cpp ProcessCommand() (settings table branch)
pub fn setting_command(name: &str) -> Option<SettingCommand> {
    let entry = settings_table().get(name)?;
    let text = |key: &str| {
        entry
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let number = |key: &str| {
        entry
            .get(key)
            .and_then(crate::config::cpp_int)
            .unwrap_or(-1)
    };
    Some(SettingCommand {
        category: text("Category"),
        setting: text("Setting"),
        arguments: text("Argument"),
        max: number("Max"),
        min: number("Min"),
        format: text("ValFormat"),
    })
}

/// Names of all settings commands, in table (alphabetical) order.
pub fn setting_command_names() -> impl Iterator<Item = &'static str> {
    settings_table().keys().map(String::as_str)
}

/// All valid `-button` names as one space-separated string, each followed by a space
/// (so there is a trailing space, and AMAZON / NETFLIX appear twice, as in C++).
/// This exact string is also shown as `ValidArgs` for an invalid button.
///
/// Port of: Common/preferences.cpp Preferences::Preferences() (lg_api_buttons)
pub fn buttons() -> &'static str {
    static BUTTONS: OnceLock<String> = OnceLock::new();
    BUTTONS.get_or_init(|| {
        let json: Value = serde_json::from_str(&raw_string_literal(BUTTONS_H))
            .expect("Common/lg_api_buttons.h does not contain valid JSON");
        let mut list = String::new();
        for button in json["Buttons"].as_array().into_iter().flatten() {
            list.push_str(button.as_str().unwrap_or_default());
            list.push(' ');
        }
        list
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_table_loads() {
        let backlight = setting_command("backlight").unwrap();
        assert_eq!(backlight.category, "picture");
        assert_eq!(backlight.setting, "backlight");
        assert_eq!((backlight.min, backlight.max), (0, 100));
        assert_eq!(backlight.arguments, "");

        let gamemode = setting_command("gamemode_hdmi1").unwrap();
        assert_eq!(gamemode.setting, "gameMode_hdmi1");
        assert_eq!((gamemode.min, gamemode.max), (-1, -1));
        assert_eq!(gamemode.arguments, "off on");

        assert_eq!(setting_command("lowleveladjustment").unwrap().format, "int");
        assert!(setting_command("nosuchsetting").is_none());
        assert!(setting_command_names().count() > 70);
    }

    #[test]
    fn buttons_list_matches_cpp_string() {
        let list = buttons();
        assert!(list.starts_with("LEFT RIGHT UP DOWN "));
        assert!(list.ends_with("8 9 "));
        assert_eq!(list.matches("AMAZON ").count(), 2);
    }

    /// The value of `#define NAME L"…"` (or `"…"`) in lg_api.h, with `\"` and `\\`
    /// unescaped.
    fn cpp_string_define(header: &str, name: &str) -> String {
        let line = header
            .lines()
            .find(|line| {
                let mut words = line.split_whitespace();
                words.next() == Some("#define") && words.next() == Some(name)
            })
            .unwrap_or_else(|| panic!("#define {name} not found in lg_api.h"));
        let start = line.find('"').expect("no string literal") + 1;
        let mut value = String::new();
        let mut chars = line[start..].chars();
        while let Some(c) = chars.next() {
            match c {
                '\\' => value.push(chars.next().expect("dangling backslash")),
                '"' => return value,
                c => value.push(c),
            }
        }
        panic!("unterminated string literal for {name}");
    }

    #[test]
    fn cpp_string_defines_match_lg_api_h() {
        let header = include_str!("../../../Common/lg_api.h");
        let defines = [
            ("LG_HANDSHAKE_NOTPAIRED_V3", LG_HANDSHAKE_NOTPAIRED_V3),
            ("LG_HANDSHAKE_PAIRED_V3", LG_HANDSHAKE_PAIRED_V3),
            ("JSON_LUNA_SET_WOL", JSON_LUNA_SET_WOL),
            ("JSON_LUNA_CLOSE_ALERT", JSON_LUNA_CLOSE_ALERT),
        ];
        for (name, rust_copy) in defines {
            assert_eq!(cpp_string_define(header, name), rust_copy, "{name} differs");
        }
        // and they are valid JSON (after filling in the placeholders)
        for text in [
            LG_HANDSHAKE_NOTPAIRED_V3.to_string(),
            LG_HANDSHAKE_PAIRED_V3.replace("#CLIENTKEY#", "key"),
            JSON_LUNA_SET_WOL.to_string(),
            JSON_LUNA_CLOSE_ALERT.replace("#ARG#", "1"),
        ] {
            serde_json::from_str::<Value>(&text).expect("valid JSON");
        }
    }

    #[test]
    fn raw_string_literal_strips_wrapper() {
        assert_eq!(raw_string_literal("R\"(\r\nabc\r\n)\"\r\n"), "\nabc\n");
    }
}
