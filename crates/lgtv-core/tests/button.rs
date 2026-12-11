//! M8 button presses on one connection, against the mock TV: ask for the pointer
//! socket (reply captured from a real TV, `fixtures/README.md`, M8), open it on the
//! `/resources…` path, write the button frame.

mod common;

use common::{MockTv, Step, reply};
use lgtv_core::button::{self, ButtonResult, PressError};
use lgtv_core::ssap::{SsapError, Timeouts};
use serde_json::{Value, json};
use std::time::Duration;

const POINTER_SOCKET: &str = include_str!("fixtures/pointer_socket.json");
const ERROR: &str = include_str!("fixtures/screen_off_not_active.json");
const GET_POINTER_SOCKET: &str = "ssap://com.webos.service.networkinput/getPointerInputSocket";

/// A mock TV answering getPointerInputSocket with `answer`.
async fn tv(answer: Value) -> MockTv {
    MockTv::start(false, move |frame: &Value| match frame["uri"].as_str() {
        Some(GET_POINTER_SOCKET) => {
            let mut answer = answer.clone();
            answer["id"] = frame["id"].clone();
            vec![Step::Send(answer)]
        }
        _ => vec![Step::Close],
    })
    .await
}

fn fixture(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

async fn press(tv: &MockTv, button: &str) -> Result<ButtonResult, PressError> {
    let mut client = tv.connect(Timeouts::default()).await;
    let result = button::press_on(&mut client, button).await;
    client.close().await;
    result
}

/// The pointer socket gets the frame after the client closed it; wait a little.
async fn pointer_frames(tv: &MockTv) -> Vec<String> {
    for _ in 0..50 {
        let frames = tv.pointer_received.lock().unwrap().clone();
        if !frames.is_empty() {
            return frames;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    Vec::new()
}

#[tokio::test]
async fn presses_the_button_on_the_pointer_socket() {
    let tv = tv(fixture(POINTER_SOCKET)).await;
    assert_eq!(press(&tv, "HOME").await.unwrap(), ButtonResult::Pressed);
    assert_eq!(pointer_frames(&tv).await, ["type:button\nname:HOME\n\n"]);
    // the path from "/resources" on, opened on the same host and port
    assert_eq!(
        tv.pointer_path.lock().unwrap().as_deref(),
        Some("/resources/0123456789abcdef0123456789abcdef01234567/netinput.pointer.sock")
    );
}

#[tokio::test]
async fn presses_over_tls_too() {
    let tv = MockTv::start(true, move |frame: &Value| {
        vec![reply(POINTER_SOCKET, frame)]
    })
    .await;
    assert_eq!(press(&tv, "INFO").await.unwrap(), ButtonResult::Pressed);
    assert_eq!(pointer_frames(&tv).await, ["type:button\nname:INFO\n\n"]);
}

/// Replies that aren't a successful response with a socketPath: as C++, "Invalid
/// response from device." (also for an error reply); nothing is pressed.
#[tokio::test]
async fn invalid_responses() {
    let no_path = json!({"type": "response", "payload": {"returnValue": true}});
    let refused = json!({"type": "response",
                         "payload": {"returnValue": false, "socketPath": "/resources/x"}});
    for answer in [fixture(ERROR), no_path, refused] {
        let tv = tv(answer.clone()).await;
        assert_eq!(
            press(&tv, "HOME").await.unwrap(),
            ButtonResult::InvalidResponse,
            "{answer}"
        );
        assert!(tv.pointer_path.lock().unwrap().is_none());
    }
}

#[tokio::test]
async fn path_without_resources() {
    let answer = json!({"type": "response",
                        "payload": {"returnValue": true, "socketPath": "wss://1.2.3.4:3001/x"}});
    let tv = tv(answer).await;
    assert_eq!(
        press(&tv, "HOME").await.unwrap(),
        ButtonResult::InvalidResourcePath
    );
}

/// No reply to getPointerInputSocket: failed before sending, so it may be retried.
#[tokio::test]
async fn no_reply_is_before_sending() {
    let tv = MockTv::start(false, |_: &Value| vec![Step::Wait(Duration::from_secs(5))]).await;
    let timeouts = Timeouts {
        reply: Duration::from_millis(100),
        ..Timeouts::default()
    };
    let mut client = tv.connect(timeouts).await;
    let result = button::press_on(&mut client, "HOME").await;
    assert!(
        matches!(
            result,
            Err(PressError::BeforeSending(SsapError::ReplyTimeout))
        ),
        "{result:?}"
    );
}
