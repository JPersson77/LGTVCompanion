//! Adding devices to the configuration file (`-add_device`; later `-setup`).
//!
//! New in the Rust port (approved addition, plan.md). The device fields and defaults
//! come from the C++ writer (`Common/preferences.cpp` `writeToDisk()`, `device.h`), the
//! input rules from the WinUI app (`LGTV Companion UI WinUI/Helpers.cpp`), and the
//! subnet rule from `Common/tools.cpp` `getSubnetMask()`. Decisions: plan.md, "M4".

use crate::config::{Config, DEFAULT_SUBNET, PREFS_NODE, to_cpp_file_text};
use crate::discovery::{self, SCAN_ONE_TIME};
use crate::power::{CONNECT_TIMEOUT, PORT, PORT_SSL};
use crate::tls;
use serde_json::{Map, Value, json};
use std::fmt;
use std::io;
use std::net::Ipv4Addr;
use std::path::Path;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::time::timeout;

/// `Version` written into a new configuration: without it C++ ignores all devices.
const CONFIG_VERSION: i64 = 3;
/// `WOL_TYPE_AUTO` (device.h default).
const WOL_AUTO: i64 = 4;
/// Characters the WinUI app ignores inside a MAC address.
const MAC_SEPARATORS: [char; 7] = [':', '-', ' ', ',', ';', '.', '\t'];

/// An IPv4 address as the WinUI app accepts it: dotted decimal, not 0.0.0.0.
///
/// Port of: LGTV Companion UI WinUI/Helpers.cpp IsValidIp()
pub fn parse_ip(text: &str) -> Option<Ipv4Addr> {
    let ip: Ipv4Addr = text.parse().ok()?;
    (!ip.is_unspecified()).then_some(ip)
}

/// One MAC address in the form the WinUI app stores: separators removed, 12 hex
/// digits, uppercase, colon-separated ("A8:23:FE:01:02:03"). `None` if it isn't one.
///
/// Port of: LGTV Companion UI WinUI/Helpers.cpp ParseMacAddresses() (one line)
pub fn normalize_mac(text: &str) -> Option<String> {
    let digits: String = text
        .chars()
        .filter(|c| !MAC_SEPARATORS.contains(c))
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if digits.len() != 12 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let pairs: Vec<&str> = (0..12).step_by(2).map(|i| &digits[i..i + 2]).collect();
    Some(pairs.join(":"))
}

/// True for a word that is meant as a MAC address even if it isn't a valid one: only
/// hex digits and separators, with at least one ':' or '-' (plan.md decision
/// 2026-12-11: catches typos instead of taking them as the device name).
pub fn looks_like_mac(word: &str) -> bool {
    word.contains([':', '-'])
        && word
            .chars()
            .all(|c| c.is_ascii_hexdigit() || MAC_SEPARATORS.contains(&c))
}

/// The netmask of this PC's adapter that is on the same subnet as `ip`, if any.
///
/// Port of: Common/tools.cpp getSubnetMask() (without the fallback) and isSameSubnet()
pub fn local_subnet_mask(ip: Ipv4Addr) -> Option<Ipv4Addr> {
    let adapters: Vec<(Ipv4Addr, Ipv4Addr)> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|interface| match interface.addr {
            if_addrs::IfAddr::V4(v4) => Some((v4.ip, v4.netmask)),
            _ => None,
        })
        .collect();
    subnet_mask_among(ip, &adapters)
}

/// The first adapter (address, netmask) whose subnet contains `ip`: its netmask.
fn subnet_mask_among(ip: Ipv4Addr, adapters: &[(Ipv4Addr, Ipv4Addr)]) -> Option<Ipv4Addr> {
    let same_subnet = |a: Ipv4Addr, b: Ipv4Addr, mask: Ipv4Addr| {
        u32::from(a) & u32::from(mask) == u32::from(b) & u32::from(mask)
    };
    adapters
        .iter()
        .find(|(address, mask)| same_subnet(ip, *address, *mask))
        .map(|(_, mask)| *mask)
}

/// The `Subnet` to store for a device at `ip`: the matching adapter's netmask, else
/// 255.255.255.0.
///
/// Port of: Common/tools.cpp getSubnetMask()
pub fn subnet_for(ip: Ipv4Addr) -> String {
    local_subnet_mask(ip)
        .map(|mask| mask.to_string())
        .unwrap_or_else(|| DEFAULT_SUBNET.to_string())
}

/// `NewSockConnect` for a TV: true if it completes a TLS handshake on port 3001,
/// false if only port 3000 answers, true (device.h default) if neither answers.
pub async fn detect_ssl(ip: Ipv4Addr) -> bool {
    detect_ssl_on(&ip.to_string(), PORT_SSL, PORT, CONNECT_TIMEOUT).await
}

async fn detect_ssl_on(host: &str, tls_port: u16, plain_port: u16, limit: Duration) -> bool {
    if let Ok(Ok(tcp)) = timeout(limit, TcpStream::connect((host, tls_port))).await
        && let Ok(Ok(_)) = timeout(limit, tls::handshake(tcp, host)).await
    {
        return true;
    }
    if let Ok(Ok(_)) = timeout(limit, TcpStream::connect((host, plain_port))).await {
        return false;
    }
    true
}

/// What `-add_device` asks for. `mac` is already normalised; `None` fields are looked up.
#[derive(Debug, Clone, PartialEq)]
pub struct AddRequest {
    pub ip: Ipv4Addr,
    pub mac: Option<String>,
    pub name: Option<String>,
}

/// What `-add_device` did. Each carries the device's ID (after renumbering, if the
/// file was written).
#[derive(Debug, Clone, PartialEq)]
pub enum AddOutcome {
    /// A new device was added.
    Added(String),
    /// A device with this MAC existed; its IP (and subnet) were changed.
    IpUpdated(String),
    /// A device with this MAC and IP exists; nothing was written.
    AlreadyConfigured(String),
    /// Another device (different MAC) has this IP; nothing was written.
    IpInUse(String),
}

#[derive(Debug)]
pub enum AddError {
    /// The configuration file exists but can't be read or isn't valid.
    LoadConfig,
    /// No MAC given and none found in the neighbour table.
    MacNotFound(Ipv4Addr),
    /// Writing the configuration file failed.
    WriteConfig(io::Error),
}

impl fmt::Display for AddError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AddError::LoadConfig => write!(f, "Could not load the configuration file."),
            AddError::MacNotFound(ip) => write!(
                f,
                "Could not find the MAC address of {ip}. Turn the TV on, or give the MAC: \
                 -add_device <ip> <mac> [name]"
            ),
            AddError::WriteConfig(e) => write!(f, "Could not write the configuration file: {e}"),
        }
    }
}

impl std::error::Error for AddError {}

/// Add a device to the configuration file at `path` (created if missing).
///
/// Steps: with a MAC given, a device already configured is settled without talking
/// to the TV. Otherwise the TV is asked for its name (if none given) and probed for
/// `NewSockConnect`, both at once; then a missing MAC is looked up with `lookup_mac`
/// (the OS neighbour table, which lives in the CLI because it is OS-specific; only
/// called for IPs on one of this PC's subnets, and after the probes, which make the
/// OS learn the TV's MAC). Finally the file is read again and written with all
/// devices renumbered.
///
/// `lookup_mac` is a plain function (like a C++ function pointer) that may block;
/// it runs on tokio's thread pool for blocking work.
pub async fn add_device(
    path: &Path,
    request: AddRequest,
    lookup_mac: fn(Ipv4Addr) -> Option<String>,
) -> Result<AddOutcome, AddError> {
    let ip = request.ip.to_string();
    if let Some(mac) = &request.mac {
        let mut document = read_document(path)?;
        if let Some(existing) = find_existing(&document, &ip, mac) {
            return settle_existing(path, &mut document, existing, request.ip);
        }
    }

    // Name and NewSockConnect at the same time (`join!` awaits both, like starting two
    // std::async tasks and getting both futures).
    let name_lookup = async {
        match &request.name {
            Some(name) => name.clone(),
            None => discovery::scan_one(request.ip, SCAN_ONE_TIME)
                .await
                .map(|tv| tv.name)
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| format!("LG TV {ip}")),
        }
    };
    let (name, ssl) = tokio::join!(name_lookup, detect_ssl(request.ip));

    let mac = match request.mac {
        Some(mac) => mac,
        None => {
            let on_local_subnet = local_subnet_mask(request.ip).is_some();
            let target = request.ip;
            let found = if on_local_subnet {
                tokio::task::spawn_blocking(move || lookup_mac(target))
                    .await
                    .unwrap_or(None)
            } else {
                None
            };
            found
                .and_then(|mac| normalize_mac(&mac))
                .ok_or(AddError::MacNotFound(request.ip))?
        }
    };

    // Read again: the probes took a moment, and the file may have changed meanwhile.
    let mut document = read_document(path)?;
    if let Some(existing) = find_existing(&document, &ip, &mac) {
        return settle_existing(path, &mut document, existing, request.ip);
    }
    let subnet = subnet_for(request.ip);
    let id = insert_device(&mut document, new_device(&name, &ip, &mac, &subnet, ssl));
    write_document(path, &document).map_err(AddError::WriteConfig)?;
    Ok(AddOutcome::Added(id))
}

/// A TV that `-setup` has paired with, ready to be saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairedDevice {
    pub ip: Ipv4Addr,
    /// Normalised (WinUI format); at least one.
    pub macs: Vec<String>,
    pub name: String,
    pub key: String,
    /// `NewSockConnect` for a new device (an existing device keeps its own).
    pub ssl: bool,
}

/// What [`save_paired_device`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveOutcome {
    /// Saved as a new device with this ID.
    Added(String),
    /// An existing device (same MAC, or same IP and a shared MAC) got the new key,
    /// name, missing MACs and, if it changed, the IP and subnet. Its ID after
    /// renumbering.
    Updated(String),
    /// Another device (no shared MAC) uses this IP; nothing written.
    IpInUse(String),
}

/// Save a TV that `-setup` paired with (plan.md decisions 2026-12-11): a device with
/// one of its MACs is updated (key, name, missing MACs, IP and subnet), so is a
/// device with the same IP that shares a MAC; a device with the same IP and other
/// MACs is left alone ([`SaveOutcome::IpInUse`]). Otherwise a new device is added.
/// Every write renumbers the devices, like [`add_device`].
pub fn save_paired_device(path: &Path, tv: &PairedDevice) -> Result<SaveOutcome, AddError> {
    let ip = tv.ip.to_string();
    let mut document = read_document(path)?;
    match find_existing_any(&document, &ip, &tv.macs) {
        Some(Existing::SameIp { id }) => Ok(SaveOutcome::IpInUse(id)),
        Some(Existing::SameMac { id, same_ip }) => {
            if let Some(device) = document.get_mut(&id).and_then(Value::as_object_mut) {
                if !same_ip {
                    device.insert("IP".into(), Value::String(ip));
                    device.insert("Subnet".into(), Value::String(subnet_for(tv.ip)));
                }
                device.insert("SessionKey".into(), Value::String(tv.key.clone()));
                if !tv.name.is_empty() {
                    device.insert("Name".into(), Value::String(tv.name.clone()));
                }
                append_missing_macs(device, &tv.macs);
            }
            let renamed = renumber_devices(&mut document);
            write_document(path, &document).map_err(AddError::WriteConfig)?;
            let new_id = renamed
                .into_iter()
                .find(|(old, _)| *old == id)
                .map(|(_, new)| new)
                .unwrap_or(id);
            Ok(SaveOutcome::Updated(new_id))
        }
        None => {
            let subnet = subnet_for(tv.ip);
            let first = tv.macs.first().map(String::as_str).unwrap_or("");
            let mut device = new_device(&tv.name, &ip, first, &subnet, tv.ssl);
            device["SessionKey"] = Value::String(tv.key.clone());
            device["MAC"] = json!(tv.macs);
            let id = insert_device(&mut document, device);
            write_document(path, &document).map_err(AddError::WriteConfig)?;
            Ok(SaveOutcome::Added(id))
        }
    }
}

/// Append the MACs a device's `MAC` list doesn't have yet (compared normalised);
/// existing entries keep their spelling. A missing or broken list is replaced.
fn append_missing_macs(device: &mut Map<String, Value>, macs: &[String]) {
    let list = device
        .entry("MAC")
        .or_insert_with(|| Value::Array(Vec::new()));
    if !list.is_array() {
        *list = Value::Array(Vec::new());
    }
    let Some(list) = list.as_array_mut() else {
        return;
    };
    let known: Vec<String> = list
        .iter()
        .filter_map(Value::as_str)
        .filter_map(normalize_mac)
        .collect();
    for mac in macs {
        if !known.contains(mac) {
            list.push(Value::String(mac.clone()));
        }
    }
}

/// A device already in the file that matches the request.
#[derive(Debug, Clone, PartialEq)]
enum Existing {
    /// Same MAC; `same_ip` tells whether its IP is the requested one too.
    SameMac { id: String, same_ip: bool },
    /// Same IP, different MAC.
    SameIp { id: String },
}

/// Devices with the same MAC win over devices with the same IP (like the WinUI
/// scanner, which matches by MAC and then updates the IP).
fn find_existing(document: &Value, ip: &str, mac: &str) -> Option<Existing> {
    find_existing_any(document, ip, std::slice::from_ref(&mac.to_string()))
}

/// [`find_existing`] for several MACs: a device with any of them counts as same MAC.
fn find_existing_any(document: &Value, ip: &str, wanted: &[String]) -> Option<Existing> {
    let devices = device_entries(document);
    for (id, device) in &devices {
        let macs = device.get("MAC").and_then(Value::as_array);
        let has_mac = macs.is_some_and(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .filter_map(normalize_mac)
                .any(|m| wanted.contains(&m))
        });
        if has_mac {
            return Some(Existing::SameMac {
                id: id.clone(),
                same_ip: device_ip(device) == ip,
            });
        }
    }
    devices
        .iter()
        .find(|(_, device)| device_ip(device) == ip)
        .map(|(id, _)| Existing::SameIp { id: id.clone() })
}

fn device_ip(device: &Value) -> &str {
    device
        .get("IP")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
}

/// Finish when the TV is already configured: update the IP (and subnet, as the WinUI
/// device page does when the IP changes) or leave the file alone.
fn settle_existing(
    path: &Path,
    document: &mut Value,
    existing: Existing,
    ip: Ipv4Addr,
) -> Result<AddOutcome, AddError> {
    match existing {
        Existing::SameMac { id, same_ip: true } => Ok(AddOutcome::AlreadyConfigured(id)),
        Existing::SameIp { id } => Ok(AddOutcome::IpInUse(id)),
        Existing::SameMac { id, same_ip: false } => {
            if let Some(device) = document.get_mut(&id).and_then(Value::as_object_mut) {
                device.insert("IP".into(), Value::String(ip.to_string()));
                device.insert("Subnet".into(), Value::String(subnet_for(ip)));
            }
            let renamed = renumber_devices(document);
            write_document(path, document).map_err(AddError::WriteConfig)?;
            let new_id = renamed
                .into_iter()
                .find(|(old, _)| *old == id)
                .map(|(_, new)| new)
                .unwrap_or(id);
            Ok(AddOutcome::IpUpdated(new_id))
        }
    }
}

/// The JSON of a new device: the fields C++ `writeToDisk()` writes for a fresh
/// `Device` (device.h defaults), with the given name, IP, MAC, subnet and
/// `NewSockConnect`. `UniqueDeviceKey` is left out, as C++ does when it's empty.
///
/// Port of: Common/preferences.cpp Preferences::writeToDisk() (one device)
pub fn new_device(name: &str, ip: &str, mac: &str, subnet: &str, ssl: bool) -> Value {
    let mut device = json!({
        "IP": ip,
        "SessionKey": "",
        "CheckHdmiInputWhenPoweringOff": false,
        "SourceHdmiInput": 1,
        "SetHdmiInput": false,
        "SetHdmiInputDelay": 1,
        "NewSockConnect": ssl,
        "Subnet": subnet,
        "WOL": WOL_AUTO,
        "PersistentConnectionLevel": 0,
        "NicLuid": 0,
        "Enabled": true,
        "MAC": [mac],
    });
    // C++ only writes a non-empty name
    if !name.is_empty() {
        device["Name"] = Value::String(name.to_string());
    }
    device
}

/// Read the configuration file as JSON for amending. A missing file gives `Null` (a
/// new file will be created). The document must also pass the normal config reader,
/// so a file the CLI would refuse is never rewritten.
fn read_document(path: &Path) -> Result<Value, AddError> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Value::Null),
        Err(_) => return Err(AddError::LoadConfig),
    };
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    let document: Value = serde_json::from_slice(bytes).map_err(|_| AddError::LoadConfig)?;
    Config::from_value(document.clone()).map_err(|_| AddError::LoadConfig)?;
    Ok(document)
}

/// Write the document like C++ does (4-space indent, sorted keys), creating the
/// folder if needed (C++ `writeToDisk()` calls CreateDirectory first).
fn write_document(path: &Path, document: &Value) -> io::Result<()> {
    if let Some(folder) = path.parent()
        && !folder.as_os_str().is_empty()
    {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(path, to_cpp_file_text(document))
}

/// The device entries: every top-level key before `"LGTV Companion"`, in key order,
/// exactly the ones the C++ reader (and `Config`) treats as devices.
fn device_entries(document: &Value) -> Vec<(String, Value)> {
    let Some(root) = document.as_object() else {
        return Vec::new();
    };
    root.iter()
        .take_while(|(key, _)| key.as_str() != PREFS_NODE)
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// Add `device` and renumber; returns the new device's ID. Makes sure the document
/// is an object with `"LGTV Companion": {"Version": 3}` (C++ ignores devices in a
/// file without `Version`); an existing `Version` is kept.
fn insert_device(document: &mut Value, device: Value) -> String {
    if !document.is_object() {
        *document = Value::Object(Map::new());
    }
    let root = document.as_object_mut().expect("just made an object");
    let prefs = root
        .entry(PREFS_NODE)
        .or_insert_with(|| Value::Object(Map::new()));
    if !prefs.is_object() {
        // Only `null` gets here (the config reader rejects other non-objects).
        *prefs = Value::Object(Map::new());
    }
    let prefs = prefs.as_object_mut().expect("just made an object");
    prefs
        .entry("Version")
        .or_insert_with(|| Value::from(CONFIG_VERSION));

    // A temporary key that sorts after every "DeviceN" but before "LGTV Companion",
    // so the new device is numbered last.
    const NEW_KEY: &str = "Device~new";
    root.insert(NEW_KEY.into(), device);
    let renamed = renumber_devices(document);
    renamed
        .into_iter()
        .find(|(old, _)| old == NEW_KEY)
        .map(|(_, new)| new)
        .expect("the new device is renumbered")
}

/// Rename all devices to Device1..n, so there are never gaps, like C++
/// `writeToDisk()`. Returns (old ID, new ID) for every device.
///
/// Order: `DeviceN` keys by number, then any other device keys in text order.
// PORT-NOTE: C++ numbers devices in its JSON key order, which is text order
// (Device1, Device10, Device2, …), so with 10 or more devices it shuffles them.
// Here `DeviceN` keys keep their numeric order (plan.md decision 2026-12-11).
fn renumber_devices(document: &mut Value) -> Vec<(String, String)> {
    let mut devices = device_entries(document);
    let Some(root) = document.as_object_mut() else {
        return Vec::new();
    };
    // `sort_by_key` with a tuple: compares the first element, then the next, like
    // std::tie(a, b) < std::tie(c, d).
    devices.sort_by_key(|(key, _)| match device_number(key) {
        Some(n) => (0, n, String::new()),
        None => (1, 0, key.clone()),
    });
    for (key, _) in &devices {
        root.remove(key);
    }
    let mut renamed = Vec::new();
    for (index, (old, value)) in devices.into_iter().enumerate() {
        let new = format!("Device{}", index + 1);
        root.insert(new.clone(), value);
        renamed.push((old, new));
    }
    renamed
}

/// N for a key "DeviceN" (N made only of digits).
fn device_number(key: &str) -> Option<u64> {
    let digits = key.strip_prefix("Device")?;
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    const MAC: &str = "A8:23:FE:01:02:03";

    #[test]
    fn ip_rules() {
        assert_eq!(
            parse_ip("192.168.1.56"),
            Some(Ipv4Addr::new(192, 168, 1, 56))
        );
        assert_eq!(parse_ip("0.0.0.0"), None);
        assert_eq!(parse_ip("192.168.1"), None);
        assert_eq!(parse_ip("192.168.1.256"), None);
        assert_eq!(parse_ip("tv.local"), None);
        assert_eq!(parse_ip(""), None);
    }

    #[test]
    fn mac_rules_like_winui() {
        for text in [
            "a8:23:fe:01:02:03",
            "A8-23-FE-01-02-03",
            "a823.fe01.0203",
            "a823fe010203",
            "A8 23 FE 01 02 03",
            "a8,23;fe\t01:02:03",
        ] {
            assert_eq!(normalize_mac(text).as_deref(), Some(MAC), "{text}");
        }
        assert_eq!(normalize_mac("A8:23:FE:01:02"), None);
        assert_eq!(normalize_mac("A8:23:FE:01:02:0G"), None);
        assert_eq!(normalize_mac("A8:23:FE:01:02:03:04"), None);
        assert_eq!(normalize_mac(""), None);
    }

    #[test]
    fn mac_attempts() {
        assert!(looks_like_mac("AA:BB:CC:DD:EE:F"));
        assert!(looks_like_mac("a8-23-fe"));
        assert!(!looks_like_mac("a823fe01020"));
        assert!(!looks_like_mac("Living"));
        assert!(!looks_like_mac("OLED65"));
        assert!(!looks_like_mac("Bed-room"));
    }

    #[test]
    fn subnet_from_matching_adapter() {
        let adapters = [
            (
                Ipv4Addr::new(192, 168, 56, 1),
                Ipv4Addr::new(255, 255, 255, 0),
            ),
            (Ipv4Addr::new(10, 1, 2, 3), Ipv4Addr::new(255, 255, 0, 0)),
        ];
        assert_eq!(
            subnet_mask_among(Ipv4Addr::new(10, 1, 200, 7), &adapters),
            Some(Ipv4Addr::new(255, 255, 0, 0))
        );
        assert_eq!(
            subnet_mask_among(Ipv4Addr::new(192, 168, 56, 20), &adapters),
            Some(Ipv4Addr::new(255, 255, 255, 0))
        );
        assert_eq!(
            subnet_mask_among(Ipv4Addr::new(172, 16, 0, 1), &adapters),
            None
        );
    }

    #[test]
    fn new_device_has_cpp_fields() {
        let device = new_device("OLED65CX6LA", "192.168.1.56", MAC, "255.255.255.0", true);
        assert_eq!(
            device,
            json!({
                "Name": "OLED65CX6LA",
                "IP": "192.168.1.56",
                "SessionKey": "",
                "CheckHdmiInputWhenPoweringOff": false,
                "SourceHdmiInput": 1,
                "SetHdmiInput": false,
                "SetHdmiInputDelay": 1,
                "NewSockConnect": true,
                "Subnet": "255.255.255.0",
                "WOL": 4,
                "PersistentConnectionLevel": 0,
                "NicLuid": 0,
                "Enabled": true,
                "MAC": [MAC],
            })
        );
        assert!(
            new_device("", "1.2.3.4", MAC, "255.255.255.0", false)
                .get("Name")
                .is_none()
        );
    }

    fn device(ip: &str, mac: &str) -> Value {
        new_device("TV", ip, mac, "255.255.255.0", true)
    }

    #[test]
    fn insert_into_empty_document() {
        let mut document = Value::Null;
        let id = insert_device(&mut document, device("10.0.0.2", MAC));
        assert_eq!(id, "Device1");
        assert_eq!(document["LGTV Companion"], json!({"Version": 3}));
        assert_eq!(document["Device1"]["IP"], "10.0.0.2");
    }

    #[test]
    fn insert_keeps_settings_and_version() {
        let mut document = json!({
            "Device1": device("10.0.0.2", "00:00:00:00:00:01"),
            "LGTV Companion": {"Version": 2, "PowerOnTimeOut": 60, "Unknown": "kept"}
        });
        let id = insert_device(&mut document, device("10.0.0.3", MAC));
        assert_eq!(id, "Device2");
        assert_eq!(
            document["LGTV Companion"],
            json!({"Version": 2, "PowerOnTimeOut": 60, "Unknown": "kept"})
        );
    }

    #[test]
    fn renumbering_closes_gaps_in_numeric_order() {
        let mut document = json!({
            "Device1": device("10.0.0.1", "00:00:00:00:00:01"),
            "Device10": device("10.0.0.10", "00:00:00:00:00:0A"),
            "Device3": device("10.0.0.3", "00:00:00:00:00:03"),
            "LGTV Companion": {"Version": 3},
            "Zzz": "after the settings node: not a device, untouched"
        });
        let id = insert_device(&mut document, device("10.0.0.99", MAC));
        assert_eq!(id, "Device4");
        let ips: Vec<&str> = ["Device1", "Device2", "Device3", "Device4"]
            .iter()
            .map(|key| document[*key]["IP"].as_str().unwrap())
            .collect();
        assert_eq!(ips, ["10.0.0.1", "10.0.0.3", "10.0.0.10", "10.0.0.99"]);
        assert!(document.get("Device10").is_none());
        assert_eq!(
            document["Zzz"],
            "after the settings node: not a device, untouched"
        );
    }

    #[test]
    fn other_device_keys_come_after_numbered_ones() {
        let mut document = json!({
            "Bedroom": device("10.0.0.5", "00:00:00:00:00:05"),
            "Device2": device("10.0.0.2", "00:00:00:00:00:02"),
            "LGTV Companion": {"Version": 3}
        });
        let renamed = renumber_devices(&mut document);
        assert_eq!(
            renamed,
            [
                ("Device2".to_string(), "Device1".to_string()),
                ("Bedroom".to_string(), "Device2".to_string())
            ]
        );
    }

    #[test]
    fn existing_devices_are_found() {
        let document = json!({
            "Device1": {"IP": "10.0.0.1", "MAC": ["a8-23-fe-01-02-03"]},
            "Device2": {"IP": "10.0.0.2", "MAC": ["00:00:00:00:00:02"]},
            "LGTV Companion": {"Version": 3}
        });
        assert_eq!(
            find_existing(&document, "10.0.0.1", MAC),
            Some(Existing::SameMac {
                id: "Device1".into(),
                same_ip: true
            })
        );
        // Same MAC wins over the same IP of another device
        assert_eq!(
            find_existing(&document, "10.0.0.2", MAC),
            Some(Existing::SameMac {
                id: "Device1".into(),
                same_ip: false
            })
        );
        assert_eq!(
            find_existing(&document, "10.0.0.2", "11:11:11:11:11:11"),
            Some(Existing::SameIp {
                id: "Device2".into()
            })
        );
        assert_eq!(
            find_existing(&document, "10.0.0.9", "11:11:11:11:11:11"),
            None
        );
        assert_eq!(find_existing(&Value::Null, "10.0.0.9", MAC), None);
    }

    /// A temporary folder for config files, removed when dropped.
    struct TempDir(std::path::PathBuf);
    impl TempDir {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("lgtvc-setup-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            TempDir(dir)
        }
        fn config(&self) -> std::path::PathBuf {
            self.0.join("sub").join("config.json")
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn no_mac(_: Ipv4Addr) -> Option<String> {
        None
    }

    fn read(path: &Path) -> Value {
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
    }

    /// With a name and MAC given, the file is created with the new device. (Its
    /// NewSockConnect depends on what listens on 127.0.0.2:3001/3000 on this PC, so it
    /// isn't checked here; `detect_ssl_on` has its own tests.)
    #[tokio::test]
    async fn add_creates_file() {
        let dir = TempDir::new("create");
        let request = AddRequest {
            ip: Ipv4Addr::new(127, 0, 0, 2),
            mac: Some(MAC.into()),
            name: Some("Living room".into()),
        };
        let outcome = add_device(&dir.config(), request, no_mac).await.unwrap();
        assert_eq!(outcome, AddOutcome::Added("Device1".into()));
        let document = read(&dir.config());
        assert_eq!(document["LGTV Companion"], json!({"Version": 3}));
        assert_eq!(document["Device1"]["Name"], "Living room");
        assert_eq!(document["Device1"]["MAC"], json!([MAC]));
        let text = std::fs::read_to_string(dir.config()).unwrap();
        assert!(text.starts_with("{") && text.contains("\n    \"Device1\": {"));
    }

    #[tokio::test]
    async fn add_existing_mac_updates_ip_or_does_nothing() {
        let dir = TempDir::new("existing");
        std::fs::create_dir_all(dir.config().parent().unwrap()).unwrap();
        let original = json!({
            "Device2": {"IP": "127.0.0.9", "MAC": [MAC], "Name": "TV", "Subnet": "1.2.3.4"},
            "LGTV Companion": {"Version": 3}
        });
        std::fs::write(dir.config(), original.to_string()).unwrap();

        let same = AddRequest {
            ip: Ipv4Addr::new(127, 0, 0, 9),
            mac: Some(MAC.into()),
            name: None,
        };
        let outcome = add_device(&dir.config(), same, no_mac).await.unwrap();
        assert_eq!(outcome, AddOutcome::AlreadyConfigured("Device2".into()));
        // Untouched, not even renumbered
        assert_eq!(read(&dir.config()), original);

        let moved = AddRequest {
            ip: Ipv4Addr::new(127, 0, 0, 7),
            mac: Some(MAC.into()),
            name: None,
        };
        let outcome = add_device(&dir.config(), moved, no_mac).await.unwrap();
        assert_eq!(outcome, AddOutcome::IpUpdated("Device1".into()));
        let document = read(&dir.config());
        assert_eq!(document["Device1"]["IP"], "127.0.0.7");
        assert_eq!(document["Device1"]["Name"], "TV");
        assert_ne!(document["Device1"]["Subnet"], "1.2.3.4");
    }

    fn paired(ip: [u8; 4], macs: &[&str]) -> PairedDevice {
        PairedDevice {
            ip: Ipv4Addr::from(ip),
            macs: macs.iter().map(|m| m.to_string()).collect(),
            name: "Bedroom TV".into(),
            key: "new-key".into(),
            ssl: false,
        }
    }

    #[test]
    fn save_paired_adds_device_with_key_and_all_macs() {
        let dir = TempDir::new("paired-add");
        let wifi = "A8:23:FE:01:02:04";
        let outcome = save_paired_device(&dir.config(), &paired([127, 0, 0, 5], &[MAC, wifi]));
        assert_eq!(outcome.unwrap(), SaveOutcome::Added("Device1".into()));
        let device = &read(&dir.config())["Device1"];
        assert_eq!(device["SessionKey"], "new-key");
        assert_eq!(device["MAC"], json!([MAC, wifi]));
        assert_eq!(device["Name"], "Bedroom TV");
        assert_eq!(device["NewSockConnect"], false);
        assert_eq!(device["IP"], "127.0.0.5");
    }

    #[test]
    fn save_paired_updates_device_with_same_mac() {
        let dir = TempDir::new("paired-update");
        std::fs::create_dir_all(dir.config().parent().unwrap()).unwrap();
        let original = json!({
            "Device1": {"IP": "127.0.0.1", "MAC": ["00:00:00:00:00:01"]},
            "Device3": {"IP": "127.0.0.9", "MAC": ["a8-23-fe-01-02-03"], "Name": "Old",
                        "SessionKey": "old", "Subnet": "1.2.3.4", "NewSockConnect": true},
            "LGTV Companion": {"Version": 3}
        });
        std::fs::write(dir.config(), original.to_string()).unwrap();
        let wifi = "A8:23:FE:01:02:04";

        // Same IP, shares a MAC: key, name and the missing MAC; subnet and
        // NewSockConnect stay; renumbered Device3 → Device2
        let outcome = save_paired_device(&dir.config(), &paired([127, 0, 0, 9], &[MAC, wifi]));
        assert_eq!(outcome.unwrap(), SaveOutcome::Updated("Device2".into()));
        let device = &read(&dir.config())["Device2"];
        assert_eq!(device["SessionKey"], "new-key");
        assert_eq!(device["Name"], "Bedroom TV");
        assert_eq!(device["MAC"], json!(["a8-23-fe-01-02-03", wifi]));
        assert_eq!(device["Subnet"], "1.2.3.4");
        assert_eq!(device["NewSockConnect"], true);

        // Same MAC at a new IP: IP and subnet updated too
        let outcome = save_paired_device(&dir.config(), &paired([127, 0, 0, 7], &[wifi]));
        assert_eq!(outcome.unwrap(), SaveOutcome::Updated("Device2".into()));
        let device = &read(&dir.config())["Device2"];
        assert_eq!(device["IP"], "127.0.0.7");
        assert_ne!(device["Subnet"], "1.2.3.4");
        assert_eq!(device["MAC"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn save_paired_refuses_ip_of_another_tv() {
        let dir = TempDir::new("paired-inuse");
        std::fs::create_dir_all(dir.config().parent().unwrap()).unwrap();
        let original = json!({
            "Device1": {"IP": "127.0.0.9", "MAC": ["00:00:00:00:00:01"]},
            "LGTV Companion": {"Version": 3}
        });
        std::fs::write(dir.config(), original.to_string()).unwrap();
        let outcome = save_paired_device(&dir.config(), &paired([127, 0, 0, 9], &[MAC]));
        assert_eq!(outcome.unwrap(), SaveOutcome::IpInUse("Device1".into()));
        assert_eq!(read(&dir.config()), original);
    }

    #[tokio::test]
    async fn add_ip_in_use_by_other_mac() {
        let dir = TempDir::new("ipinuse");
        std::fs::create_dir_all(dir.config().parent().unwrap()).unwrap();
        let original = json!({
            "Device1": {"IP": "127.0.0.9", "MAC": ["00:00:00:00:00:01"]},
            "LGTV Companion": {"Version": 3}
        });
        std::fs::write(dir.config(), original.to_string()).unwrap();
        let request = AddRequest {
            ip: Ipv4Addr::new(127, 0, 0, 9),
            mac: Some(MAC.into()),
            name: Some("x".into()),
        };
        let outcome = add_device(&dir.config(), request, no_mac).await.unwrap();
        assert_eq!(outcome, AddOutcome::IpInUse("Device1".into()));
        assert_eq!(read(&dir.config()), original);
    }

    #[tokio::test]
    async fn add_without_mac_needs_lookup() {
        let dir = TempDir::new("nomac");
        let request = AddRequest {
            ip: Ipv4Addr::new(127, 0, 0, 2),
            mac: None,
            name: Some("x".into()),
        };
        let error = add_device(&dir.config(), request, no_mac)
            .await
            .unwrap_err();
        assert!(matches!(error, AddError::MacNotFound(_)));
        assert!(error.to_string().starts_with(
            "Could not find the MAC address of 127.0.0.2. Turn the TV on, or give the MAC:"
        ));
        assert!(!dir.config().exists());
    }

    #[tokio::test]
    async fn add_refuses_broken_config() {
        let dir = TempDir::new("broken");
        std::fs::create_dir_all(dir.config().parent().unwrap()).unwrap();
        std::fs::write(dir.config(), "{broken").unwrap();
        let request = AddRequest {
            ip: Ipv4Addr::new(127, 0, 0, 2),
            mac: Some(MAC.into()),
            name: Some("x".into()),
        };
        let error = add_device(&dir.config(), request, no_mac)
            .await
            .unwrap_err();
        assert!(matches!(error, AddError::LoadConfig));
        assert_eq!(std::fs::read_to_string(dir.config()).unwrap(), "{broken");
    }

    /// Ports that refuse connections: bind, note the port, close.
    async fn closed_port() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        listener.local_addr().unwrap().port()
    }

    #[tokio::test]
    async fn ssl_detected_by_tls_handshake() {
        let cert = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
        let key = rustls::pki_types::PrivateKeyDer::Pkcs8(
            rustls::pki_types::PrivatePkcs8KeyDer::from(cert.signing_key.serialize_der()),
        );
        let config = tls::test_server_config(cert.cert.der().clone(), key);
        let acceptor = tokio_rustls::TlsAcceptor::from(config);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let tls_port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (tcp, _) = listener.accept().await.unwrap();
            let _ = acceptor.accept(tcp).await;
        });
        let plain = closed_port().await;
        let limit = Duration::from_secs(2);
        assert!(detect_ssl_on("127.0.0.1", tls_port, plain, limit).await);
    }

    #[tokio::test]
    async fn plain_port_only_means_no_ssl() {
        let tls_port = closed_port().await;
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let plain = listener.local_addr().unwrap().port();
        let limit = Duration::from_secs(2);
        assert!(!detect_ssl_on("127.0.0.1", tls_port, plain, limit).await);
    }

    #[tokio::test]
    async fn no_answer_keeps_ssl_default() {
        let (tls_port, plain) = (closed_port().await, closed_port().await);
        let limit = Duration::from_secs(2);
        assert!(detect_ssl_on("127.0.0.1", tls_port, plain, limit).await);
    }

    #[test]
    fn device_numbers() {
        assert_eq!(device_number("Device12"), Some(12));
        assert_eq!(device_number("Device"), None);
        assert_eq!(device_number("Device1a"), None);
        assert_eq!(device_number("Bedroom"), None);
    }
}
