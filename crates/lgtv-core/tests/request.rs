//! M6 plain requests on one connection, against the mock TV. The replies are
//! fixtures captured from a real TV (`fixtures/README.md`, M5): how a reply is
//! printed doesn't depend on the request.

mod common;

use common::{MockTv, Step, reply};
use lgtv_core::command::{Command, parse_command};
use lgtv_core::session;
use lgtv_core::ssap::{SsapError, Timeouts};
use serde_json::{Value, json};
use std::time::Duration;

const RESPONSE: &str = include_str!("fixtures/screen_off_done.json");
const ERROR: &str = include_str!("fixtures/screen_off_not_active.json");

/// The request message the CLI sends for this command line.
fn message(words: &[&str]) -> Value {
    let words: Vec<String> = words.iter().map(|w| w.to_string()).collect();
    match parse_command(&words).unwrap().command {
        Command::Request { uri, payload } => session::request_message(&uri, payload.as_ref()),
        other => panic!("not a plain request: {other:?}"),
    }
}

/// Send `words` as a request to a mock TV that answers with `fixture`; returns the
/// reply frame and the request as the TV received it.
async fn send(words: &[&str], fixture: &'static str) -> (Value, Value) {
    let tv = MockTv::start(false, move |frame: &Value| vec![reply(fixture, frame)]).await;
    let mut client = tv.connect(Timeouts::default()).await;
    let frame = session::request_on(&mut client, &message(words))
        .await
        .unwrap();
    let received = tv.received().pop().unwrap();
    (frame, received)
}

/// The received request without its `id` (the client numbers its requests).
fn without_id(mut frame: Value) -> Value {
    frame.as_object_mut().unwrap().remove("id");
    frame
}

#[tokio::test]
async fn sends_the_request_and_returns_the_reply() {
    let (frame, received) = send(&["-volume", "150"], RESPONSE).await;
    assert_eq!(
        without_id(received),
        json!({"type": "request", "uri": "ssap://audio/setVolume", "payload": {"volume": 100}})
    );
    assert_eq!(frame["type"], "response");
    assert_eq!(frame["payload"]["returnValue"], true);
}

#[tokio::test]
async fn error_replies_are_returned_as_they_are() {
    let (frame, _) = send(&["-close_app", "com.webos.app.screensaver"], ERROR).await;
    assert_eq!(frame["type"], "error");
    assert_eq!(frame["error"], "500 Application error");
}

/// The exact messages, as C++ `CreateRequestJson()` builds them (apart from `id`).
#[tokio::test]
async fn request_messages() {
    let cases: &[(&[&str], Value)] = &[
        (
            &["-mute"],
            json!({"type": "request", "uri": "ssap://audio/setMute", "payload": {"mute": "true"}}),
        ),
        // no payload key at all
        (
            &["-unmute"],
            json!({"type": "request", "uri": "ssap://audio/setMute"}),
        ),
        (
            &["-request", "system/getSystemInfo"],
            json!({"type": "request", "uri": "ssap://system/getSystemInfo"}),
        ),
        (
            &["-request_with_param", "audio/setVolume", r#"{"volume":5}"#],
            json!({"type": "request", "uri": "ssap://audio/setVolume", "payload": {"volume": 5}}),
        ),
        (
            &["-start_app", "com.webos.app.screensaver"],
            json!({"type": "request", "uri": "ssap://system.launcher/launch",
                   "payload": {"id": "com.webos.app.screensaver"}}),
        ),
        (
            &["-sethdmi2"],
            json!({"type": "request", "uri": "ssap://system.launcher/launch",
                   "payload": {"id": "com.webos.app.hdmi2"}}),
        ),
        (
            &["-get_system_settings", "picture", r#"["backlight"]"#],
            json!({"type": "request", "uri": "ssap://settings/getSystemSettings",
                   "payload": {"category": "picture", "keys": ["backlight"]}}),
        ),
    ];
    for (words, expected) in cases {
        let (_, received) = send(words, RESPONSE).await;
        assert_eq!(&without_id(received), expected, "{words:?}");
    }
}

/// No reply within the reply timeout: an error with the reason, not "off".
#[tokio::test]
async fn no_reply() {
    let tv = MockTv::start(false, |_: &Value| vec![Step::Wait(Duration::from_secs(5))]).await;
    let timeouts = Timeouts {
        reply: Duration::from_millis(100),
        ..Timeouts::default()
    };
    let mut client = tv.connect(timeouts).await;
    let result = session::request_on(&mut client, &message(&["-mute"])).await;
    assert!(matches!(result, Err(SsapError::ReplyTimeout)), "{result:?}");
}
