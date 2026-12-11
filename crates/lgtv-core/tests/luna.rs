//! M7 luna calls (createAlert, then closeAlert) on one connection, against the mock
//! TV with replies captured from a real TV (`fixtures/README.md`, M7).

mod common;

use common::{MockTv, Step, reply};
use lgtv_core::command::{Command, parse_command};
use lgtv_core::session::{self, LunaResult};
use lgtv_core::ssap::{SsapError, Timeouts};
use serde_json::Value;
use std::time::Duration;

const CREATED: &str = include_str!("fixtures/luna_alert_created.json");
const CLOSED: &str = include_str!("fixtures/luna_alert_closed.json");
const CLOSE_REFUSED: &str = include_str!("fixtures/luna_close_refused.json");
const REFUSED: &str = include_str!("fixtures/screen_off_not_active.json");

const CREATE_ALERT: &str = "ssap://system.notifications/createAlert";
const CLOSE_ALERT: &str = "ssap://system.notifications/closeAlert";

/// The createAlert request(s) the CLI sends for this command line.
fn messages(words: &[&str]) -> Vec<Value> {
    let words: Vec<String> = words.iter().map(|w| w.to_string()).collect();
    match parse_command(&words).unwrap().command {
        Command::Sequence(steps) => steps
            .iter()
            .map(|step| session::luna_command_message(step).unwrap())
            .collect(),
        command => vec![session::luna_command_message(&command).unwrap()],
    }
}

/// A mock TV answering createAlert with `created` and closeAlert with `closed`.
async fn tv(created: &'static str, closed: &'static str) -> MockTv {
    MockTv::start(false, move |frame: &Value| match frame["uri"].as_str() {
        Some(CREATE_ALERT) => vec![reply(created, frame)],
        Some(CLOSE_ALERT) => vec![reply(closed, frame)],
        _ => vec![Step::Close],
    })
    .await
}

async fn run(tv: &MockTv, words: &[&str]) -> Result<LunaResult, SsapError> {
    let mut client = tv.connect(Timeouts::default()).await;
    session::luna_all_on(&mut client, &messages(words)).await
}

#[tokio::test]
async fn creates_then_closes_the_alert() {
    let tv = tv(CREATED, CLOSED).await;
    assert_eq!(
        run(&tv, &["-backlight", "50"]).await.unwrap(),
        LunaResult::Sent
    );
    let received = tv.received();
    assert_eq!(received.len(), 2);
    assert_eq!(received[0]["uri"], CREATE_ALERT);
    assert_eq!(
        received[0]["payload"]["onclose"]["params"]["settings"]["backlight"],
        "50"
    );
    // C++ closes "com.webos.service.apiadapter-<number after the first '-'>"
    assert_eq!(received[1]["uri"], CLOSE_ALERT);
    assert_eq!(
        received[1]["payload"],
        serde_json::json!({"alertId": "com.webos.service.apiadapter-1700000000000"})
    );
}

#[tokio::test]
async fn refused_close_is_reported() {
    let tv = tv(CREATED, CLOSE_REFUSED).await;
    let result = run(&tv, &["-backlight", "50"]).await.unwrap();
    let LunaResult::Refused(frame) = result else {
        panic!("expected Refused, got {result:?}");
    };
    assert_eq!(frame["error"], "500 Application error");
}

#[tokio::test]
async fn refused_create_sends_no_close() {
    let tv = tv(REFUSED, CLOSED).await;
    let result = run(&tv, &["-backlight", "50"]).await.unwrap();
    assert!(matches!(result, LunaResult::Refused(_)), "{result:?}");
    assert_eq!(tv.received().len(), 1);
}

#[tokio::test]
async fn missing_alert_id() {
    let tv = tv(CLOSED, CLOSED).await; // a response without alertId
    assert_eq!(
        run(&tv, &["-backlight", "50"]).await.unwrap(),
        LunaResult::InvalidAlertId
    );
    assert_eq!(tv.received().len(), 1);
}

/// -set_curvature: four luna calls on one connection, in C++ order.
#[tokio::test]
async fn curvature_runs_four_steps() {
    let tv = tv(CREATED, CLOSED).await;
    assert_eq!(
        run(&tv, &["-set_curvature", "40"]).await.unwrap(),
        LunaResult::Sent
    );
    let calls: Vec<Value> = tv
        .received()
        .iter()
        .filter(|f| f["uri"] == CREATE_ALERT)
        .map(|f| f["payload"]["onclose"]["params"].clone())
        .collect();
    assert_eq!(
        calls,
        [
            serde_json::json!({"type": "curvature2", "value": "40%"}),
            serde_json::json!({"type": "curvature3", "value": "40%"}),
            serde_json::json!({"type": "curvature3", "reason": "com.pal.app.settings"}),
            serde_json::json!({"type": "curvature2", "reason": "com.pal.app.settings"}),
        ]
    );
}

/// The first failing step stops the sequence (plan.md decision M7).
#[tokio::test]
async fn sequence_stops_at_the_first_failure() {
    let tv = tv(CREATED, CLOSE_REFUSED).await;
    let result = run(&tv, &["-set_curvature", "40"]).await.unwrap();
    assert!(matches!(result, LunaResult::Refused(_)), "{result:?}");
    assert_eq!(tv.received().len(), 2); // one createAlert, one closeAlert
}

/// No reply to closeAlert: an error (the caller doesn't retry it).
#[tokio::test]
async fn no_reply_to_close() {
    let tv = MockTv::start(false, |frame: &Value| match frame["uri"].as_str() {
        Some(CREATE_ALERT) => vec![reply(CREATED, frame)],
        _ => vec![Step::Wait(Duration::from_secs(5))],
    })
    .await;
    let timeouts = Timeouts {
        reply: Duration::from_millis(100),
        ..Timeouts::default()
    };
    let mut client = tv.connect(timeouts).await;
    let result = session::luna_all_on(&mut client, &messages(&["-backlight", "50"])).await;
    assert!(matches!(result, Err(SsapError::ReplyTimeout)), "{result:?}");
}
