//! Wake-on-LAN magic packets.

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
