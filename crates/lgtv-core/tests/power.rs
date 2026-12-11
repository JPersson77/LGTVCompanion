//! M5 power logic on one connection, against the mock TV with fixtures captured from
//! a real TV (`fixtures/README.md`, M5).

mod common;

use common::{MockTv, Step, reply};
use lgtv_core::power::{self, OffAction, OffReply, OnConnection};
use lgtv_core::ssap::Timeouts;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::time::Duration;

const ACTIVE: &str = include_str!("fixtures/power_state_active.json");
const SCREEN_OFF: &str = include_str!("fixtures/power_state_screen_off.json");
const STANDBY: &str = include_str!("fixtures/power_state_active_standby.json");
const PREPARING_STANDBY: &str = include_str!("fixtures/power_state_preparing_standby.json");
const WAKING: &str = include_str!("fixtures/power_state_waking.json");
const TOGGLED: &str = include_str!("fixtures/power_toggled.json");
const SCREEN_OFF_DONE: &str = include_str!("fixtures/screen_off_done.json");
const SCREEN_ON_DONE: &str = include_str!("fixtures/screen_on_done.json");
const SCREEN_ON_REFUSED: &str = include_str!("fixtures/screen_on_not_screen_off.json");

const GET_POWER_STATE: &str = "ssap://com.webos.service.tvpower/power/getPowerState";
const TURN_ON_SCREEN: &str = "ssap://com.webos.service.tvpower/power/turnOnScreen";
const TURN_OFF_SCREEN: &str = "ssap://com.webos.service.tvpower/power/turnOffScreen";
const TOGGLE: &str = "ssap://system/turnOff";

/// A mock TV that answers `getPowerState` with `states` in turn (the last one
/// repeats) and the other power requests with the given fixtures.
async fn tv(states: &[&'static str], screen_on: &'static str) -> MockTv {
    let mut states: VecDeque<&'static str> = states.iter().copied().collect();
    MockTv::start(false, move |frame: &Value| match frame["uri"].as_str() {
        Some(GET_POWER_STATE) => {
            let state = if states.len() > 1 {
                states.pop_front().unwrap()
            } else {
                states[0]
            };
            vec![reply(state, frame)]
        }
        Some(TURN_ON_SCREEN) => vec![reply(screen_on, frame)],
        Some(TURN_OFF_SCREEN) => vec![reply(SCREEN_OFF_DONE, frame)],
        Some(TOGGLE) => vec![reply(TOGGLED, frame)],
        _ => vec![Step::Close],
    })
    .await
}

/// The URIs the client sent, shortened to their last part.
fn sent(tv: &MockTv) -> Vec<String> {
    tv.received()
        .iter()
        .map(|f| {
            f["uri"]
                .as_str()
                .unwrap_or("")
                .rsplit('/')
                .next()
                .unwrap()
                .to_string()
        })
        .collect()
}

fn payload(fixture: &str) -> Value {
    serde_json::from_str::<Value>(fixture).unwrap()["payload"].clone()
}

const POLL: Duration = Duration::from_millis(10);

async fn power_on(states: &[&'static str], screen_on: &'static str) -> (OnConnection, Vec<String>) {
    let tv = tv(states, screen_on).await;
    let mut client = tv.connect(Timeouts::default()).await;
    let result = power::power_on_connected(&mut client, POLL).await.unwrap();
    (result, sent(&tv))
}

#[tokio::test]
async fn already_on() {
    let (result, sent) = power_on(&[ACTIVE], SCREEN_ON_DONE).await;
    assert_eq!(result, OnConnection::PoweredOn(payload(ACTIVE)));
    assert_eq!(sent, ["getPowerState"]);
}

/// Screen Off: turnOnScreen, then asked again until "Active" (plan.md M5 decision).
#[tokio::test]
async fn screen_off_is_switched_on() {
    let (result, sent) = power_on(&[SCREEN_OFF, ACTIVE], SCREEN_ON_DONE).await;
    assert_eq!(result, OnConnection::PoweredOn(payload(ACTIVE)));
    assert_eq!(sent, ["getPowerState", "turnOnScreen", "getPowerState"]);
}

/// The sequence captured from a real TV: toggle in standby, then wait while it
/// reports "processing" (no second toggle!) until "Active".
#[tokio::test]
async fn standby_is_toggled_once_and_waited_for() {
    let (result, sent) = power_on(&[STANDBY, WAKING, WAKING, ACTIVE], SCREEN_ON_DONE).await;
    assert_eq!(result, OnConnection::PoweredOn(payload(ACTIVE)));
    assert_eq!(
        sent,
        [
            "getPowerState",
            "turnOff",
            "getPowerState",
            "getPowerState",
            "getPowerState"
        ]
    );
}

/// Asked while shutting down: wait for standby, then toggle it back on.
#[tokio::test]
async fn shutting_down_is_waited_for_then_toggled() {
    let (result, sent) = power_on(
        &[PREPARING_STANDBY, STANDBY, WAKING, ACTIVE],
        SCREEN_ON_DONE,
    )
    .await;
    assert_eq!(result, OnConnection::PoweredOn(payload(ACTIVE)));
    assert_eq!(
        sent,
        [
            "getPowerState",
            "getPowerState",
            "turnOff",
            "getPowerState",
            "getPowerState"
        ]
    );
}

/// An error reply to turnOnScreen counts as on (service); the next payload is
/// returned whatever it says (PORT-NOTE).
#[tokio::test]
async fn error_reply_to_screen_on_counts_as_on() {
    let (result, sent) = power_on(&[SCREEN_OFF, SCREEN_OFF], SCREEN_ON_REFUSED).await;
    assert_eq!(result, OnConnection::PoweredOn(payload(SCREEN_OFF)));
    assert_eq!(sent, ["getPowerState", "turnOnScreen", "getPowerState"]);
}

/// Still "Screen Off" right after turnOnScreen: wait a poll before trying again.
#[tokio::test]
async fn screen_still_off_is_retried_after_a_poll() {
    let (result, sent) = power_on(
        &[SCREEN_OFF, SCREEN_OFF, SCREEN_OFF, ACTIVE],
        SCREEN_ON_DONE,
    )
    .await;
    assert_eq!(result, OnConnection::PoweredOn(payload(ACTIVE)));
    assert_eq!(
        sent,
        [
            "getPowerState",
            "turnOnScreen",
            "getPowerState",
            "getPowerState",
            "turnOnScreen",
            "getPowerState"
        ]
    );
}

#[tokio::test]
async fn error_reply_to_get_power_state_aborts() {
    const ERROR: &str = r#"{"type":"error","id":"ID","error":"500 Application error"}"#;
    let (result, _) = power_on(&[ERROR], SCREEN_ON_DONE).await;
    assert_eq!(result, OnConnection::Aborted);
}

async fn off(action: OffAction, state: &'static str) -> (OffReply, Vec<String>) {
    let tv = tv(&[state], SCREEN_ON_DONE).await;
    let mut client = tv.connect(Timeouts::default()).await;
    let result = power::off_connected(&mut client, action).await.unwrap();
    (result, sent(&tv))
}

fn frame(fixture: &str) -> Value {
    let mut value: Value = serde_json::from_str(fixture).unwrap();
    value.as_object_mut().unwrap().remove("id");
    value
}

/// Compare ignoring the request id the mock filled in.
fn without_id(mut reply: OffReply) -> OffReply {
    reply.frame.as_object_mut().unwrap().remove("id");
    reply
}

#[tokio::test]
async fn power_off_only_when_on() {
    for state in [ACTIVE, SCREEN_OFF] {
        let (result, sent) = off(OffAction::PowerOff, state).await;
        assert_eq!(
            without_id(result),
            OffReply {
                acted: true,
                frame: frame(TOGGLED)
            }
        );
        assert_eq!(sent, ["getPowerState", "turnOff"]);
    }
    // In standby a toggle would switch the TV ON: nothing is sent
    for state in [STANDBY, WAKING] {
        let (result, sent) = off(OffAction::PowerOff, state).await;
        assert_eq!(
            without_id(result),
            OffReply {
                acted: false,
                frame: frame(state)
            }
        );
        assert_eq!(sent, ["getPowerState"]);
    }
}

#[tokio::test]
async fn screen_off_only_when_active() {
    let (result, sent) = off(OffAction::ScreenOff, ACTIVE).await;
    assert_eq!(
        without_id(result),
        OffReply {
            acted: true,
            frame: frame(SCREEN_OFF_DONE)
        }
    );
    assert_eq!(sent, ["getPowerState", "turnOffScreen"]);

    for state in [SCREEN_OFF, STANDBY, PREPARING_STANDBY] {
        let (result, sent) = off(OffAction::ScreenOff, state).await;
        // "Active" while shutting down counts as active, like the service
        let acted = state == PREPARING_STANDBY;
        assert_eq!(result.acted, acted, "{state}");
        assert_eq!(sent.len(), if acted { 2 } else { 1 });
    }
}

#[test]
fn fixtures_are_what_the_tests_assume() {
    assert_eq!(payload(WAKING)["processing"], json!("Screen On"));
    assert_eq!(payload(PREPARING_STANDBY)["state"], json!("Active"));
}
