//! Reading the C++-compatible configuration file (`config.json`).
//!
//! The file format belongs to the C++ app (`Common/preferences.cpp`): top-level keys
//! `Device1`, `Device2`, … hold the TVs, and the key `"LGTV Companion"` holds the
//! global settings. Only the fields the CLI needs are interpreted; the whole parsed
//! document is kept in [`Config::raw`] so later writes can amend the file instead of
//! regenerating it.

use serde_json::{Map, Value};
use std::fmt;
use std::path::Path;

/// Key of the global settings object.
pub const PREFS_NODE: &str = "LGTV Companion";
pub const DEFAULT_SUBNET: &str = "255.255.255.0";
pub const DEFAULT_POWER_ON_TIMEOUT: i32 = 40;
const NAME_PREFIX: &str = "[LG] webOS TV ";

/// How Wake-on-LAN packets are addressed (config key `WOL`, values 1-4).
// Port of: Common/device.h WOL_TYPE_*
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeMethod {
    /// 1: 255.255.255.255
    NetworkBroadcast,
    /// 2: the TV's IP address
    Ip,
    /// 3: the subnet's broadcast address
    SubnetBroadcast,
    /// 4: all of the above (service behaviour)
    Auto,
}

impl WakeMethod {
    /// Values outside 1-4 are clamped, as in C++.
    pub fn from_config_value(value: i32) -> Self {
        match value.clamp(1, 4) {
            1 => WakeMethod::NetworkBroadcast,
            2 => WakeMethod::Ip,
            3 => WakeMethod::SubnetBroadcast,
            _ => WakeMethod::Auto,
        }
    }

    pub fn config_value(self) -> i32 {
        match self {
            WakeMethod::NetworkBroadcast => 1,
            WakeMethod::Ip => 2,
            WakeMethod::SubnetBroadcast => 3,
            WakeMethod::Auto => 4,
        }
    }
}

/// One configured TV.
// Port of: Common/device.h struct Device (defaults included)
#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    /// The top-level key, e.g. "Device1".
    pub id: String,
    pub ip: String,
    /// As written in the file; use [`crate::parse_mac`] to get bytes.
    pub mac_addresses: Vec<String>,
    /// The pairing key ("client-key"); empty when not paired.
    pub session_key: String,
    pub name: String,
    pub unique_device_key: String,
    pub subnet: String,
    pub enabled: bool,
    pub wake_method: WakeMethod,
    pub source_hdmi_input: i32,
    pub check_hdmi_input_when_power_off: bool,
    pub set_hdmi_input_on_power_on: bool,
    pub set_hdmi_input_on_power_on_delay: i32,
    /// Use TLS on port 3001 (config key `NewSockConnect`), else plain on 3000.
    pub ssl: bool,
    pub persistent_connection_level: i32,
    /// Windows network interface LUID (`NicLuid`); 0 = none.
    pub network_interface_luid: u64,
}

impl Default for Device {
    fn default() -> Self {
        Device {
            id: String::new(),
            ip: String::new(),
            mac_addresses: Vec::new(),
            session_key: String::new(),
            name: String::new(),
            unique_device_key: String::new(),
            subnet: DEFAULT_SUBNET.to_string(),
            enabled: true,
            wake_method: WakeMethod::Auto,
            source_hdmi_input: 1,
            check_hdmi_input_when_power_off: false,
            set_hdmi_input_on_power_on: false,
            set_hdmi_input_on_power_on_delay: 1,
            ssl: true,
            persistent_connection_level: 0,
            network_interface_luid: 0,
        }
    }
}

/// The loaded configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// `Version` of the file; 0 when the file had none (then no devices are loaded).
    pub version_loaded: i32,
    /// Seconds to keep trying to power on (`PowerOnTimeOut`, clamped to 5-100).
    pub power_on_timeout: i32,
    /// `MuteSpeakers`.
    pub mute_speakers: bool,
    /// In file order, which is alphabetical by key: Device1, Device10, Device2, …
    pub devices: Vec<Device>,
    /// The whole parsed file (Null if there was no file).
    pub raw: Value,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            version_loaded: 0,
            power_on_timeout: DEFAULT_POWER_ON_TIMEOUT,
            mute_speakers: false,
            devices: Vec::new(),
            raw: Value::Null,
        }
    }
}

/// Why the configuration could not be loaded. The C++ app reports all of these as
/// "Could not load the configuration file."
#[derive(Debug)]
pub enum ConfigError {
    /// The file is not valid JSON.
    Parse(serde_json::Error),
    /// Valid JSON, but a value has a type the C++ reader would throw on.
    Invalid(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Parse(e) => write!(f, "invalid JSON: {e}"),
            ConfigError::Invalid(what) => write!(f, "invalid configuration: {what}"),
        }
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    /// Load the configuration file. A file that can't be opened (e.g. doesn't exist)
    /// gives an empty configuration, as in C++.
    pub fn load(path: &Path) -> Result<Config, ConfigError> {
        match std::fs::read(path) {
            Ok(bytes) => Config::from_bytes(&bytes),
            Err(_) => Ok(Config::default()),
        }
    }

    /// Parse the contents of a configuration file. A UTF-8 byte order mark is
    /// skipped, as nlohmann::json does.
    pub fn from_bytes(bytes: &[u8]) -> Result<Config, ConfigError> {
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
        let raw: Value = serde_json::from_slice(bytes).map_err(ConfigError::Parse)?;
        Config::from_value(raw)
    }

    /// Interpret a parsed configuration document.
    ///
    /// Port of: Common/preferences.cpp Preferences::Preferences()
    /// (only the fields Stage 1 needs, plus the type checks that make C++ throw)
    pub fn from_value(raw: Value) -> Result<Config, ConfigError> {
        let mut config = Config::default();
        // The block limits how long `node` borrows `raw`, so `raw` can be moved into
        // `config` afterwards. (Rust tracks borrows like this at compile time.)
        {
            let node = prefs_node(&raw)?;
            // "If this key is found it is assumed the config file has been populated"
            let version = node.and_then(|n| n.get("Version")).and_then(cpp_int);
            if let (Some(node), Some(version), Some(root)) = (node, version, raw.as_object()) {
                config.version_loaded = version;

                // Lists the C++ reader converts with get<std::string>() (throws otherwise)
                for key in [
                    "LocalEventLogRestartString",
                    "LocalEventLogShutdownString",
                    "IdleWhiteList",
                    "IdleFsExclusions",
                ] {
                    string_items(node.get(key), key)?;
                }
                // Each process-list entry is indexed with ["Binary"] etc. (throws if not an object)
                for entry in cpp_items(node.get("BlankWhenIdleProcessList")) {
                    if !(entry.is_object() || entry.is_null()) {
                        return Err(ConfigError::Invalid(
                            "BlankWhenIdleProcessList entry is not an object".into(),
                        ));
                    }
                }

                if let Some(timeout) = node.get("PowerOnTimeOut").and_then(cpp_int) {
                    config.power_on_timeout = timeout;
                }
                config.power_on_timeout = config.power_on_timeout.clamp(5, 100);
                if let Some(mute) = node.get("MuteSpeakers").and_then(Value::as_bool) {
                    config.mute_speakers = mute;
                }

                // Devices: every key before "LGTV Companion". Keys are sorted (serde_json
                // and nlohmann both keep objects in a sorted map), so keys that sort
                // after "LGTV Companion" are never read.
                for (key, value) in root {
                    if key == PREFS_NODE {
                        break;
                    }
                    config.devices.push(parse_device(key, value, version)?);
                }
            }
        }
        config.raw = raw;
        Ok(config)
    }

    /// The devices a command applies to: all devices when `selectors` is empty,
    /// otherwise those whose ID or name equals a selector (ASCII case-insensitive).
    /// Disabled devices are included, as in the C++ CLI.
    ///
    /// Port of: LGTV Companion Console/Console.cpp ProcessEvent() (device matching)
    pub fn select_devices(&self, selectors: &[String]) -> Vec<&Device> {
        if selectors.is_empty() {
            return self.devices.iter().collect();
        }
        let selectors: Vec<String> = selectors.iter().map(|s| s.to_ascii_lowercase()).collect();
        self.devices
            .iter()
            .filter(|device| {
                let id = device.id.to_ascii_lowercase();
                let name = device.name.to_ascii_lowercase();
                selectors.iter().any(|s| *s == id || *s == name)
            })
            .collect()
    }
}

/// The `"LGTV Companion"` object, mirroring where nlohmann's `operator[]` would throw:
/// a non-object root, or a non-object (non-null) settings node.
/// Store a new pairing key for `device_id` in the configuration file: the file is read
/// again, only `SessionKey` of that device changes, and everything else (unknown
/// fields included) is written back.
///
/// Port of: LGTV Companion Service/web_os_client.cpp setSessionKey()
// PORT-NOTE: if the file can't be read, C++ still writes its empty document, i.e.
// the text `null`, over the configuration. Here nothing is written and an error is
// returned instead. C++ serialises a mutex around this; not needed in the CLI
// (pairing runs one device at a time).
pub fn save_session_key(path: &Path, device_id: &str, key: &str) -> std::io::Result<()> {
    let bytes = std::fs::read(path)?;
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    let mut document: Value = serde_json::from_slice(bytes).map_err(std::io::Error::other)?;
    let device = document
        .as_object_mut()
        .ok_or_else(|| std::io::Error::other("configuration is not a JSON object"))?
        .entry(device_id)
        .or_insert_with(|| Value::Object(Map::new()));
    let device = device
        .as_object_mut()
        .ok_or_else(|| std::io::Error::other(format!("{device_id} is not a JSON object")))?;
    device.insert("SessionKey".to_string(), Value::String(key.to_string()));
    std::fs::write(path, to_cpp_file_text(&document))
}

/// Append to `device_id`'s `MAC` list every MAC in `macs` (WinUI format) that it
/// doesn't have yet, comparing in WinUI format. The file is read again and only that
/// list changes; nothing is written if no MAC is missing. Returns the MACs added.
/// New in the Rust port (`-pair`, plan.md decision 2026-12-11).
pub fn add_macs(path: &Path, device_id: &str, macs: &[String]) -> std::io::Result<Vec<String>> {
    use crate::setup::normalize_mac;
    let bytes = std::fs::read(path)?;
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    let mut document: Value = serde_json::from_slice(bytes).map_err(std::io::Error::other)?;
    let device = document
        .get_mut(device_id)
        .and_then(Value::as_object_mut)
        .ok_or_else(|| std::io::Error::other(format!("{device_id} is not a JSON object")))?;
    let list = device
        .entry("MAC")
        .or_insert_with(|| Value::Array(Vec::new()));
    if list.is_null() {
        *list = Value::Array(Vec::new());
    }
    let list = list
        .as_array_mut()
        .ok_or_else(|| std::io::Error::other(format!("MAC of {device_id} is not a list")))?;
    let known: Vec<String> = list
        .iter()
        .filter_map(Value::as_str)
        .filter_map(normalize_mac)
        .collect();
    let mut added = Vec::new();
    for mac in macs {
        if !known.contains(mac) && !added.contains(mac) {
            added.push(mac.clone());
        }
    }
    if added.is_empty() {
        return Ok(added);
    }
    list.extend(added.iter().cloned().map(Value::String));
    std::fs::write(path, to_cpp_file_text(&document))?;
    Ok(added)
}

/// Format a JSON document like nlohmann `o << std::setw(4) << json << std::endl`:
/// 4-space indent, keys sorted, a final newline. On Windows the C++ `std::ofstream`
/// (text mode) writes CRLF line endings, so this does too.
pub fn to_cpp_file_text(document: &Value) -> String {
    let mut bytes = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"    ");
    let mut serializer = serde_json::Serializer::with_formatter(&mut bytes, formatter);
    // Serialising a `Value` into memory can't fail.
    serde::Serialize::serialize(document, &mut serializer).expect("serialise JSON");
    let mut text = String::from_utf8(bytes).expect("serde_json writes UTF-8");
    text.push('\n');
    if cfg!(windows) {
        text = text.replace('\n', "\r\n");
    }
    text
}

fn prefs_node(raw: &Value) -> Result<Option<&Map<String, Value>>, ConfigError> {
    match raw {
        Value::Null => Ok(None),
        Value::Object(root) => match root.get(PREFS_NODE) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Object(node)) => Ok(Some(node)),
            Some(_) => Err(ConfigError::Invalid(format!(
                "\"{PREFS_NODE}\" is not an object"
            ))),
        },
        _ => Err(ConfigError::Invalid("the file is not a JSON object".into())),
    }
}

/// nlohmann's `is_number()` + `get<int>()`: any JSON number, converted to i32.
pub(crate) fn cpp_int(value: &Value) -> Option<i32> {
    // PORT-NOTE: C++ static_casts; out-of-range doubles are undefined behaviour there.
    // `as` wraps 64-bit integers like a C++ cast and saturates doubles.
    if let Some(i) = value.as_i64() {
        Some(i as i32)
    } else if let Some(u) = value.as_u64() {
        Some(u as i32)
    } else {
        value.as_f64().map(|f| f as i32)
    }
}

/// The elements nlohmann's `items()` visits: object values, array elements, nothing
/// for null, and the value itself for a primitive (so `"MAC": "aa:bb:…"` works).
fn cpp_items(value: Option<&Value>) -> Vec<&Value> {
    match value {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Object(map)) => map.values().collect(),
        Some(Value::Array(list)) => list.iter().collect(),
        Some(other) => vec![other],
    }
}

/// `items()` + `get<std::string>()` on each element; C++ throws on a non-string.
fn string_items(value: Option<&Value>, what: &str) -> Result<Vec<String>, ConfigError> {
    cpp_items(value)
        .into_iter()
        .map(|item| {
            item.as_str()
                .map(str::to_string)
                .ok_or_else(|| ConfigError::Invalid(format!("{what} contains a non-string")))
        })
        .collect()
}

// Port of: Common/preferences.cpp Preferences::Preferences() (device loop)
fn parse_device(key: &str, value: &Value, version: i32) -> Result<Device, ConfigError> {
    let empty = Map::new();
    let fields = match value {
        // nlohmann turns a null into an empty object on operator[]: a default device
        Value::Null => &empty,
        Value::Object(map) => map,
        _ => {
            return Err(ConfigError::Invalid(format!(
                "device \"{key}\" is not an object"
            )));
        }
    };
    let string = |name: &str| fields.get(name).and_then(Value::as_str).map(str::to_string);
    let boolean = |name: &str| fields.get(name).and_then(Value::as_bool);
    let int = |name: &str| fields.get(name).and_then(cpp_int);

    let mut device = Device {
        id: key.to_string(),
        ..Device::default()
    };

    if version >= 3 {
        let wol = int("WOL").unwrap_or(WakeMethod::Auto.config_value());
        device.wake_method = WakeMethod::from_config_value(wol);
    } else {
        device.wake_method = WakeMethod::Auto;
    }
    if let Some(subnet) = string("Subnet") {
        device.subnet = subnet;
    }
    if let Some(name) = string("Name") {
        device.name = name;
    }
    if device.name.starts_with(NAME_PREFIX) && device.name.len() > 18 {
        device.name.drain(..NAME_PREFIX.len());
    }
    if let Some(ip) = string("IP") {
        device.ip = ip;
    }
    if let Some(key) = string("UniqueDeviceKey") {
        device.unique_device_key = key;
    }
    if let Some(check) = boolean("HDMIinputcontrol") {
        device.check_hdmi_input_when_power_off = check;
    }
    if let Some(check) = boolean("CheckHdmiInputWhenPoweringOff") {
        device.check_hdmi_input_when_power_off = check;
    }
    if let Some(enabled) = boolean("Enabled") {
        device.enabled = enabled;
    }
    if let Some(session_key) = string("SessionKey") {
        device.session_key = session_key;
    }
    if let Some(set) = boolean("SetHDMIInputOnResume") {
        device.set_hdmi_input_on_power_on = set;
    }
    if let Some(set) = boolean("SetHdmiInput") {
        device.set_hdmi_input_on_power_on = set;
    }
    if let Some(delay) = int("SetHdmiInputDelay") {
        device.set_hdmi_input_on_power_on_delay = delay;
    }
    device.set_hdmi_input_on_power_on_delay = device.set_hdmi_input_on_power_on_delay.clamp(0, 30);
    if let Some(ssl) = boolean("NewSockConnect") {
        device.ssl = ssl;
    }
    if let Some(level) = int("PersistentConnectionLevel") {
        device.persistent_connection_level = level;
    }
    if let Some(luid) = fields.get("NicLuid").and_then(Value::as_u64) {
        device.network_interface_luid = luid;
    }
    if let Some(input) = int("SourceHdmiInput") {
        device.source_hdmi_input = input;
    } else if let (true, Some(input)) = (
        device.set_hdmi_input_on_power_on,
        int("SetHDMIInputOnResumeToNumber"),
    ) {
        device.source_hdmi_input = input;
    } else if let (true, Some(input)) = (
        device.check_hdmi_input_when_power_off,
        int("OnlyTurnOffIfCurrentHDMIInputNumberIs"),
    ) {
        device.source_hdmi_input = input;
    }
    device.source_hdmi_input = device.source_hdmi_input.clamp(1, 4);
    device.mac_addresses = string_items(fields.get("MAC"), "MAC")?;
    Ok(device)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(json: &str) -> Result<Config, ConfigError> {
        Config::from_bytes(json.as_bytes())
    }

    const TWO_DEVICES: &str = r#"{
        "Device1": {
            "Name": "[LG] webOS TV OLED42C2", "IP": "192.168.1.10",
            "MAC": ["a8:23:fe:01:02:03"], "SessionKey": "abc", "WOL": 2,
            "NewSockConnect": false, "Subnet": "255.255.0.0", "NicLuid": 1234
        },
        "Device2": { "Name": "Bedroom", "IP": "192.168.1.11", "SessionKey": "" },
        "LGTV Companion": { "Version": 3, "PowerOnTimeOut": 2, "MuteSpeakers": true }
    }"#;

    #[test]
    fn loads_devices_and_globals() {
        let config = load(TWO_DEVICES).unwrap();
        assert_eq!(config.version_loaded, 3);
        assert_eq!(config.power_on_timeout, 5); // clamped up from 2
        assert!(config.mute_speakers);
        assert_eq!(config.devices.len(), 2);

        let d1 = &config.devices[0];
        assert_eq!(d1.id, "Device1");
        assert_eq!(d1.name, "OLED42C2"); // prefix stripped
        assert_eq!(d1.ip, "192.168.1.10");
        assert_eq!(d1.mac_addresses, ["a8:23:fe:01:02:03"]);
        assert_eq!(d1.session_key, "abc");
        assert_eq!(d1.wake_method, WakeMethod::Ip);
        assert!(!d1.ssl);
        assert_eq!(d1.subnet, "255.255.0.0");
        assert_eq!(d1.network_interface_luid, 1234);

        let d2 = &config.devices[1];
        assert_eq!(d2.wake_method, WakeMethod::Auto);
        assert!(d2.ssl);
        assert!(d2.enabled);
        assert_eq!(d2.subnet, DEFAULT_SUBNET);
        assert!(d2.mac_addresses.is_empty());
    }

    #[test]
    fn device_order_is_alphabetical_like_cpp() {
        let mut json = String::from("{");
        for i in 1..=11 {
            json.push_str(&format!("\"Device{i}\": {{\"Name\": \"TV{i}\"}},"));
        }
        json.push_str("\"LGTV Companion\": {\"Version\": 3}}");
        let config = load(&json).unwrap();
        let ids: Vec<&str> = config.devices.iter().map(|d| d.id.as_str()).collect();
        assert_eq!(&ids[..4], ["Device1", "Device10", "Device11", "Device2"]);
        assert_eq!(ids.len(), 11);
    }

    #[test]
    fn keys_after_prefs_node_are_not_devices() {
        let config =
            load(r#"{"Device1": {}, "LGTV Companion": {"Version": 3}, "device9": {}}"#).unwrap();
        assert_eq!(config.devices.len(), 1);
    }

    #[test]
    fn no_version_means_no_devices() {
        let config = load(r#"{"Device1": {"Name": "x"}, "LGTV Companion": {}}"#).unwrap();
        assert!(config.devices.is_empty());
        assert_eq!(config.power_on_timeout, DEFAULT_POWER_ON_TIMEOUT);
    }

    #[test]
    fn version_2_forces_auto_wol() {
        let config = load(r#"{"Device1": {"WOL": 1}, "LGTV Companion": {"Version": 2}}"#).unwrap();
        assert_eq!(config.devices[0].wake_method, WakeMethod::Auto);
    }

    #[test]
    fn clamps_and_legacy_hdmi_keys() {
        let config = load(
            r#"{
            "Device1": {"WOL": 9, "SetHDMIInputOnResume": true, "SetHDMIInputOnResumeToNumber": 3,
                        "SetHdmiInputDelay": 99},
            "Device2": {"WOL": -1, "HDMIinputcontrol": true, "OnlyTurnOffIfCurrentHDMIInputNumberIs": 7},
            "Device3": {"SourceHdmiInput": 2, "SetHdmiInput": true, "SetHDMIInputOnResumeToNumber": 4},
            "LGTV Companion": {"Version": 3, "PowerOnTimeOut": 500}
        }"#,
        )
        .unwrap();
        assert_eq!(config.power_on_timeout, 100);
        let [d1, d2, d3] = &config.devices[..] else {
            panic!("expected three devices")
        };
        assert_eq!(d1.wake_method, WakeMethod::Auto);
        assert_eq!(d1.source_hdmi_input, 3);
        assert_eq!(d1.set_hdmi_input_on_power_on_delay, 30);
        assert_eq!(d2.wake_method, WakeMethod::NetworkBroadcast);
        assert!(d2.check_hdmi_input_when_power_off);
        assert_eq!(d2.source_hdmi_input, 4);
        assert_eq!(d3.source_hdmi_input, 2);
    }

    #[test]
    fn short_prefixed_name_is_kept() {
        let config =
            load(r#"{"Device1": {"Name": "[LG] webOS TV A"}, "LGTV Companion": {"Version": 3}}"#)
                .unwrap();
        assert_eq!(config.devices[0].name, "[LG] webOS TV A");
    }

    #[test]
    fn mac_as_single_string_and_null_device() {
        let config = load(
            r#"{"Device1": {"MAC": "a8:23:fe:01:02:03"}, "Device2": null,
                "LGTV Companion": {"Version": 3}}"#,
        )
        .unwrap();
        assert_eq!(config.devices[0].mac_addresses, ["a8:23:fe:01:02:03"]);
        assert_eq!(
            config.devices[1],
            Device {
                id: "Device2".into(),
                ..Device::default()
            }
        );
    }

    #[test]
    fn errors_where_cpp_throws() {
        assert!(matches!(load("{not json"), Err(ConfigError::Parse(_))));
        assert!(matches!(load(""), Err(ConfigError::Parse(_))));
        assert!(matches!(load("[1, 2]"), Err(ConfigError::Invalid(_))));
        assert!(matches!(
            load(r#"{"LGTV Companion": 5}"#),
            Err(ConfigError::Invalid(_))
        ));
        let bad_device = r#"{"Device1": 5, "LGTV Companion": {"Version": 3}}"#;
        assert!(matches!(load(bad_device), Err(ConfigError::Invalid(_))));
        let bad_mac = r#"{"Device1": {"MAC": [1]}, "LGTV Companion": {"Version": 3}}"#;
        assert!(matches!(load(bad_mac), Err(ConfigError::Invalid(_))));
        let bad_list = r#"{"LGTV Companion": {"Version": 3, "IdleWhiteList": {"a": 1}}}"#;
        assert!(matches!(load(bad_list), Err(ConfigError::Invalid(_))));
        let bad_proc = r#"{"LGTV Companion": {"Version": 3, "BlankWhenIdleProcessList": ["x"]}}"#;
        assert!(matches!(load(bad_proc), Err(ConfigError::Invalid(_))));
        // ...but not without a Version (C++ never reads those keys then)
        assert!(load(r#"{"Device1": 5, "LGTV Companion": {}}"#).is_ok());
    }

    #[test]
    fn null_file_and_bom() {
        assert!(load("null").unwrap().devices.is_empty());
        let mut bytes = b"\xEF\xBB\xBF".to_vec();
        bytes.extend_from_slice(TWO_DEVICES.as_bytes());
        assert_eq!(Config::from_bytes(&bytes).unwrap().devices.len(), 2);
    }

    #[test]
    fn missing_file_is_empty_config() {
        let config = Config::load(Path::new("this/file/does/not/exist.json")).unwrap();
        assert!(config.devices.is_empty());
    }

    #[test]
    fn select_devices_by_id_or_name() {
        let config = load(TWO_DEVICES).unwrap();
        let ids = |sel: &[&str]| -> Vec<String> {
            let sel: Vec<String> = sel.iter().map(|s| s.to_string()).collect();
            config
                .select_devices(&sel)
                .iter()
                .map(|d| d.id.clone())
                .collect()
        };
        assert_eq!(ids(&[]), ["Device1", "Device2"]);
        assert_eq!(ids(&["device2"]), ["Device2"]);
        assert_eq!(ids(&["oled42c2"]), ["Device1"]);
        assert_eq!(ids(&["BEDROOM", "Device1"]), ["Device1", "Device2"]);
        assert!(ids(&["nope"]).is_empty());
    }

    #[test]
    fn cpp_file_text_layout() {
        let document: Value = serde_json::from_str(
            r#"{"Device1": {"MAC": ["aa"], "IP": "1.2.3.4", "Empty": [], "Obj": {}},
                "LGTV Companion": {"Version": 3}}"#,
        )
        .unwrap();
        let expected = "{\n    \"Device1\": {\n        \"Empty\": [],\n        \"IP\": \"1.2.3.4\",\n        \"MAC\": [\n            \"aa\"\n        ],\n        \"Obj\": {}\n    },\n    \"LGTV Companion\": {\n        \"Version\": 3\n    }\n}\n";
        let expected = if cfg!(windows) {
            expected.replace('\n', "\r\n")
        } else {
            expected.to_string()
        };
        assert_eq!(to_cpp_file_text(&document), expected);
    }

    #[test]
    fn save_session_key_amends_only_the_key() {
        let dir = std::env::temp_dir().join(format!("lgtvc-cfg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(
            &path,
            r#"{"Device1": {"SessionKey": "old", "Unknown": [1, 2]},
                "Device2": {"SessionKey": "keep"},
                "LGTV Companion": {"Version": 3, "Future": true}}"#,
        )
        .unwrap();
        save_session_key(&path, "Device1", "new").unwrap();
        let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(
            written,
            serde_json::json!({
                "Device1": {"SessionKey": "new", "Unknown": [1, 2]},
                "Device2": {"SessionKey": "keep"},
                "LGTV Companion": {"Version": 3, "Future": true}
            })
        );
        // a missing file is an error, and nothing is created
        let missing = dir.join("missing.json");
        assert!(save_session_key(&missing, "Device1", "x").is_err());
        assert!(!missing.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn add_macs_appends_only_missing_ones() {
        let dir = std::env::temp_dir().join(format!("lgtvc-macs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(
            &path,
            r#"{"Device1": {"MAC": ["a8-23-fe-01-02-03"], "Name": "TV"},
                "Device2": {"Name": "no MAC list"},
                "LGTV Companion": {"Version": 3}}"#,
        )
        .unwrap();
        let wired = "A8:23:FE:01:02:03".to_string();
        let wifi = "A8:23:FE:01:02:04".to_string();
        let macs = [wired.clone(), wifi.clone()];

        assert_eq!(
            add_macs(&path, "Device1", &macs).unwrap(),
            std::slice::from_ref(&wifi)
        );
        let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        // The existing entry keeps its own spelling
        assert_eq!(
            written["Device1"],
            serde_json::json!({"MAC": ["a8-23-fe-01-02-03", wifi], "Name": "TV"})
        );

        // Nothing missing: nothing written
        let before = std::fs::read(&path).unwrap();
        assert!(add_macs(&path, "Device1", &macs).unwrap().is_empty());
        assert_eq!(std::fs::read(&path).unwrap(), before);

        // A device without a MAC list gets one
        assert_eq!(add_macs(&path, "Device2", &macs).unwrap(), macs);
        let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(written["Device2"]["MAC"], serde_json::json!(macs));

        assert!(add_macs(&path, "Device9", &macs).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// serde_json must keep object keys sorted (like nlohmann's std::map). If a
    /// dependency ever enables serde_json's `preserve_order` feature, this fails.
    #[test]
    fn serde_json_objects_are_sorted() {
        let value: Value = serde_json::from_str(r#"{"b": 1, "a": 2, "B": 3}"#).unwrap();
        assert_eq!(value.to_string(), r#"{"B":3,"a":2,"b":1}"#);
    }
}
