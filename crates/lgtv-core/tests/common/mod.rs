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
}

impl MockTv {
    /// Start a mock TV on a free loopback port. It accepts one connection and calls
    /// `script` for every JSON frame the client sends.
    pub async fn start<F>(tls: bool, script: F) -> MockTv
    where
        F: FnMut(&Value) -> Vec<Step> + Send + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let received = Arc::new(Mutex::new(Vec::new()));
        let user_agent = Arc::new(Mutex::new(None));
        let (received2, user_agent2) = (received.clone(), user_agent.clone());
        tokio::spawn(async move {
            let (tcp, _) = listener.accept().await.unwrap();
            if tls {
                let acceptor = TlsAcceptor::from(test_tls_config());
                let Ok(stream) = acceptor.accept(tcp).await else {
                    return;
                };
                serve(stream, script, received2, user_agent2).await;
            } else {
                serve(tcp, script, received2, user_agent2).await;
            }
        });
        MockTv {
            port,
            tls,
            received,
            user_agent,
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

async fn serve<S, F>(
    stream: S,
    mut script: F,
    received: Arc<Mutex<Vec<Value>>>,
    user_agent: Arc<Mutex<Option<String>>>,
) where
    S: AsyncRead + AsyncWrite + Unpin,
    F: FnMut(&Value) -> Vec<Step>,
{
    let record_agent = |request: &Request, response: Response| {
        let agent = request.headers().get("user-agent");
        *user_agent.lock().unwrap() = agent.and_then(|v| v.to_str().ok()).map(String::from);
        Ok(response)
    };
    let Ok(mut ws) = tokio_tungstenite::accept_hdr_async(stream, record_agent).await else {
        return;
    };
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
