//! A mock TV for tests: a local WebSocket server (plain or TLS with a certificate
//! generated at test time) that answers each frame the client sends according to a
//! script. No real TV or network is needed (loopback only).

#![allow(dead_code)] // each test file uses a different part of this module

use futures_util::{SinkExt, StreamExt};
use lgtv_core::ssap::{SsapClient, Timeouts};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};

/// What the mock TV does in reply to one client frame.
pub enum Step {
    /// Send this frame.
    Send(Value),
    /// Send raw text (e.g. invalid JSON).
    SendText(String),
    /// Wait before the next step.
    Wait(Duration),
    /// Close the connection.
    Close,
}

/// A fixture from `tests/fixtures/`, with `"id"` set to the id of `request`.
pub fn reply(fixture: &str, request: &Value) -> Step {
    let mut frame: Value = serde_json::from_str(fixture).expect("fixture is valid JSON");
    frame["id"] = request["id"].clone();
    Step::Send(frame)
}

pub struct MockTv {
    pub port: u16,
    pub tls: bool,
    /// Every frame the client sent, in order.
    pub received: Arc<Mutex<Vec<Value>>>,
    /// The User-Agent of the WebSocket upgrade request.
    pub user_agent: Arc<Mutex<Option<String>>>,
    /// The path of the pointer-socket connection (a `/resources…` path), if any.
    pub pointer_path: Arc<Mutex<Option<String>>>,
    /// The text frames received on the pointer socket.
    pub pointer_received: Arc<Mutex<Vec<String>>>,
}

impl MockTv {
    /// Start a mock TV on a free loopback port. The first connection on any path but
    /// `/resources…` gets `script`, called for every JSON frame the client sends;
    /// later ones are closed. Connections on a `/resources…` path are the pointer
    /// socket (`-button`): their text frames are recorded.
    pub async fn start<F>(tls: bool, script: F) -> MockTv
    where
        F: FnMut(&Value) -> Vec<Step> + Send + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let tv = MockTv {
            port,
            tls,
            received: Arc::default(),
            user_agent: Arc::default(),
            pointer_path: Arc::default(),
            pointer_received: Arc::default(),
        };
        let shared = tv.shared();
        tokio::spawn(async move {
            let mut script = Some(script);
            while let Ok((tcp, _)) = listener.accept().await {
                let stream: Box<dyn Io> = if tls {
                    let acceptor = TlsAcceptor::from(test_tls_config());
                    let Ok(stream) = acceptor.accept(tcp).await else {
                        continue;
                    };
                    Box::new(stream)
                } else {
                    Box::new(tcp)
                };
                let Some((ws, path, agent)) = upgrade(stream).await else {
                    continue;
                };
                if path.starts_with("/resources") {
                    *shared.pointer_path.lock().unwrap() = Some(path);
                    tokio::spawn(collect_pointer(ws, shared.pointer_received.clone()));
                } else if let Some(script) = script.take() {
                    *shared.user_agent.lock().unwrap() = agent;
                    // its own task, so the pointer socket can be accepted meanwhile
                    tokio::spawn(serve(ws, script, shared.received.clone()));
                }
            }
        });
        tv
    }

    /// Copies of the shared records, for the server task.
    fn shared(&self) -> MockTv {
        MockTv {
            port: self.port,
            tls: self.tls,
            received: self.received.clone(),
            user_agent: self.user_agent.clone(),
            pointer_path: self.pointer_path.clone(),
            pointer_received: self.pointer_received.clone(),
        }
    }

    pub async fn connect(&self, timeouts: Timeouts) -> SsapClient {
        SsapClient::connect("127.0.0.1", self.port, self.tls, timeouts)
            .await
            .expect("connect to mock TV")
    }

    pub fn received(&self) -> Vec<Value> {
        self.received.lock().unwrap().clone()
    }
}

/// TLS settings with a fresh self-signed certificate.
fn test_tls_config() -> Arc<rustls::ServerConfig> {
    let certified = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
    let certificate: CertificateDer<'static> = certified.cert.der().clone();
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(
        certified.signing_key.serialize_der(),
    ));
    lgtv_core::tls::test_server_config(certificate, key)
}

/// Either a plain TCP stream or a TLS stream.
trait Io: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Io for T {}
type Ws = WebSocketStream<Box<dyn Io>>;

/// The WebSocket upgrade; returns the connection, the request path and the
/// User-Agent.
async fn upgrade(stream: Box<dyn Io>) -> Option<(Ws, String, Option<String>)> {
    let seen = Arc::new(Mutex::new((String::new(), None)));
    let seen2 = seen.clone();
    let record = move |request: &Request, response: Response| {
        let agent = request.headers().get("user-agent");
        let agent = agent.and_then(|v| v.to_str().ok()).map(String::from);
        *seen2.lock().unwrap() = (request.uri().path().to_string(), agent);
        Ok(response)
    };
    let ws = tokio_tungstenite::accept_hdr_async(stream, record)
        .await
        .ok()?;
    let (path, agent) = seen.lock().unwrap().clone();
    Some((ws, path, agent))
}

/// Record the text frames sent on the pointer socket until it closes.
async fn collect_pointer(mut ws: Ws, received: Arc<Mutex<Vec<String>>>) {
    while let Some(Ok(message)) = ws.next().await {
        if let Message::Text(text) = message {
            received.lock().unwrap().push(text.as_str().to_string());
        }
    }
}

async fn serve<F>(mut ws: Ws, mut script: F, received: Arc<Mutex<Vec<Value>>>)
where
    F: FnMut(&Value) -> Vec<Step>,
{
    while let Some(Ok(message)) = ws.next().await {
        let Message::Text(text) = message else {
            continue;
        };
        let frame: Value = serde_json::from_str(text.as_str()).unwrap();
        received.lock().unwrap().push(frame.clone());
        for step in script(&frame) {
            match step {
                Step::Send(value) => {
                    let _ = ws.send(Message::text(value.to_string())).await;
                }
                Step::SendText(text) => {
                    let _ = ws.send(Message::text(text)).await;
                }
                Step::Wait(duration) => tokio::time::sleep(duration).await,
                Step::Close => {
                    let _ = ws.close(None).await;
                    return;
                }
            }
        }
    }
}
