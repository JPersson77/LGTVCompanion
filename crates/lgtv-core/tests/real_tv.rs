//! Tests against a real TV. Ignored by default; run with
//!
//! ```text
//! $env:LGTV_IP = "192.168.1.56"
//! cargo test -p lgtv-core --test real_tv -- --ignored --nocapture
//! ```
//!
//! They talk to the TV over TLS on port 3001 and print what the TV sends, for writing fixtures (sanitise keys before
//! committing anything).

use futures_util::{SinkExt, StreamExt};
use lgtv_core::lg_api::{LG_HANDSHAKE_NOTPAIRED_V3, LG_HANDSHAKE_PAIRED_V3};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::client::TlsStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{WebSocketStream, client_async};

fn tv_ip() -> String {
    std::env::var("LGTV_IP").expect("set LGTV_IP to the TV's IP address")
}

/// Print every frame the TV sends within `wait`; stop early if it closes.
async fn print_frames<S>(ws: &mut S, wait: Duration) -> bool
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    loop {
        match timeout(wait, ws.next()).await {
            Err(_) => {
                println!("  (nothing more within {wait:?})");
                return true;
            }
            Ok(Some(Ok(Message::Text(text)))) => println!("  TV: {text}"),
            Ok(Some(Ok(Message::Close(frame)))) => {
                println!("  TV closed the connection: {frame:?}");
                return false;
            }
            Ok(Some(Ok(other))) => println!("  TV (other): {other:?}"),
            Ok(Some(Err(error))) => {
                println!("  error: {error}");
                return false;
            }
            Ok(None) => {
                println!("  connection ended");
                return false;
            }
        }
    }
}

/// Open a WebSocket to the TV over TLS on port 3001 (newer firmware resets plain
/// connections on port 3000).
async fn open(ip: &str) -> WebSocketStream<TlsStream<TcpStream>> {
    let tcp = TcpStream::connect((ip, 3001)).await.unwrap();
    let tls = lgtv_core::tls::handshake(tcp, ip).await.unwrap();
    let (ws, _) = client_async(format!("wss://{ip}:3001/"), tls)
        .await
        .unwrap();
    ws
}

/// What does the TV answer to a register with a wrong key? Does the same connection
/// accept a register without a key afterwards, and does a new connection? (The
/// prompt may appear: reject it.)
#[tokio::test]
#[ignore]
async fn capture_register_with_invalid_key() {
    let ip = tv_ip();
    let mut ws = open(&ip).await;

    println!("1) register with an invalid key:");
    let keyed = LG_HANDSHAKE_PAIRED_V3.replace("#CLIENTKEY#", "0000invalid0000key");
    ws.send(Message::text(keyed)).await.unwrap();
    let open_after = print_frames(&mut ws, Duration::from_secs(3)).await;

    if open_after {
        println!("2) register without a key on the same connection:");
        ws.send(Message::text(LG_HANDSHAKE_NOTPAIRED_V3))
            .await
            .unwrap();
        print_frames(&mut ws, Duration::from_secs(5)).await;
    }
    let _ = ws.close(None).await;

    println!("3) register without a key on a new connection (reject the prompt):");
    let mut ws = open(&ip).await;
    ws.send(Message::text(LG_HANDSHAKE_NOTPAIRED_V3))
        .await
        .unwrap();
    print_frames(&mut ws, Duration::from_secs(20)).await;
    let _ = ws.close(None).await;
}

/// Send only a register with a wrong key and wait 60 s without sending anything else.
/// Watch the TV: does a prompt appear? If you accept it, the TV should send
/// "registered" with a new client-key (printed here; it's a real key, don't commit it).
#[tokio::test]
#[ignore]
async fn capture_invalid_key_and_wait() {
    let ip = tv_ip();
    let mut ws = open(&ip).await;
    println!("register with an invalid key, then wait 60 s (watch the TV):");
    let keyed = LG_HANDSHAKE_PAIRED_V3.replace("#CLIENTKEY#", "0000invalid0000key");
    ws.send(Message::text(keyed)).await.unwrap();
    print_frames(&mut ws, Duration::from_secs(60)).await;
    let _ = ws.close(None).await;
}

/// Replace every MAC-looking string ("xx:xx:xx:xx:xx:xx" or with '-') in `value`, so
/// the printout can be pasted into a fixture without real MACs.
fn mask_macs(value: &mut serde_json::Value) {
    use serde_json::Value;
    match value {
        Value::String(text) => {
            let bytes = text.as_bytes();
            let looks_like_mac = bytes.len() == 17
                && bytes.iter().enumerate().all(|(i, b)| {
                    if i % 3 == 2 {
                        *b == b':' || *b == b'-'
                    } else {
                        b.is_ascii_hexdigit()
                    }
                });
            if looks_like_mac {
                *text = "aa:bb:cc:dd:ee:ff".to_string();
            }
        }
        Value::Array(items) => items.iter_mut().for_each(mask_macs),
        Value::Object(map) => map.values_mut().for_each(mask_macs),
        _ => {}
    }
}

/// M4: what does `connectionmanager/getinfo` return with the V3 permissions?
/// Needs the paired key in `LGTV_KEY` (MACs are masked in the printout).
#[tokio::test]
#[ignore]
async fn capture_getinfo() {
    use lgtv_core::pairing::{Registration, register};
    use lgtv_core::ssap::{SsapClient, Timeouts};
    let ip = tv_ip();
    let key = std::env::var("LGTV_KEY").expect("set LGTV_KEY to the paired key");
    let mut client = SsapClient::connect(&ip, 3001, true, Timeouts::default())
        .await
        .unwrap();
    let registration = register(&mut client, &key).await.unwrap();
    assert!(
        matches!(registration, Registration::KeyAccepted),
        "the key was not accepted"
    );
    for uri in [
        "ssap://com.webos.service.connectionmanager/getinfo",
        "ssap://com.webos.service.connectionmanager/getStatus",
    ] {
        println!("{uri}:");
        let request = serde_json::json!({"type": "request", "uri": uri});
        match client.request(request).await {
            Ok(mut reply) => {
                // Optional: LGTV_COMPARE=<12 hex digits> prints which MAC (if any)
                // equals it, without printing the MACs themselves.
                if let Ok(compare) = std::env::var("LGTV_COMPARE") {
                    for field in ["wiredInfo", "wifiInfo", "p2pInfo"] {
                        let mac = reply["payload"][field]["macAddress"]
                            .as_str()
                            .unwrap_or_default()
                            .replace([':', '-'], "");
                        println!(
                            "  {field} equals LGTV_COMPARE: {}",
                            mac.eq_ignore_ascii_case(&compare)
                        );
                    }
                }
                mask_macs(&mut reply);
                println!("  TV: {reply}");
            }
            Err(error) => println!("  error: {error}"),
        }
    }
    client.close().await;
}

/// M4: SSDP search for the webOS second-screen service, sent from the adapter that
/// reaches the TV; prints every answer within 5 s, then fetches the TV's LOCATION URL
/// with a plain HTTP GET and prints the reply.
#[test]
#[ignore]
fn capture_ssdp_and_description() {
    use std::io::{Read, Write};
    use std::net::{TcpStream as StdTcp, UdpSocket};
    let ip = tv_ip();
    let local = lgtv_core::wol::local_address_towards(&ip).expect("no route to the TV");
    let socket = UdpSocket::bind((local, 0)).unwrap();
    socket.set_multicast_ttl_v4(2).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_millis(500)))
        .unwrap();
    let search = "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: urn:lge-com:service:webos-second-screen:1\r\n\r\n";
    for _ in 0..2 {
        socket
            .send_to(search.as_bytes(), "239.255.255.250:1900")
            .unwrap();
    }
    println!("M-SEARCH sent from {local}; answers within 5 s:");
    let end = std::time::Instant::now() + Duration::from_secs(5);
    let mut location = None;
    let mut buffer = [0u8; 4096];
    while std::time::Instant::now() < end {
        let Ok((size, from)) = socket.recv_from(&mut buffer) else {
            continue;
        };
        let text = String::from_utf8_lossy(&buffer[..size]).to_string();
        println!("--- from {from} ({size} bytes):\n{text}");
        if from.ip().to_string() == ip {
            for line in text.lines() {
                if let Some((name, value)) = line.split_once(':')
                    && name.eq_ignore_ascii_case("location")
                {
                    location = Some(value.trim().to_string());
                }
            }
        }
    }
    let Some(location) = location else {
        println!("no answer from {ip}");
        return;
    };
    // http://host:port/path
    let rest = location.strip_prefix("http://").expect("not an http URL");
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let path = if path.is_empty() { "/" } else { path };
    println!("=== GET {location}");
    let mut tcp = StdTcp::connect(host).unwrap();
    tcp.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    write!(
        tcp,
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut reply = Vec::new();
    let _ = tcp.read_to_end(&mut reply);
    println!("{}", String::from_utf8_lossy(&reply));
}

/// M4: find one TV by IP (multicast search ending at its first answer), as
/// -add_device does for the name. (A unicast M-SEARCH to the TV's IP got no answer
/// on a real TV, also with the multicast HOST header; checked 2026-12-11.)
#[tokio::test]
#[ignore]
async fn capture_scan_one() {
    use lgtv_core::discovery::{SCAN_ONE_TIME, scan_one};
    let ip = tv_ip().parse().expect("LGTV_IP is not an IPv4 address");
    let started = std::time::Instant::now();
    let found = scan_one(ip, SCAN_ONE_TIME).await;
    println!("after {:?}: {found:?}", started.elapsed());
}

/// M5: connect over TLS and register with `LGTV_KEY` (no prompt). `None` if the TV
/// doesn't answer or doesn't accept the key.
async fn paired_client(ip: &str, connect: Duration) -> Option<lgtv_core::ssap::SsapClient> {
    use lgtv_core::pairing::{Registration, register};
    use lgtv_core::ssap::{SsapClient, Timeouts};
    let key = std::env::var("LGTV_KEY").expect("set LGTV_KEY to the paired key");
    let timeouts = Timeouts {
        connect,
        tls: connect,
        ..Timeouts::default()
    };
    let mut client = SsapClient::connect(ip, 3001, true, timeouts).await.ok()?;
    match register(&mut client, &key).await {
        Ok(Registration::KeyAccepted) => Some(client),
        other => {
            println!("  register: {other:?}");
            None
        }
    }
}

/// M5: send one request and print the reply (with the time since `start`).
async fn show(
    client: &mut lgtv_core::ssap::SsapClient,
    start: std::time::Instant,
    label: &str,
    uri: &str,
) -> Option<serde_json::Value> {
    let request = serde_json::json!({"type": "request", "uri": format!("ssap://{uri}")});
    let at = start.elapsed().as_secs_f32();
    match client.request(request).await {
        Ok(reply) => {
            println!("{at:6.1}s {label}: {reply}");
            Some(reply)
        }
        Err(error) => {
            println!("{at:6.1}s {label}: error: {error}");
            None
        }
    }
}

const GET_POWER_STATE: &str = "com.webos.service.tvpower/power/getPowerState";
const SCREEN_ON: &str = "com.webos.service.tvpower/power/turnOnScreen";
const SCREEN_OFF: &str = "com.webos.service.tvpower/power/turnOffScreen";
const POWER_TOGGLE: &str = "system/turnOff";

/// M5: screen-off and screen-on replies, including the "already in that state" ones.
/// Blanks the screen for about 5 s. Needs `LGTV_KEY`; the TV must be on.
#[tokio::test]
#[ignore]
async fn capture_screen_off_on() {
    let ip = tv_ip();
    let start = std::time::Instant::now();
    let mut client = paired_client(&ip, Duration::from_secs(3))
        .await
        .expect("TV on and key accepted");
    show(&mut client, start, "getPowerState", GET_POWER_STATE).await;
    show(&mut client, start, "turnOnScreen (screen on)", SCREEN_ON).await;
    show(&mut client, start, "turnOffScreen", SCREEN_OFF).await;
    show(&mut client, start, "getPowerState", GET_POWER_STATE).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    show(&mut client, start, "getPowerState", GET_POWER_STATE).await;
    show(&mut client, start, "turnOffScreen (screen off)", SCREEN_OFF).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    show(&mut client, start, "turnOnScreen", SCREEN_ON).await;
    show(&mut client, start, "getPowerState", GET_POWER_STATE).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    show(&mut client, start, "getPowerState", GET_POWER_STATE).await;
    client.close().await;
}

/// Poll getPowerState every 500 ms for `duration`, reconnecting when the connection
/// is lost; print each reply that differs from the previous one (and connection
/// changes). Returns the last state seen.
async fn watch(ip: &str, start: std::time::Instant, duration: Duration) -> Option<String> {
    let end = tokio::time::Instant::now() + duration;
    let mut client = None;
    let mut last = String::new();
    let mut state = None;
    while tokio::time::Instant::now() < end {
        if client.is_none() {
            client = paired_client(ip, Duration::from_secs(1)).await;
            let text = if client.is_some() {
                "connected"
            } else {
                "no connection"
            };
            if text != last {
                println!("{:6.1}s {text}", start.elapsed().as_secs_f32());
                last = text.to_string();
            }
        }
        if let Some(connected) = client.as_mut() {
            let request =
                serde_json::json!({"type": "request", "uri": format!("ssap://{GET_POWER_STATE}")});
            match connected.request(request).await {
                Ok(mut reply) => {
                    reply.as_object_mut().map(|r| r.remove("id"));
                    let text = reply.to_string();
                    if text != last {
                        println!(
                            "{:6.1}s getPowerState: {text}",
                            start.elapsed().as_secs_f32()
                        );
                        last = text;
                    }
                    state = reply["payload"]["state"].as_str().map(String::from);
                }
                Err(error) => {
                    println!(
                        "{:6.1}s connection lost: {error}",
                        start.elapsed().as_secs_f32()
                    );
                    last = "connection lost".into();
                    client = None;
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    state
}

/// M5: the power toggle from "Active" (off) and from "Active Standby" (on), with the
/// states in between. TURNS THE TV OFF AND BACK ON. Needs `LGTV_KEY`; the TV on.
#[tokio::test]
#[ignore]
async fn capture_power_toggle() {
    let ip = tv_ip();
    let start = std::time::Instant::now();
    let mut client = paired_client(&ip, Duration::from_secs(3))
        .await
        .expect("TV on and key accepted");
    show(&mut client, start, "getPowerState", GET_POWER_STATE).await;
    show(&mut client, start, "turnOff (on → off)", POWER_TOGGLE).await;
    client.close().await;
    let state = watch(&ip, start, Duration::from_secs(25)).await;
    println!("state before toggling back: {state:?}");

    match paired_client(&ip, Duration::from_secs(3)).await {
        Some(mut client) => {
            show(&mut client, start, "getPowerState", GET_POWER_STATE).await;
            show(&mut client, start, "turnOff (standby → on)", POWER_TOGGLE).await;
            client.close().await;
        }
        None => println!("no connection in standby: turn the TV on with the remote"),
    }
    watch(&ip, start, Duration::from_secs(25)).await;
}

/// M7: the createAlert and closeAlert replies of a luna call, without changing
/// anything: sets the picture backlight to the value it already has. Also tries a
/// closeAlert for an alert that doesn't exist (the error case).
#[tokio::test]
#[ignore]
async fn capture_luna_alert() {
    use lgtv_core::lg_api::{JSON_LUNA_CLOSE_ALERT, LG_LUNA_SET_SYSTEM_SETT};
    use lgtv_core::session::{alert_number, luna_message};
    use serde_json::json;
    let ip = tv_ip();
    let mut client = paired_client(&ip, Duration::from_secs(3))
        .await
        .expect("TV is on and accepts LGTV_KEY");
    let get = json!({"type": "request", "uri": "ssap://settings/getSystemSettings",
                     "payload": {"category": "picture", "keys": ["backlight"]}});
    let reply = client.request(get).await.unwrap();
    println!("getSystemSettings: {reply}");
    let backlight = reply["payload"]["settings"]["backlight"].clone();
    assert!(!backlight.is_null(), "backlight not reported");

    let params = json!({"category": "picture", "settings": {"backlight": backlight}});
    let create = client
        .request(luna_message(LG_LUNA_SET_SYSTEM_SETT, &params))
        .await
        .unwrap();
    println!("createAlert: {create}");
    let number = alert_number(create["payload"]["alertId"].as_str().unwrap()).unwrap();
    let close: serde_json::Value =
        serde_json::from_str(&JSON_LUNA_CLOSE_ALERT.replace("#ARG#", number)).unwrap();
    println!(
        "closeAlert: {}",
        client.request(close.clone()).await.unwrap()
    );
    // the same alert again: it no longer exists
    println!("closeAlert again: {}", client.request(close).await.unwrap());
    client.close().await;
}

/// M7: which setting keys `getSystemSettings` can read (full replies), to check luna
/// commands by reading the setting back. Read-only.
#[tokio::test]
#[ignore]
async fn capture_setting_reads() {
    use serde_json::json;
    let ip = tv_ip();
    let mut client = paired_client(&ip, Duration::from_secs(3))
        .await
        .expect("TV is on and accepts LGTV_KEY");
    let reads = [
        json!({"category": "picture", "keys": ["pictureMode"]}),
        json!({"keys": ["pictureMode"]}),
        json!({"category": "picture", "keys": ["backlight", "contrast"]}),
        json!({"category": "other", "keys": ["gameMode"]}),
        json!({"category": "other", "keys": ["uhdDeepColor"]}),
        json!({"category": "other", "keys": ["uhdDeepColorHDMI1"]}),
    ];
    for payload in reads {
        let request = json!({"type": "request", "uri": "ssap://settings/getSystemSettings",
                             "payload": payload});
        match client.request(request).await {
            Ok(reply) => println!("{payload}\n  -> {reply}"),
            Err(error) => println!("{payload}\n  -> error: {error}"),
        }
    }
    client.close().await;
}

/// M8: the reply to `getPointerInputSocket` (read-only: no button is pressed).
#[tokio::test]
#[ignore]
async fn capture_pointer_socket() {
    use serde_json::json;
    let ip = tv_ip();
    let mut client = paired_client(&ip, Duration::from_secs(3))
        .await
        .expect("TV is on and accepts LGTV_KEY");
    let request = json!({"type": "request",
                         "uri": "ssap://com.webos.service.networkinput/getPointerInputSocket"});
    println!(
        "getPointerInputSocket: {}",
        client.request(request).await.unwrap()
    );
    client.close().await;
}
