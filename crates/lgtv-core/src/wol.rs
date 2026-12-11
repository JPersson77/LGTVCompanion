//! Wake-on-LAN: magic packets, where to send them, and the repeat loop.

use crate::config::{Device, WakeMethod};
use crate::tools::{atoi, stringsplit};
use std::net::{IpAddr, Ipv4Addr, SocketAddrV4, UdpSocket};
use std::time::Duration;
use tokio::time::{Instant, sleep};

/// Magic packets go to the "discard" port.
pub const WOL_PORT: u16 = 9;
/// Delay before the first round of packets.
// Port of: web_os_client.cpp runWOL() (expires_after 200 ms)
pub const FIRST_ROUND_DELAY: Duration = Duration::from_millis(200);
/// Pause between rounds.
// Port of: web_os_client.cpp TIMER_WOL_WAIT
pub const ROUND_INTERVAL: Duration = Duration::from_millis(1000);

/// Build a Wake-on-LAN "magic packet": 6 bytes of 0xFF followed by
/// the target MAC address repeated 16 times (102 bytes in total).
///
/// Port of: LGTV Companion Service/web_os_client.cpp makeMagicPacket()
pub fn magic_packet(mac: [u8; 6]) -> [u8; 102] {
    let mut packet = [0xFFu8; 102];
    for i in 0..16 {
        let start = 6 + i * 6;
        packet[start..start + 6].copy_from_slice(&mac);
    }
    packet
}

/// Parse a MAC address the way the C++ app does: the separators `.`, `:`, `-` and
/// space are removed, and exactly 12 hex digits must remain. So "a8:23:fe:01:02:03",
/// "A8-23-FE-01-02-03", "a823.fe01.0203" and "a823fe010203" are all accepted.
///
/// Port of: LGTV Companion Service/web_os_client.cpp makeMagicPacket() (MAC clean-up)
// PORT-NOTE: C++ parses each byte with std::stoul(.., 16), which also accepts odd
// input such as "+f" or "0x", and throws on non-hex digits. Here invalid hex simply
// gives None.
pub fn parse_mac(text: &str) -> Option<[u8; 6]> {
    let cleaned: String = text
        .chars()
        .filter(|c| !matches!(c, '.' | ':' | '-' | ' '))
        .collect();
    if cleaned.len() != 12 {
        return None;
    }
    let mut mac = [0u8; 6];
    for (i, byte) in mac.iter_mut().enumerate() {
        *byte = u8::from_str_radix(cleaned.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(mac)
}

/// A MAC address as the WinUI app stores it: uppercase hex, colon-separated
/// ("A8:23:FE:01:02:03").
///
/// Port of: LGTV Companion UI WinUI/DeviceScanner.cpp scanner::Scan() (MAC text)
pub fn format_mac(mac: &[u8; 6]) -> String {
    mac.iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

/// The subnet's broadcast address as text, e.g. ("192.168.1.10", "255.255.255.0")
/// → "192.168.1.255". `None` when either value doesn't have exactly four parts.
///
/// Port of: web_os_client.cpp onWOL() (WOL_TYPE_SUBNETBROADCAST branch)
// PORT-NOTE: ported exactly, including the oddities: each part goes through atoi()
// (so a non-number counts as 0, and "255.255.x.0" acts like "255.255.0.0"), and each
// octet is `256 + (ip | ~mask)`, which is only a valid octet when both parts are
// 0-255. Results such as "-1" or "300" don't parse as an address, and the caller
// then skips this destination, as C++ does when make_address() fails.
pub fn subnet_broadcast(ip: &str, subnet: &str) -> Option<String> {
    let ip_parts = stringsplit(ip, ".");
    let subnet_parts = stringsplit(subnet, ".");
    if ip_parts.len() != 4 || subnet_parts.len() != 4 {
        return None;
    }
    let octets: Vec<String> = ip_parts
        .iter()
        .zip(&subnet_parts)
        .map(|(a, b)| {
            // `!` on an integer is bitwise NOT (C++ `~`). wrapping_add: C++ overflow
            // would be undefined behaviour; it can only happen for absurd input.
            256i32.wrapping_add(atoi(a) | !atoi(b)).to_string()
        })
        .collect();
    Some(octets.join("."))
}

/// Where to send magic packets for `device`, in the order the C++ service sends them:
/// network broadcast, the TV's IP, the subnet broadcast. Addresses that don't parse
/// are left out.
///
/// Port of: web_os_client.cpp onWOL() (building `endpoint_ips`)
// PORT-NOTE: on Windows C++ also adds a transient ARP entry for the TV's IP (methods
// IP and Auto; needs admin rights, so in practice only the service). It is
// OS-specific and comes with the per-OS modules in Stage 2 (plan.md decision
// 2026-12-10). Without it, method 2 (IP only) fails once the OS has forgotten the
// TV's MAC; Auto still broadcasts.
pub fn destinations(method: WakeMethod, ip: &str, subnet: &str) -> Vec<SocketAddrV4> {
    let mut texts: Vec<String> = Vec::new();
    if matches!(method, WakeMethod::NetworkBroadcast | WakeMethod::Auto) {
        texts.push("255.255.255.255".to_string());
    }
    if matches!(method, WakeMethod::Ip | WakeMethod::Auto) {
        texts.push(ip.to_string());
    }
    if matches!(method, WakeMethod::SubnetBroadcast | WakeMethod::Auto)
        && let Some(broadcast) = subnet_broadcast(ip, subnet)
    {
        texts.push(broadcast);
    }
    // `filter_map` keeps only the entries for which the closure returns Some.
    texts
        .iter()
        .filter_map(|text| text.parse::<Ipv4Addr>().ok())
        .map(|address| SocketAddrV4::new(address, WOL_PORT))
        .collect()
}

/// The PC's own IPv4 address on the network adapter that reaches `tv_ip`, e.g.
/// 192.168.1.60 on the Wi-Fi adapter. `None` if `tv_ip` isn't an IPv4 address or the
/// OS has no route to it.
///
/// A UDP "connect" sends no datagram and waits for nothing: it only makes the OS pick
/// the route and the local address for that destination, from its routing table. So
/// it works while the TV is off. (Windows may start an ARP lookup in the background;
/// nothing depends on it.)
pub fn local_address_towards(tv_ip: &str) -> Option<Ipv4Addr> {
    let tv: Ipv4Addr = tv_ip.parse().ok()?;
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((tv, WOL_PORT)).ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(local) if !local.is_unspecified() => Some(local),
        _ => None,
    }
}

/// Something that can send UDP datagrams. The real one is [`UdpSender`]; tests use a
/// fake that records what was sent. (A trait is like a C++ abstract base class;
/// `begin_round` has a default body, like a non-pure virtual function.)
pub(crate) trait PacketSender {
    /// Called at the start of every round of packets.
    fn begin_round(&mut self) {}
    /// Send errors are ignored, as in C++ (which only writes them to the log).
    fn send(&mut self, packet: &[u8; 102], to: SocketAddrV4);
}

/// Sends over a real UDP socket with broadcasting enabled, bound to the local address
/// that reaches the TV.
pub(crate) struct UdpSender {
    tv_ip: String,
    /// `None` if no socket could be created this round; sending then does nothing.
    socket: Option<UdpSocket>,
}

impl UdpSender {
    pub(crate) fn new(tv_ip: &str) -> Self {
        UdpSender {
            tv_ip: tv_ip.to_string(),
            socket: None,
        }
    }
}

impl PacketSender for UdpSender {
    /// A new socket every round, as C++ does, so a network that changes during the
    /// power-on (e.g. Wi-Fi reconnecting after resume) is picked up.
    ///
    /// Port of: web_os_client.cpp onWOL() (socket open, broadcast option, bind)
    // PORT-NOTE: C++ binds the socket only when `NicLuid` is set (to that NIC's IP);
    // otherwise the OS picks the adapter for 255.255.255.255, which can be a virtual
    // one (VMware, VPN), so method 1 fails. Here the socket is always bound to the
    // local address that reaches the TV (plan.md decision 2026-12-10). `NicLuid`
    // binding comes in Stage 2 and will take precedence. As in C++, a failed bind or
    // broadcast option is ignored and sending goes ahead.
    // PORT-NOTE: C++ opens a socket for every MAC in every round; here one per round.
    // Not observable on the network.
    fn begin_round(&mut self) {
        let local = local_address_towards(&self.tv_ip).unwrap_or(Ipv4Addr::UNSPECIFIED);
        // A plain std (blocking) socket is fine here: sending a 102-byte UDP datagram
        // doesn't wait for anything, so it can't stall the async runtime.
        self.socket = UdpSocket::bind((local, 0))
            .or_else(|_| UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)))
            .ok();
        if let Some(socket) = &self.socket {
            let _ = socket.set_broadcast(true);
        }
    }

    fn send(&mut self, packet: &[u8; 102], to: SocketAddrV4) {
        if let Some(socket) = &self.socket {
            let _ = socket.send_to(packet, to);
        }
    }
}

/// One round: for every valid MAC of the device, one magic packet to each destination.
///
/// Port of: web_os_client.cpp onWOL() (loop over `mac_addresses`)
pub(crate) fn send_round(device: &Device, sender: &mut impl PacketSender) {
    sender.begin_round();
    let targets = destinations(device.wake_method, &device.ip, &device.subnet);
    for mac_text in &device.mac_addresses {
        // C++ logs "Failed to create magic packet" for an invalid MAC and moves on.
        let Some(mac) = parse_mac(mac_text) else {
            continue;
        };
        let packet = magic_packet(mac);
        for &target in &targets {
            sender.send(&packet, target);
        }
    }
}

/// Send a round of magic packets 200 ms after starting and then every second, until
/// `timeout` has passed since `start`. The caller stops it earlier, when the TV
/// answers, by dropping the future (in Rust, dropping an unfinished future cancels it).
///
/// Port of: web_os_client.cpp runWOL(), onWOL() (timer and stop condition)
// PORT-NOTE: C++ compares whole seconds of wall-clock time (time(0)); this uses the
// monotonic clock, truncated to whole seconds for the same comparison.
pub(crate) async fn send_until(
    device: &Device,
    start: Instant,
    timeout: Duration,
    sender: &mut impl PacketSender,
) {
    sleep(FIRST_ROUND_DELAY).await;
    while start.elapsed().as_secs() < timeout.as_secs() {
        send_round(device, sender);
        sleep(ROUND_INTERVAL).await;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn format_mac_like_winui() {
        assert_eq!(
            format_mac(&[0xa8, 0x23, 0xfe, 0x01, 0x02, 0x03]),
            "A8:23:FE:01:02:03"
        );
        let text = format_mac(&[0, 0x1b, 0xff, 0x10, 0x9, 0xab]);
        assert_eq!(text, "00:1B:FF:10:09:AB");
        assert_eq!(parse_mac(&text), Some([0, 0x1b, 0xff, 0x10, 0x9, 0xab]));
    }

    #[test]
    fn magic_packet_layout() {
        let mac = [0xA8, 0x23, 0xFE, 0x01, 0x02, 0x03];
        let packet = magic_packet(mac);
        assert_eq!(&packet[..6], &[0xFFu8; 6]);
        for i in 0..16 {
            assert_eq!(&packet[6 + i * 6..12 + i * 6], &mac);
        }
    }

    #[test]
    fn parses_mac_formats_like_cpp() {
        let expected = Some([0xA8, 0x23, 0xFE, 0x01, 0x02, 0x03]);
        assert_eq!(parse_mac("a8:23:fe:01:02:03"), expected);
        assert_eq!(parse_mac("A8-23-FE-01-02-03"), expected);
        assert_eq!(parse_mac("a823.fe01.0203"), expected);
        assert_eq!(parse_mac("a823fe010203"), expected);
        assert_eq!(parse_mac("a8 23 fe 01 02 03"), expected);
        assert_eq!(parse_mac("not a mac"), None);
        assert_eq!(parse_mac("a8:23:fe:01:02"), None);
        assert_eq!(parse_mac("zz:23:fe:01:02:03"), None);
    }

    #[test]
    fn subnet_broadcast_table() {
        let cases = [
            ("192.168.1.10", "255.255.255.0", Some("192.168.1.255")),
            // /23
            ("192.168.2.10", "255.255.254.0", Some("192.168.3.255")),
            ("192.168.3.10", "255.255.254.0", Some("192.168.3.255")),
            // /16
            ("10.20.30.40", "255.255.0.0", Some("10.20.255.255")),
            ("10.20.30.40", "0.0.0.0", Some("255.255.255.255")),
            // atoi quirks: a non-number counts as 0
            ("192.168.1.10", "255.255.x.0", Some("192.168.255.255")),
            // out-of-range parts give a result that is not an address
            ("192.168.1.10", "255.255.256.0", Some("192.168.-1.255")),
            ("192.168.1.10", "255.255.255.-1", Some("192.168.1.266")),
            // wrong number of parts
            ("192.168.1.10", "255.255.255", None),
            ("192.168.1.10", "255.255.255.0.0", None),
            ("tv.local", "255.255.255.0", None),
            ("", "255.255.255.0", None),
        ];
        for (ip, subnet, expected) in cases {
            assert_eq!(
                subnet_broadcast(ip, subnet).as_deref(),
                expected,
                "{ip} / {subnet}"
            );
        }
    }

    fn dest(text: &str) -> SocketAddrV4 {
        SocketAddrV4::new(text.parse().unwrap(), WOL_PORT)
    }

    #[test]
    fn destinations_per_method() {
        let ip = "192.168.1.10";
        let mask = "255.255.255.0";
        assert_eq!(
            destinations(WakeMethod::NetworkBroadcast, ip, mask),
            [dest("255.255.255.255")]
        );
        assert_eq!(
            destinations(WakeMethod::Ip, ip, mask),
            [dest("192.168.1.10")]
        );
        assert_eq!(
            destinations(WakeMethod::SubnetBroadcast, ip, mask),
            [dest("192.168.1.255")]
        );
        assert_eq!(
            destinations(WakeMethod::Auto, ip, mask),
            [
                dest("255.255.255.255"),
                dest("192.168.1.10"),
                dest("192.168.1.255")
            ]
        );
    }

    #[test]
    fn unparseable_destinations_are_skipped() {
        // malformed subnet: the subnet broadcast is dropped, the rest still go out
        assert_eq!(
            destinations(WakeMethod::Auto, "192.168.1.10", "255.255.256.0"),
            [dest("255.255.255.255"), dest("192.168.1.10")]
        );
        // no usable IP: only the network broadcast is left
        assert_eq!(
            destinations(WakeMethod::Auto, "", "255.255.255.0"),
            [dest("255.255.255.255")]
        );
        assert!(destinations(WakeMethod::Ip, "tv.local", "255.255.255.0").is_empty());
    }

    #[test]
    fn local_address_towards_uses_the_routing_table() {
        // loopback: the local address that reaches 127.0.0.1 is 127.0.0.1 (no network)
        assert_eq!(
            local_address_towards("127.0.0.1"),
            Some(Ipv4Addr::LOCALHOST)
        );
        // not an IPv4 address: no lookup at all (no DNS)
        assert_eq!(local_address_towards("tv.local"), None);
        assert_eq!(local_address_towards(""), None);
    }

    /// Records every datagram with the (paused) clock time it was sent at.
    #[derive(Default)]
    pub(crate) struct FakeSender {
        pub(crate) sent: Vec<(Duration, [u8; 6], SocketAddrV4)>,
        pub(crate) start: Option<Instant>,
        pub(crate) rounds: usize,
    }

    impl PacketSender for FakeSender {
        fn begin_round(&mut self) {
            self.rounds += 1;
        }

        fn send(&mut self, packet: &[u8; 102], to: SocketAddrV4) {
            let start = *self.start.get_or_insert_with(Instant::now);
            let mac: [u8; 6] = packet[6..12].try_into().unwrap();
            self.sent.push((start.elapsed(), mac, to));
        }
    }

    pub(crate) fn test_device() -> Device {
        Device {
            id: "Device1".to_string(),
            ip: "192.168.1.10".to_string(),
            mac_addresses: vec!["a8:23:fe:01:02:03".to_string(), "bad".to_string()],
            session_key: "key".to_string(),
            wake_method: WakeMethod::Auto,
            ..Device::default()
        }
    }

    #[test]
    fn round_sends_each_valid_mac_to_each_destination() {
        let mut device = test_device();
        device.mac_addresses.push("a8-23-fe-0a-0b-0c".to_string());
        let mut sender = FakeSender::default();
        send_round(&device, &mut sender);
        let sent: Vec<_> = sender.sent.iter().map(|(_, mac, to)| (*mac, *to)).collect();
        let mac1 = [0xA8, 0x23, 0xFE, 0x01, 0x02, 0x03];
        let mac2 = [0xA8, 0x23, 0xFE, 0x0A, 0x0B, 0x0C];
        assert_eq!(
            sent,
            [
                (mac1, dest("255.255.255.255")),
                (mac1, dest("192.168.1.10")),
                (mac1, dest("192.168.1.255")),
                (mac2, dest("255.255.255.255")),
                (mac2, dest("192.168.1.10")),
                (mac2, dest("192.168.1.255")),
            ]
        );
    }

    // `start_paused`: tokio's clock is frozen and jumps forward whenever all tasks are
    // waiting on a timer, so this runs instantly but sees the real timing.
    #[tokio::test(start_paused = true)]
    async fn rounds_every_second_until_timeout() {
        let mut device = test_device();
        device.wake_method = WakeMethod::NetworkBroadcast;
        let mut sender = FakeSender {
            start: Some(Instant::now()),
            ..FakeSender::default()
        };
        send_until(&device, Instant::now(), Duration::from_secs(5), &mut sender).await;
        let times: Vec<u128> = sender.sent.iter().map(|(t, _, _)| t.as_millis()).collect();
        assert_eq!(times, [200, 1200, 2200, 3200, 4200]);
        // a fresh socket for every round
        assert_eq!(sender.rounds, 5);
    }
}
