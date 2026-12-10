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
