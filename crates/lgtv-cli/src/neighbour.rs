//! The MAC address of a host on the local network, from the OS neighbour (ARP) table.
//!
//! New code (no C++ equivalent: the C++ UI gets MACs from Windows' device list).
//! Per-OS, so it lives in the CLI, not in `lgtv-core` (CLAUDE.md). Used by `-scan`
//! (plan.md decision 2026-12-11). Only hosts on one of this PC's subnets have an
//! entry; that is where SSDP finds TVs anyway.

use lgtv_core::wol::{format_mac, parse_mac};
use std::net::Ipv4Addr;

/// The MAC of `ip` in WinUI format ("AA:BB:CC:DD:EE:FF"), or `None` if unknown (no
/// entry, no answer, or an OS without an implementation yet, e.g. macOS).
///
/// Blocking: on Windows it may send an ARP request and wait for the answer, so call
/// it from `tokio::task::spawn_blocking`.
pub fn mac_for(ip: Ipv4Addr) -> Option<String> {
    platform::mac_for(ip)
        .filter(|mac| *mac != [0u8; 6])
        .map(|mac| format_mac(&mac))
}

#[cfg(windows)]
mod platform {
    use std::net::Ipv4Addr;
    use windows_sys::Win32::NetworkManagement::IpHelper::SendARP;

    /// `SendARP()` answers from the ARP cache, or sends an ARP request and waits for
    /// the reply. Needs no admin rights.
    pub fn mac_for(ip: Ipv4Addr) -> Option<[u8; 6]> {
        let mut buffer = [0u8; 8];
        let mut length = buffer.len() as u32;
        // `IPAddr` is the address in network byte order, i.e. the four octets as
        // they lie in memory.
        let destination = u32::from_ne_bytes(ip.octets());
        // SAFETY: `buffer` and `length` are valid, writable and outlive the call;
        // SendARP writes at most `length` (8) bytes into `buffer` and the number of
        // bytes written into `length`.
        let result = unsafe { SendARP(destination, 0, buffer.as_mut_ptr().cast(), &mut length) };
        if result != 0 || length != 6 {
            return None;
        }
        let mut mac = [0u8; 6];
        mac.copy_from_slice(&buffer[..6]);
        Some(mac)
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::net::Ipv4Addr;

    /// The kernel's ARP table, as text.
    pub fn mac_for(ip: Ipv4Addr) -> Option<[u8; 6]> {
        let table = std::fs::read_to_string("/proc/net/arp").ok()?;
        super::parse_proc_net_arp(&table, ip)
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod platform {
    use std::net::Ipv4Addr;

    pub fn mac_for(_ip: Ipv4Addr) -> Option<[u8; 6]> {
        None
    }
}

/// Find `ip` in the text of Linux's `/proc/net/arp`:
///
/// ```text
/// IP address       HW type     Flags       HW address            Mask     Device
/// 192.168.1.56     0x1         0x2         a8:23:fe:01:02:03     *        eth0
/// ```
///
/// Only completed entries count (flag `ATF_COM`, 0x2); an incomplete one has no
/// answer yet and shows 00:00:00:00:00:00.
// Not cfg(linux) so the tests run on every OS; `allow` silences "unused" elsewhere.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn parse_proc_net_arp(table: &str, ip: Ipv4Addr) -> Option<[u8; 6]> {
    const ATF_COM: u32 = 0x2;
    let ip = ip.to_string();
    for line in table.lines().skip(1) {
        let columns: Vec<&str> = line.split_whitespace().collect();
        if columns.len() < 4 || columns[0] != ip {
            continue;
        }
        let flags = u32::from_str_radix(columns[2].trim_start_matches("0x"), 16).unwrap_or(0);
        if flags & ATF_COM == 0 {
            continue;
        }
        if let Some(mac) = parse_mac(columns[3]).filter(|mac| *mac != [0u8; 6]) {
            return Some(mac);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "\
IP address       HW type     Flags       HW address            Mask     Device
192.168.1.1      0x1         0x2         00:11:22:33:44:55     *        eth0
192.168.1.77     0x1         0x0         00:00:00:00:00:00     *        eth0
192.168.1.56     0x1         0x2         a8:23:fe:01:02:03     *        eth0
";

    #[test]
    fn proc_net_arp_lookup() {
        let tv = Ipv4Addr::new(192, 168, 1, 56);
        assert_eq!(
            parse_proc_net_arp(TABLE, tv),
            Some([0xa8, 0x23, 0xfe, 0x01, 0x02, 0x03])
        );
        // Incomplete entry: no MAC yet
        assert_eq!(
            parse_proc_net_arp(TABLE, Ipv4Addr::new(192, 168, 1, 77)),
            None
        );
        // Not in the table; "192.168.1.5" must not match "192.168.1.56"
        assert_eq!(
            parse_proc_net_arp(TABLE, Ipv4Addr::new(192, 168, 1, 5)),
            None
        );
        assert_eq!(parse_proc_net_arp("", tv), None);
    }

    #[test]
    fn loopback_has_no_mac() {
        assert_eq!(mac_for(Ipv4Addr::LOCALHOST), None);
    }
}
