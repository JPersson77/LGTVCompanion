//! Finding LG webOS TVs on the local network with SSDP, for `-scan` and `-setup`.
//!
//! New code: the C++ UI finds TVs through Windows' device enumeration (`SetupDi*`,
//! `LGTV Companion UI WinUI/DeviceScanner.cpp`), which doesn't exist on Linux
//! (CLAUDE.md: "Device discovery must use our own SSDP"). Only the naming rule is
//! ported from C++.
//!
//! How it works: an SSDP M-SEARCH for the webOS second-screen service is sent to the
//! multicast group 239.255.255.250:1900 from every network adapter. Each TV answers
//! with a unicast UDP reply carrying a LOCATION URL; a plain HTTP GET of that URL
//! returns the description XML with the TV's name, model number and UDN.

use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::Event;
use quick_xml::reader::Reader;
use socket2::{Domain, Protocol, Socket, Type};
use std::collections::BTreeMap;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use tokio::task::JoinSet;
use tokio::time::{Instant, timeout, timeout_at};

/// The SSDP service type every webOS TV announces.
pub const SEARCH_TARGET: &str = "urn:lge-com:service:webos-second-screen:1";
/// How long `-scan` listens for answers (plan.md decision 2026-12-11).
pub const LISTEN_TIME: Duration = Duration::from_secs(5);

const SSDP_GROUP: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::new(239, 255, 255, 250), 1900);
/// Each adapter sends the search twice, in case one UDP packet is lost.
const SEARCHES_PER_ADAPTER: usize = 2;
/// Routers needn't forward the search beyond the local network.
const MULTICAST_TTL: u32 = 2;
/// Limit for fetching one TV's description XML (connect, send, read).
const DESCRIPTION_TIMEOUT: Duration = Duration::from_secs(2);
/// The TV's description is about 1.4 KB; anything much bigger isn't one.
const MAX_HTTP_RESPONSE: u64 = 64 * 1024;

/// A TV found by [`scan`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundTv {
    /// The address the TV answered from.
    pub ip: Ipv4Addr,
    /// The default device name: the TV's friendlyName after [`device_name`]. Empty if
    /// the description couldn't be fetched.
    pub name: String,
    /// `modelNumber` from the description (e.g. "OLED65CX6LA"; `modelName` is only
    /// "LG Smart TV"). Empty if the description couldn't be fetched.
    pub model: String,
    /// The TV's unique device name, `uuid:…` (from the description, else from the
    /// SSDP reply's USN).
    pub udn: String,
}

/// The useful part of a TV's answer to the search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchReply {
    /// URL of the description XML (`LOCATION` header).
    pub location: String,
    /// `uuid:…` from the `USN` header (empty if missing).
    pub udn: String,
}

/// The fields `-scan` uses from a description XML.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Description {
    pub friendly_name: String,
    pub model_number: String,
    pub udn: String,
}

/// The M-SEARCH request (`MX: 2`: TVs answer within 2 seconds).
pub fn search_message() -> String {
    format!(
        "M-SEARCH * HTTP/1.1\r\n\
         HOST: 239.255.255.250:1900\r\n\
         MAN: \"ssdp:discover\"\r\n\
         MX: 2\r\n\
         ST: {SEARCH_TARGET}\r\n\r\n"
    )
}

/// Parse an answer to the search. Returns `None` unless it is a `200` reply for the
/// webOS service with a LOCATION: other devices (e.g. a Philips Hue bridge) answer
/// with their own service types and are ignored. Accepts CRLF and LF line ends.
pub fn parse_search_reply(text: &str) -> Option<SearchReply> {
    let mut lines = text.lines();
    let status = lines.next()?;
    let mut words = status.split_whitespace();
    let version = words.next()?;
    if !version.to_ascii_uppercase().starts_with("HTTP/1.") || words.next()? != "200" {
        return None;
    }
    let mut location = None;
    let mut search_target = None;
    let mut usn = "";
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match name.trim().to_ascii_lowercase().as_str() {
            "location" => location = Some(value),
            "st" => search_target = Some(value),
            "usn" => usn = value,
            _ => {}
        }
    }
    if !search_target?.eq_ignore_ascii_case(SEARCH_TARGET) {
        return None;
    }
    let location = location.filter(|l| !l.is_empty())?;
    // "uuid:…::urn:…": the device part comes before "::"
    let udn = usn.split("::").next().unwrap_or_default();
    Some(SearchReply {
        location: location.to_string(),
        udn: udn.to_string(),
    })
}

/// Read friendlyName, modelNumber and UDN of the root device from a UPnP description.
/// `None` if the XML is malformed.
pub fn parse_description(xml: &str) -> Option<Description> {
    let mut reader = Reader::from_str(xml);
    let mut description = Description::default();
    // Element names from the root down to the current element, e.g. root/device/UDN.
    let mut path: Vec<String> = Vec::new();
    loop {
        match reader.read_event().ok()? {
            Event::Start(element) => {
                let name = element.local_name();
                path.push(name.as_ref().to_string());
            }
            Event::End(_) => {
                path.pop();
            }
            Event::Text(text) => push_text(&mut description, &path, &text.xml10_content()),
            Event::CData(data) => push_text(&mut description, &path, &data.into_inner()),
            // `&amp;` etc. arrive as separate events between the text pieces
            Event::GeneralRef(reference) => {
                let resolved = if reference.is_char_ref() {
                    reference.resolve_char_ref().ok()?.map(String::from)
                } else {
                    resolve_predefined_entity(&reference).map(String::from)
                };
                push_text(&mut description, &path, &resolved?);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    description.friendly_name = description.friendly_name.trim().to_string();
    description.model_number = description.model_number.trim().to_string();
    description.udn = description.udn.trim().to_string();
    Some(description)
}

/// Append text inside `root/device/<field>` to the matching field. Embedded devices
/// (`deviceList`) sit deeper and are skipped.
fn push_text(description: &mut Description, path: &[String], text: &str) {
    let field = match path {
        [root, device, field] if root == "root" && device == "device" => field.as_str(),
        _ => return,
    };
    match field {
        "friendlyName" => description.friendly_name.push_str(text),
        "modelNumber" => description.model_number.push_str(text),
        "UDN" => description.udn.push_str(text),
        _ => {}
    }
}

/// The device name for a TV's friendlyName: the prefix "[LG] webOS TV " is removed
/// when the name is longer than 18 bytes ("[LG] webOS TV OLED65CX6LA" becomes
/// "OLED65CX6LA").
///
/// Port of: Common/preferences.cpp Preferences::Preferences() (device name) and
/// LGTV Companion UI WinUI/DeviceScanner.cpp scanner::Scan(); both use this rule.
pub fn device_name(friendly_name: &str) -> String {
    const PREFIX: &str = "[LG] webOS TV ";
    match friendly_name.strip_prefix(PREFIX) {
        Some(rest) if friendly_name.len() > 18 => rest.to_string(),
        _ => friendly_name.to_string(),
    }
}

/// Split `http://host[:port]/path` into the address to connect to (`host:port`) and
/// the path. Only plain http is supported (the TV serves its description that way).
fn split_http_url(url: &str) -> Option<(String, String)> {
    let scheme_end = url.find("://")?;
    if !url[..scheme_end].eq_ignore_ascii_case("http") {
        return None;
    }
    let rest = &url[scheme_end + 3..];
    let (host, path) = match rest.find('/') {
        Some(slash) => (&rest[..slash], &rest[slash..]),
        None => (rest, "/"),
    };
    if host.is_empty() {
        return None;
    }
    let address = if host.contains(':') {
        host.to_string()
    } else {
        format!("{host}:80")
    };
    Some((address, path.to_string()))
}

/// The body of an HTTP/1.x response, if its status is 200. A `Content-Length`
/// shorter than the received data cuts the body. Chunked transfer encoding is not
/// supported (`None`); the TV sends a Content-Length.
fn http_body(response: &[u8]) -> Option<String> {
    let (head_end, separator_len) = find(response, b"\r\n\r\n")
        .map(|at| (at, 4))
        .or_else(|| find(response, b"\n\n").map(|at| (at, 2)))?;
    let head = String::from_utf8_lossy(&response[..head_end]);
    let mut lines = head.lines();
    let mut status = lines.next()?.split_whitespace();
    if !status.next()?.to_ascii_uppercase().starts_with("HTTP/1.") || status.next()? != "200" {
        return None;
    }
    let mut body = &response[head_end + separator_len..];
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim();
        if name.eq_ignore_ascii_case("transfer-encoding")
            && value.trim().eq_ignore_ascii_case("chunked")
        {
            return None;
        }
        if name.eq_ignore_ascii_case("content-length")
            && let Ok(length) = value.trim().parse::<usize>()
            && length < body.len()
        {
            body = &body[..length];
        }
    }
    Some(String::from_utf8_lossy(body).into_owned())
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// A minimal HTTP GET: one request with `Connection: close`, then read until the
/// server closes. `None` on any error, a status other than 200, or after `limit`.
/// (Hand-written, no HTTP client crate: plan.md decision 2026-12-11.)
pub async fn http_get(url: &str, limit: Duration) -> Option<String> {
    let (address, path) = split_http_url(url)?;
    // `timeout(…, async { … })` puts one time limit on the whole block.
    let response = timeout(limit, async {
        let mut stream = TcpStream::connect(&address).await?;
        let request =
            format!("GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).await?;
        let mut response = Vec::new();
        // `take` stops reading after MAX_HTTP_RESPONSE bytes.
        (&mut stream)
            .take(MAX_HTTP_RESPONSE)
            .read_to_end(&mut response)
            .await?;
        // `Ok::<_, io::Error>` tells the compiler the block's error type for `?`.
        Ok::<_, io::Error>(response)
    })
    .await
    .ok()?
    .ok()?;
    http_body(&response)
}

/// The IPv4 addresses of this PC's network adapters, loopback excluded. If the list
/// can't be read, or is empty, one unspecified address (0.0.0.0): the OS then picks
/// the adapter.
fn adapter_addresses() -> Vec<Ipv4Addr> {
    let mut addresses: Vec<Ipv4Addr> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|interface| match interface.addr {
            if_addrs::IfAddr::V4(v4) if !v4.ip.is_loopback() => Some(v4.ip),
            _ => None,
        })
        .collect();
    addresses.sort();
    addresses.dedup();
    if addresses.is_empty() {
        addresses.push(Ipv4Addr::UNSPECIFIED);
    }
    addresses
}

/// A UDP socket that sends multicast out of the adapter with address `local`
/// (`IP_MULTICAST_IF`) and receives the unicast answers on an OS-chosen port.
/// socket2 is needed because std and tokio can't set `IP_MULTICAST_IF`
/// (plan.md decision 2026-12-11).
fn search_socket(local: Ipv4Addr) -> io::Result<UdpSocket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    if !local.is_unspecified() {
        socket.set_multicast_if_v4(&local)?;
    }
    socket.set_multicast_ttl_v4(MULTICAST_TTL)?;
    socket.bind(&SocketAddr::from((local, 0)).into())?;
    // tokio needs a non-blocking socket; `.into()` converts socket2's socket into a
    // std one, which tokio then takes over (like handing an fd from one owner to another).
    socket.set_nonblocking(true)?;
    UdpSocket::from_std(socket.into())
}

/// Receive answers on `socket` until `deadline`. Every webOS answer is returned with
/// the address it came from; other answers are dropped. With `only`, answers from
/// other addresses are dropped too, and the first one from `only` ends the wait.
async fn collect_replies(
    socket: UdpSocket,
    deadline: Instant,
    only: Option<Ipv4Addr>,
) -> Vec<(Ipv4Addr, SearchReply)> {
    let mut replies = Vec::new();
    let mut buffer = [0u8; 4096];
    // `timeout_at` gives up when the deadline passes; `Ok(Ok(…))` means a packet arrived.
    while let Ok(received) = timeout_at(deadline, socket.recv_from(&mut buffer)).await {
        let Ok((size, SocketAddr::V4(from))) = received else {
            // A receive error (e.g. Windows reports ICMP "port unreachable" this way)
            // or an IPv6 sender: keep listening.
            continue;
        };
        if only.is_some_and(|ip| ip != *from.ip()) {
            continue;
        }
        let text = String::from_utf8_lossy(&buffer[..size]);
        if let Some(reply) = parse_search_reply(&text) {
            replies.push((*from.ip(), reply));
            if only.is_some() {
                break;
            }
        }
    }
    replies
}

/// Send the search from every adapter and collect the answers for `listen`. One
/// entry per TV address (a TV answers each search, from two source ports). With
/// `only`, just that address counts and its first answer ends the search.
async fn search(listen: Duration, only: Option<Ipv4Addr>) -> BTreeMap<Ipv4Addr, SearchReply> {
    let deadline = Instant::now() + listen;
    let message = search_message();
    let mut listeners = JoinSet::new();
    for local in adapter_addresses() {
        // An adapter that can't send (e.g. disconnected) is skipped.
        let Ok(socket) = search_socket(local) else {
            continue;
        };
        let mut sent = false;
        for _ in 0..SEARCHES_PER_ADAPTER {
            sent |= socket.send_to(message.as_bytes(), SSDP_GROUP).await.is_ok();
        }
        if sent {
            listeners.spawn(collect_replies(socket, deadline, only));
        }
    }
    // BTreeMap: sorted by address, so the output order is stable. The first answer
    // from each address wins.
    let mut found = BTreeMap::new();
    while let Some(joined) = listeners.join_next().await {
        for (ip, reply) in joined.expect("SSDP listener panicked") {
            found.entry(ip).or_insert(reply);
        }
        if only.is_some() && !found.is_empty() {
            // Dropping the JoinSet (when `found` is returned) stops the other listeners.
            break;
        }
    }
    found
}

/// Fetch the description of a TV that answered and build its [`FoundTv`]. If the
/// description can't be fetched, name and model stay empty and the UDN comes from
/// the search reply.
async fn describe(ip: Ipv4Addr, reply: SearchReply, limit: Duration) -> FoundTv {
    let description = http_get(&reply.location, limit)
        .await
        .and_then(|xml| parse_description(&xml))
        .unwrap_or_default();
    FoundTv {
        ip,
        name: device_name(&description.friendly_name),
        model: description.model_number,
        udn: if description.udn.is_empty() {
            reply.udn
        } else {
            description.udn
        },
    }
}

/// How long [`scan_one`] waits for the TV to answer (`MX: 2` plus some slack).
pub const SCAN_ONE_TIME: Duration = Duration::from_secs(3);

/// Find one TV: the normal multicast search, ending at the first answer from `ip`,
/// then its description. `None` if `ip` doesn't answer within `listen` (e.g. the TV
/// is off). A unicast search sent to the TV's IP would be simpler, but the TV doesn't
/// answer one (checked on a real TV, 2026-12-11).
pub async fn scan_one(ip: Ipv4Addr, listen: Duration) -> Option<FoundTv> {
    let reply = search(listen, Some(ip)).await.remove(&ip)?;
    Some(describe(ip, reply, DESCRIPTION_TIMEOUT).await)
}

/// Find the webOS TVs on the local network: search for `listen`, then fetch every
/// TV's description in parallel. Sorted by IP address. Only TVs that are switched on
/// answer.
pub async fn scan(listen: Duration) -> Vec<FoundTv> {
    let mut descriptions = JoinSet::new();
    for (ip, reply) in search(listen, None).await {
        descriptions.spawn(describe(ip, reply, DESCRIPTION_TIMEOUT));
    }
    let mut found = Vec::new();
    while let Some(joined) = descriptions.join_next().await {
        found.push(joined.expect("description task panicked"));
    }
    found.sort_by_key(|tv| tv.ip);
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    const WEBOS_REPLY_FILE: &str = include_str!("../tests/fixtures/ssdp_webos.txt");
    const OTHER_REPLY_FILE: &str = include_str!("../tests/fixtures/ssdp_other_device.txt");
    const DESCRIPTION: &str = include_str!("../tests/fixtures/description_webos.xml");
    const FIXTURE_UDN: &str = "uuid:00000000-1111-2222-3333-444444444444";

    /// A fixture with CRLF line ends, as SSDP sends it. Git checks text files out with
    /// CRLF on Windows but LF on Linux and macOS (`.gitattributes`: `text=auto`).
    fn wire(fixture: &str) -> String {
        fixture.replace("\r\n", "\n").replace('\n', "\r\n")
    }

    /// The TV's answer to the search.
    fn webos_reply() -> String {
        wire(WEBOS_REPLY_FILE)
    }

    /// Another device's answer (a Hue bridge).
    fn other_reply() -> String {
        wire(OTHER_REPLY_FILE)
    }

    #[test]
    fn search_message_asks_for_webos() {
        let message = search_message();
        assert!(message.starts_with("M-SEARCH * HTTP/1.1\r\n"));
        assert!(message.contains("\r\nST: urn:lge-com:service:webos-second-screen:1\r\n"));
        assert!(message.contains("\r\nMAN: \"ssdp:discover\"\r\n"));
        assert!(message.ends_with("\r\n\r\n"));
    }

    #[test]
    fn webos_reply_is_parsed() {
        let reply = parse_search_reply(&webos_reply()).unwrap();
        assert_eq!(reply.location, "http://192.168.1.56:1749/");
        assert_eq!(reply.udn, FIXTURE_UDN);
    }

    #[test]
    fn reply_with_lf_line_ends_is_parsed() {
        let lf = webos_reply().replace("\r\n", "\n");
        assert_eq!(parse_search_reply(&lf), parse_search_reply(&webos_reply()));
        assert!(parse_search_reply(&lf).is_some());
    }

    #[test]
    fn other_devices_are_ignored() {
        assert_eq!(parse_search_reply(&other_reply()), None);
    }

    #[test]
    fn bad_replies_are_ignored() {
        let no_location = webos_reply().replace("Location: http://192.168.1.56:1749/\r\n", "");
        assert_eq!(parse_search_reply(&no_location), None);
        let not_ok = webos_reply().replace("200 OK", "404 Not Found");
        assert_eq!(parse_search_reply(&not_ok), None);
        let notify = webos_reply().replace("HTTP/1.1 200 OK", "NOTIFY * HTTP/1.1");
        assert_eq!(parse_search_reply(&notify), None);
        assert_eq!(parse_search_reply(""), None);
    }

    #[test]
    fn header_names_are_case_insensitive() {
        let upper = webos_reply()
            .replace("Location:", "LOCATION:")
            .replace("USN:", "usn:");
        assert_eq!(
            parse_search_reply(&upper),
            parse_search_reply(&webos_reply())
        );
    }

    #[test]
    fn description_is_parsed() {
        let description = parse_description(DESCRIPTION).unwrap();
        assert_eq!(description.friendly_name, "[LG] webOS TV OLED65CX6LA");
        assert_eq!(description.model_number, "OLED65CX6LA");
        assert_eq!(description.udn, FIXTURE_UDN);
    }

    #[test]
    fn description_entities_are_resolved() {
        let xml = DESCRIPTION.replace(
            "[LG] webOS TV OLED65CX6LA",
            "Living room &amp; kitchen &#x2013; TV",
        );
        let description = parse_description(&xml).unwrap();
        assert_eq!(
            description.friendly_name,
            "Living room & kitchen \u{2013} TV"
        );
    }

    #[test]
    fn embedded_devices_are_skipped() {
        let xml = DESCRIPTION.replace(
            "<serviceList>",
            "<deviceList><device><friendlyName>Other</friendlyName><UDN>uuid:x</UDN></device></deviceList><serviceList>",
        );
        let description = parse_description(&xml).unwrap();
        assert_eq!(description.friendly_name, "[LG] webOS TV OLED65CX6LA");
        assert_eq!(description.udn, FIXTURE_UDN);
    }

    #[test]
    fn malformed_description_is_none() {
        assert_eq!(parse_description("<root><device></root>"), None);
    }

    #[test]
    fn device_name_strips_prefix_like_cpp() {
        assert_eq!(device_name("[LG] webOS TV OLED65CX6LA"), "OLED65CX6LA");
        // Not longer than 18 bytes: kept whole
        assert_eq!(device_name("[LG] webOS TV ABCD"), "[LG] webOS TV ABCD");
        assert_eq!(device_name("[LG] webOS TV ABCDE"), "ABCDE");
        assert_eq!(device_name("Living room"), "Living room");
        assert_eq!(device_name(""), "");
    }

    #[test]
    fn http_urls_are_split() {
        assert_eq!(
            split_http_url("http://192.168.1.56:1749/"),
            Some(("192.168.1.56:1749".into(), "/".into()))
        );
        assert_eq!(
            split_http_url("HTTP://10.0.0.2/desc.xml"),
            Some(("10.0.0.2:80".into(), "/desc.xml".into()))
        );
        assert_eq!(
            split_http_url("http://10.0.0.2:8080"),
            Some(("10.0.0.2:8080".into(), "/".into()))
        );
        assert_eq!(split_http_url("https://10.0.0.2/"), None);
        assert_eq!(split_http_url("http:///x"), None);
        assert_eq!(split_http_url("10.0.0.2"), None);
    }

    #[test]
    fn http_body_rules() {
        let ok = b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello world";
        assert_eq!(http_body(ok).as_deref(), Some("hello"));
        let no_length = b"HTTP/1.1 200 OK\r\n\r\n<xml/>";
        assert_eq!(http_body(no_length).as_deref(), Some("<xml/>"));
        let lf = b"HTTP/1.0 200 OK\nServer: x\n\nbody";
        assert_eq!(http_body(lf).as_deref(), Some("body"));
        assert_eq!(http_body(b"HTTP/1.1 404 Not Found\r\n\r\n"), None);
        let chunked =
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n";
        assert_eq!(http_body(chunked), None);
        assert_eq!(http_body(b"HTTP/1.1 200 OK\r\nno end"), None);
    }

    /// A one-shot HTTP server on 127.0.0.1 that answers the first request with
    /// `response`; returns its URL and the request it received.
    async fn serve_once(response: String) -> (String, tokio::task::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut buffer = [0u8; 1024];
            while find(&request, b"\r\n\r\n").is_none() {
                let n = stream.read(&mut buffer).await.unwrap();
                request.extend_from_slice(&buffer[..n]);
            }
            stream.write_all(response.as_bytes()).await.unwrap();
            String::from_utf8(request).unwrap()
        });
        (url, server)
    }

    fn description_response() -> String {
        format!(
            "HTTP/1.1 200 OK\r\nServer: WebOS/4.1.0 UPnP/1.0\r\nContent-Length: {}\r\n\
             Content-Type: text/xml; charset=\"utf-8\"\r\nConnection: close\r\n\r\n{DESCRIPTION}",
            DESCRIPTION.len()
        )
    }

    #[tokio::test]
    async fn http_get_fetches_body() {
        let (url, server) = serve_once(description_response()).await;
        let body = http_get(&url, Duration::from_secs(2)).await.unwrap();
        assert_eq!(body, DESCRIPTION);
        let request = server.await.unwrap();
        assert!(request.starts_with("GET / HTTP/1.1\r\n"));
        assert!(request.contains("\r\nConnection: close\r\n"));
    }

    #[tokio::test]
    async fn http_get_times_out() {
        // Accepts but never answers
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let _server = tokio::spawn(async move {
            let (_stream, _) = listener.accept().await.unwrap();
            tokio::time::sleep(Duration::from_secs(10)).await;
        });
        let started = std::time::Instant::now();
        assert_eq!(http_get(&url, Duration::from_millis(200)).await, None);
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[tokio::test]
    async fn describe_uses_description() {
        let (url, _server) = serve_once(description_response()).await;
        let reply = SearchReply {
            location: url,
            udn: "uuid:from-usn".into(),
        };
        let tv = describe(
            Ipv4Addr::new(192, 168, 1, 56),
            reply,
            Duration::from_secs(2),
        )
        .await;
        assert_eq!(
            tv,
            FoundTv {
                ip: Ipv4Addr::new(192, 168, 1, 56),
                name: "OLED65CX6LA".into(),
                model: "OLED65CX6LA".into(),
                udn: FIXTURE_UDN.into(),
            }
        );
    }

    #[tokio::test]
    async fn describe_without_description() {
        let (url, _server) = serve_once("HTTP/1.1 500 Error\r\n\r\n".into()).await;
        let reply = SearchReply {
            location: url,
            udn: "uuid:from-usn".into(),
        };
        let tv = describe(Ipv4Addr::new(10, 0, 0, 7), reply, Duration::from_secs(2)).await;
        assert_eq!(
            tv,
            FoundTv {
                ip: Ipv4Addr::new(10, 0, 0, 7),
                name: String::new(),
                model: String::new(),
                udn: "uuid:from-usn".into(),
            }
        );
    }

    /// Replies sent over loopback: the TV's two answers and the Hue bridge's are
    /// received, only the webOS ones are kept.
    #[tokio::test]
    async fn replies_are_collected_and_filtered() {
        let receiver = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let to = receiver.local_addr().unwrap();
        for reply in [webos_reply(), other_reply(), webos_reply()] {
            // A new sender each time, like the TV's two source ports
            let sender = UdpSocket::bind("127.0.0.1:0").await.unwrap();
            sender.send_to(reply.as_bytes(), to).await.unwrap();
        }
        let deadline = Instant::now() + Duration::from_millis(300);
        let replies = collect_replies(receiver, deadline, None).await;
        assert_eq!(replies.len(), 2);
        for (ip, reply) in replies {
            assert_eq!(ip, Ipv4Addr::LOCALHOST);
            assert_eq!(reply.location, "http://192.168.1.56:1749/");
        }
    }

    /// With `only`, the first webOS answer from that address ends the wait at once.
    #[tokio::test]
    async fn first_answer_from_one_address_ends_wait() {
        let receiver = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let to = receiver.local_addr().unwrap();
        for reply in [other_reply(), webos_reply(), webos_reply()] {
            let sender = UdpSocket::bind("127.0.0.1:0").await.unwrap();
            sender.send_to(reply.as_bytes(), to).await.unwrap();
        }
        let started = std::time::Instant::now();
        let deadline = Instant::now() + Duration::from_secs(5);
        let replies = collect_replies(receiver, deadline, Some(Ipv4Addr::LOCALHOST)).await;
        assert_eq!(replies.len(), 1);
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[tokio::test]
    async fn answers_from_other_addresses_are_ignored() {
        let receiver = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let to = receiver.local_addr().unwrap();
        let sender = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        sender.send_to(webos_reply().as_bytes(), to).await.unwrap();
        let deadline = Instant::now() + Duration::from_millis(300);
        let only = Some(Ipv4Addr::new(192, 168, 1, 56));
        assert!(collect_replies(receiver, deadline, only).await.is_empty());
    }

    #[test]
    fn adapter_list_is_never_empty() {
        let addresses = adapter_addresses();
        assert!(!addresses.is_empty());
        assert!(addresses.iter().all(|ip| !ip.is_loopback()));
    }

    #[tokio::test]
    async fn search_socket_binds() {
        let socket = search_socket(Ipv4Addr::LOCALHOST).unwrap();
        assert_eq!(socket.local_addr().unwrap().ip(), Ipv4Addr::LOCALHOST);
    }
}
