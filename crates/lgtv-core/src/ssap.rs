//! The SSAP client: a WebSocket connection to a TV, with replies matched to their
//! requests by message `id` (CLAUDE.md improvement 1).
//!
//! How it works, in C++ terms: one background task (like a reader thread) owns the
//! receiving half of the connection. Each request registers its `id` in a shared map
//! `id → channel` (like a `std::map<std::string, std::promise>`), sends, and waits on
//! its channel with a timeout. The reader parses every incoming frame and forwards it
//! to the channel registered for its `id`; frames with an unknown `id` are dropped, so
//! unsolicited messages can't be mistaken for replies.

use crate::config::Device;
use crate::power::{PORT, PORT_SSL};
use crate::tls;
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use std::collections::HashMap;
use std::fmt;
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::http::header::USER_AGENT;
use tokio_tungstenite::tungstenite::{self, Message};
use tokio_tungstenite::{WebSocketStream, client_async};

/// How long each step may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeouts {
    /// TCP connect.
    pub connect: Duration,
    /// TLS handshake.
    pub tls: Duration,
    /// Each reply to a request (also the WebSocket upgrade and the first answer to
    /// the register message).
    pub reply: Duration,
    /// The user accepting the pairing prompt on the TV.
    pub pairing_prompt: Duration,
}

impl Default for Timeouts {
    /// Port of: web_os_client.cpp TIMER_ASYNC_TIMEOUT (3 s connect and TLS); reply
    /// 5 s and prompt 60 s per plan.md (Q2, decided 2026-12-11).
    // PORT-NOTE: the C++ CLI has no timeouts at all, and the C++ service waits for the
    // pairing prompt without limit and uses Boost's suggested WebSocket timeouts (30 s
    // upgrade). Here a stuck TV gives an error after 5 s (60 s for the prompt).
    fn default() -> Self {
        Timeouts {
            connect: Duration::from_secs(3),
            tls: Duration::from_secs(3),
            reply: Duration::from_secs(5),
            pairing_prompt: Duration::from_secs(60),
        }
    }
}

/// Why talking to the TV failed. The `Display` texts end up in the CLI's
/// `{"error": …}` output (plan.md section 3: Rust error texts, PORT-NOTE).
#[derive(Debug)]
pub enum SsapError {
    Connect(io::Error),
    ConnectTimeout,
    Tls(io::Error),
    TlsTimeout,
    WebSocket(tungstenite::Error),
    /// No reply within [`Timeouts::reply`].
    ReplyTimeout,
    /// The TV closed the connection, or it broke.
    Closed,
    /// The TV sent something that isn't JSON.
    InvalidJson(String),
}

// `Display` is what `{}` / `.to_string()` print, like an `operator<<` overload.
impl fmt::Display for SsapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SsapError::Connect(error) => write!(f, "Could not connect to the device: {error}"),
            SsapError::ConnectTimeout => write!(f, "Could not connect to the device: timed out."),
            SsapError::Tls(error) => write!(f, "TLS handshake with the device failed: {error}"),
            SsapError::TlsTimeout => write!(f, "TLS handshake with the device failed: timed out."),
            SsapError::WebSocket(error) => write!(f, "WebSocket error: {error}"),
            SsapError::ReplyTimeout => write!(f, "No response from the device."),
            SsapError::Closed => write!(f, "The device closed the connection."),
            SsapError::InvalidJson(error) => {
                write!(f, "Invalid JSON received from the device: {error}")
            }
        }
    }
}

impl std::error::Error for SsapError {}

/// `User-Agent` of the WebSocket upgrade request (plan.md Q4, decided 2026-12-11).
// PORT-NOTE: C++ sends "Boost.Beast/<n> websocket-client-LGTVsvc" (CLI) or
// "… websocket-client-async[-ssl]" (service).
pub fn user_agent() -> String {
    format!("LGTVCompanion/{}", crate::APP_VERSION)
}

/// Either a plain TCP stream or a TLS stream, behind one type. (`dyn Io` is like a
/// pointer to an abstract base class; the blanket `impl` makes every type that can
/// read and write an `Io`.)
trait Io: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Io for T {}
type Ws = WebSocketStream<Box<dyn Io>>;

/// What the reader task forwards to a waiting request.
#[derive(Debug)]
pub(crate) enum Incoming {
    Frame(Value),
    /// A frame that wasn't JSON; it can't be matched to a request, so every waiting
    /// request gets it (C++ aborts the current work).
    InvalidJson(String),
}

type Routes = Arc<Mutex<HashMap<String, mpsc::UnboundedSender<Incoming>>>>;

/// A receiver for the frames carrying one `id`.
pub(crate) type Replies = mpsc::UnboundedReceiver<Incoming>;

/// An open connection to a TV.
pub struct SsapClient {
    sink: SplitSink<Ws, Message>,
    routes: Routes,
    reader: JoinHandle<()>,
    next_id: u64,
    timeouts: Timeouts,
    // Where the connection goes, for the pointer socket (`-button`).
    host: String,
    port: u16,
    use_tls: bool,
}

impl SsapClient {
    /// Connect to `device`: port 3001 with TLS, or 3000 without (`NewSockConnect`).
    pub async fn connect_device(device: &Device, timeouts: Timeouts) -> Result<Self, SsapError> {
        Self::connect_tv(&device.ip, device.ssl, timeouts).await
    }

    /// Connect to the TV at `host`: port 3001 with TLS if `ssl`, else 3000.
    pub async fn connect_tv(host: &str, ssl: bool, timeouts: Timeouts) -> Result<Self, SsapError> {
        let port = if ssl { PORT_SSL } else { PORT };
        Self::connect(host, port, ssl, timeouts).await
    }

    /// TCP connect, optional TLS, WebSocket upgrade to `ws(s)://host:port/`. The TV
    /// is not registered yet (see [`crate::pairing`]).
    ///
    /// Port of: web_os_client.cpp run(), onResolve(), onConnect(), onSSLhandshake(),
    /// onWinsockHandshake() (up to sending the handshake)
    pub async fn connect(
        host: &str,
        port: u16,
        use_tls: bool,
        timeouts: Timeouts,
    ) -> Result<Self, SsapError> {
        let ws = open_websocket(host, port, use_tls, "/", timeouts).await?;
        let (sink, stream) = ws.split();
        let routes: Routes = Arc::default();
        // `tokio::spawn` starts the reader as a separate task (like starting a thread
        // that runs `read_loop`); `move` gives it its own copy of the `Arc`.
        let reader = tokio::spawn(read_loop(stream, routes.clone()));
        Ok(SsapClient {
            sink,
            routes,
            reader,
            next_id: 0,
            timeouts,
            host: host.to_string(),
            port,
            use_tls,
        })
    }

    /// Open a second WebSocket to the same TV on `path` (the pointer input socket
    /// for `-button`), with the same host, port and TLS setting.
    ///
    /// Port of: LGTV Companion Console/Console.cpp SendButtonRequest() (second stream:
    /// connect to device.ip, SNI device.ip, Host header "ip:port", handshake on path)
    pub async fn open_pointer_socket(&self, path: &str) -> Result<PointerSocket, SsapError> {
        let ws = open_websocket(&self.host, self.port, self.use_tls, path, self.timeouts).await?;
        Ok(PointerSocket {
            ws,
            timeouts: self.timeouts,
        })
    }

    pub fn timeouts(&self) -> Timeouts {
        self.timeouts
    }

    /// Send a request and wait for its reply (one frame with the same `id`). The
    /// `id` in `message` is replaced by a new unique one.
    pub async fn request(&mut self, mut message: Value) -> Result<Value, SsapError> {
        self.next_id += 1;
        let id = format!("lgtvc_{}", self.next_id);
        message["id"] = Value::String(id.clone());
        let mut replies = self.route(&id);
        let result = match self.send_text(message.to_string()).await {
            Ok(()) => receive(&mut replies, self.timeouts.reply).await,
            Err(error) => Err(error),
        };
        self.unroute(&id);
        result
    }

    /// Start collecting the frames that carry `id`.
    pub(crate) fn route(&self, id: &str) -> Replies {
        let (sender, receiver) = mpsc::unbounded_channel();
        self.routes
            .lock()
            .expect("routes lock")
            .insert(id.to_string(), sender);
        receiver
    }

    pub(crate) fn unroute(&self, id: &str) {
        self.routes.lock().expect("routes lock").remove(id);
    }

    pub(crate) async fn send_text(&mut self, text: String) -> Result<(), SsapError> {
        self.sink
            .send(Message::text(text))
            .await
            .map_err(SsapError::WebSocket)
    }

    /// Close the connection normally (WebSocket close frame), as C++ does when done.
    /// Errors are ignored: the connection is going away anyway.
    pub async fn close(mut self) {
        let _ = timeout(self.timeouts.reply, self.sink.close()).await;
    }
}

impl Drop for SsapClient {
    // A destructor: stop the reader task when the client goes away.
    fn drop(&mut self) {
        self.reader.abort();
    }
}

/// TCP connect, optional TLS, WebSocket upgrade to `ws(s)://host:port<path>`.
async fn open_websocket(
    host: &str,
    port: u16,
    use_tls: bool,
    path: &str,
    timeouts: Timeouts,
) -> Result<Ws, SsapError> {
    // `?` returns the error to our caller (like an early `return` on failure);
    // `map_err` converts it into our error type first.
    let tcp = timeout(timeouts.connect, TcpStream::connect((host, port)))
        .await
        .map_err(|_| SsapError::ConnectTimeout)?
        .map_err(SsapError::Connect)?;
    let stream: Box<dyn Io> = if use_tls {
        let tls = timeout(timeouts.tls, tls::handshake(tcp, host))
            .await
            .map_err(|_| SsapError::TlsTimeout)?
            .map_err(SsapError::Tls)?;
        Box::new(tls)
    } else {
        Box::new(tcp)
    };

    // The Host header becomes "host:port", as in C++.
    let scheme = if use_tls { "wss" } else { "ws" };
    let mut request = format!("{scheme}://{host}:{port}{path}")
        .into_client_request()
        .map_err(SsapError::WebSocket)?;
    let agent = HeaderValue::from_str(&user_agent()).expect("ASCII user agent");
    request.headers_mut().insert(USER_AGENT, agent);
    let (ws, _response) = timeout(timeouts.reply, client_async(request, stream))
        .await
        .map_err(|_| SsapError::ReplyTimeout)?
        .map_err(SsapError::WebSocket)?;
    Ok(ws)
}

/// The TV's pointer input socket (a second WebSocket, used for `-button`). The TV
/// sends nothing on it; we only write.
pub struct PointerSocket {
    ws: Ws,
    timeouts: Timeouts,
}

impl PointerSocket {
    pub async fn send_text(&mut self, text: String) -> Result<(), SsapError> {
        self.ws
            .send(Message::text(text))
            .await
            .map_err(SsapError::WebSocket)
    }

    /// Close normally; errors are ignored (C++ closes right after the write).
    pub async fn close(mut self) {
        let _ = timeout(self.timeouts.reply, self.ws.close(None)).await;
    }
}

/// Wait up to `limit` for the next frame on `replies`.
pub(crate) async fn receive(replies: &mut Replies, limit: Duration) -> Result<Value, SsapError> {
    match timeout(limit, replies.recv()).await {
        Err(_) => Err(SsapError::ReplyTimeout),
        Ok(None) => Err(SsapError::Closed),
        Ok(Some(Incoming::Frame(value))) => Ok(value),
        Ok(Some(Incoming::InvalidJson(error))) => Err(SsapError::InvalidJson(error)),
    }
}

/// The `id` of an incoming frame as text; a numeric `id` is converted, as in C++.
///
/// Port of: web_os_client.cpp onRead() (reading `id`)
fn frame_id(frame: &Value) -> Option<String> {
    match &frame["id"] {
        Value::String(id) => Some(id.clone()),
        Value::Number(id) => Some(id.to_string()),
        _ => None,
    }
}

/// The reader task: forward every frame to the request waiting for its `id`.
async fn read_loop(mut stream: SplitStream<Ws>, routes: Routes) {
    while let Some(message) = stream.next().await {
        let text = match message {
            Ok(Message::Text(text)) => text,
            // Pings are answered by tungstenite itself; nothing else is expected.
            Ok(Message::Close(_)) | Err(_) => break,
            Ok(_) => continue,
        };
        let map = routes.lock().expect("routes lock");
        match serde_json::from_str::<Value>(text.as_str()) {
            Ok(frame) => {
                // Unknown or missing id: dropped (plan.md section 2).
                if let Some(sender) = frame_id(&frame).and_then(|id| map.get(&id)) {
                    let _ = sender.send(Incoming::Frame(frame));
                }
            }
            Err(error) => {
                for sender in map.values() {
                    let _ = sender.send(Incoming::InvalidJson(error.to_string()));
                }
            }
        }
    }
    // Dropping all senders wakes every waiting request with "closed".
    routes.lock().expect("routes lock").clear();
}
