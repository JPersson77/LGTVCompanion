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

    #[test]
    fn raw_string_literal_strips_wrapper() {
        assert_eq!(raw_string_literal("R\"(\r\nabc\r\n)\"\r\n"), "\nabc\n");
    }
}
