//! SSAP client and pairing against the mock TV (`tests/common`). Loopback only.

mod common;

use common::{MockTv, Step, reply};
use lgtv_core::config::Device;
use lgtv_core::pairing::{self, PairReport, Registration, SetupPairReport, SetupPairing};
use lgtv_core::ssap::{SsapError, Timeouts};
use serde_json::{Value, json};
use std::time::Duration;

const PROMPT: &str = include_str!("fixtures/register_prompt.json");
const NEW_KEY: &str = include_str!("fixtures/registered_new_key.json");
const STORED_KEY: &str = include_str!("fixtures/registered_stored_key.json");
const REJECTED: &str = include_str!("fixtures/register_rejected.json");
const ALREADY_IN_PROGRESS: &str = include_str!("fixtures/register_already_in_progress.json");
const TOO_MANY_REQUESTS: &str = include_str!("fixtures/register_too_many_requests.json");
const ALERT_CREATED: &str = include_str!("fixtures/luna_alert_created.json");
const ALERT_CLOSED: &str = include_str!("fixtures/luna_alert_closed.json");
const GETINFO: &str = include_str!("fixtures/getinfo.json");
const GETINFO_URI: &str = "ssap://com.webos.service.connectionmanager/getinfo";
const WIRED: &str = "AA:BB:CC:DD:EE:01";
const WIFI: &str = "AA:BB:CC:DD:EE:02";

/// Short timeouts, so the timeout tests finish quickly.
fn quick() -> Timeouts {
    Timeouts {
        connect: Duration::from_secs(2),
        tls: Duration::from_secs(2),
        reply: Duration::from_millis(300),
        pairing_prompt: Duration::from_millis(300),
    }
}

fn client_key(frame: &Value) -> Option<&str> {
    frame["payload"]["client-key"].as_str()
}

#[tokio::test]
async fn stored_key_registers_silently_with_and_without_tls() {
    for tls in [false, true] {
        let tv = MockTv::start(tls, |frame| vec![reply(STORED_KEY, frame)]).await;
        let mut client = tv.connect(Timeouts::default()).await;
        let result = pairing::register(&mut client, "STOREDKEY").await.unwrap();
        assert_eq!(result, Registration::KeyAccepted, "tls = {tls}");

        let sent = tv.received();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0]["type"], "register");
        assert_eq!(sent[0]["id"], "register_0");
        assert_eq!(client_key(&sent[0]), Some("STOREDKEY"));
        assert!(sent[0]["payload"]["manifest"]["permissions"].is_array());
        let agent = tv.user_agent.lock().unwrap().clone().unwrap();
        assert!(agent.starts_with("LGTVCompanion/"), "{agent}");
    }
}

#[tokio::test]
async fn prompt_then_new_key() {
    let tv = MockTv::start(true, |frame| {
        vec![
            reply(PROMPT, frame),
            Step::Wait(Duration::from_millis(50)),
            reply(NEW_KEY, frame),
        ]
    })
    .await;
    let mut client = tv.connect(Timeouts::default()).await;
    let result = pairing::register(&mut client, "").await.unwrap();
    assert_eq!(
        result,
        Registration::NewKey("0123456789abcdef0123456789abcdef".to_string())
    );
    // the prompt version carries no key
    assert_eq!(client_key(&tv.received()[0]), None);
}

#[tokio::test]
async fn rejected_prompt() {
    let tv = MockTv::start(false, |frame| {
        vec![reply(PROMPT, frame), reply(REJECTED, frame)]
    })
    .await;
    let mut client = tv.connect(Timeouts::default()).await;
    let result = pairing::register(&mut client, "").await.unwrap();
    assert_eq!(
        result,
        Registration::Rejected(Some("403 User rejected pairing".to_string()))
    );
}

#[tokio::test]
async fn wrong_stored_key_waits_for_the_prompt() {
    // Captured on a real TV: a wrong key gets the PROMPT answer, the TV shows the
    // prompt, and accepting it sends `registered` with a new key. No second register.
    let tv = MockTv::start(false, |frame| {
        vec![
            reply(PROMPT, frame),
            Step::Wait(Duration::from_millis(50)),
            reply(NEW_KEY, frame),
        ]
    })
    .await;
    let mut client = tv.connect(Timeouts::default()).await;
    let result = pairing::register(&mut client, "BADKEY").await.unwrap();
    assert_eq!(
        result,
        Registration::NewKey("0123456789abcdef0123456789abcdef".to_string())
    );
    let sent = tv.received();
    assert_eq!(sent.len(), 1, "no second register");
    assert_eq!(client_key(&sent[0]), Some("BADKEY"));
}

#[tokio::test]
async fn errors_are_rejections_without_retry() {
    // a rejected prompt after a wrong key, and the captured 409 / 403 errors; the
    // TV's error text is passed on
    let cases: [(&str, Vec<&'static str>, &str); 3] = [
        (
            "BADKEY",
            vec![PROMPT, REJECTED],
            "403 User rejected pairing",
        ),
        (
            "BADKEY",
            vec![ALREADY_IN_PROGRESS],
            "409 register already in progress",
        ),
        ("", vec![TOO_MANY_REQUESTS], "403 too many pairing requests"),
    ];
    for (key, answers, detail) in cases {
        let tv = MockTv::start(false, move |frame| {
            answers.iter().map(|answer| reply(answer, frame)).collect()
        })
        .await;
        let mut client = tv.connect(Timeouts::default()).await;
        let result = pairing::register(&mut client, key).await.unwrap();
        assert_eq!(result, Registration::Rejected(Some(detail.to_string())));
        assert_eq!(tv.received().len(), 1, "no retry");
    }
}

#[tokio::test]
async fn error_without_text_has_no_detail() {
    let tv = MockTv::start(false, |frame| {
        vec![Step::Send(
            json!({"type": "error", "id": frame["id"], "payload": {}}),
        )]
    })
    .await;
    let mut client = tv.connect(Timeouts::default()).await;
    let result = pairing::register(&mut client, "").await.unwrap();
    assert_eq!(result, Registration::Rejected(None));
}

#[tokio::test]
async fn prompt_not_answered_in_time() {
    let tv = MockTv::start(false, |frame| vec![reply(PROMPT, frame)]).await;
    let mut client = tv.connect(quick()).await;
    let result = pairing::register(&mut client, "").await.unwrap();
    assert_eq!(result, Registration::PromptTimedOut);
}

#[tokio::test]
async fn tv_never_answers() {
    let tv = MockTv::start(false, |_| vec![]).await;
    let mut client = tv.connect(quick()).await;
    let result = pairing::register(&mut client, "KEY").await;
    assert!(matches!(result, Err(SsapError::ReplyTimeout)), "{result:?}");
}

#[tokio::test]
async fn tv_closes_mid_handshake() {
    let tv = MockTv::start(true, |_| vec![Step::Close]).await;
    let mut client = tv.connect(Timeouts::default()).await;
    let result = pairing::register(&mut client, "KEY").await;
    assert!(matches!(result, Err(SsapError::Closed)), "{result:?}");
}

#[tokio::test]
async fn invalid_json_fails_the_waiting_request() {
    let tv = MockTv::start(false, |_| vec![Step::SendText("not json".to_string())]).await;
    let mut client = tv.connect(Timeouts::default()).await;
    let result = pairing::register(&mut client, "KEY").await;
    assert!(
        matches!(result, Err(SsapError::InvalidJson(_))),
        "{result:?}"
    );
}

#[tokio::test]
async fn replies_are_matched_by_id() {
    let mut previous_id = Value::Null;
    let tv = MockTv::start(false, move |frame| {
        let steps = vec![
            // unsolicited frames: another id, no id, and a late reply to the previous
            // request; all must be ignored
            Step::Send(json!({"type": "response", "id": "someone_else", "payload": {"n": -1}})),
            Step::Send(json!({"type": "response", "payload": {"n": -2}})),
            Step::Send(json!({"type": "response", "id": previous_id, "payload": {"n": -3}})),
            Step::Send(json!({"type": "response", "id": frame["id"], "payload": {"n": frame["payload"]["n"]}})),
        ];
        previous_id = frame["id"].clone();
        steps
    })
    .await;
    let mut client = tv.connect(Timeouts::default()).await;
    for n in 1..=3 {
        let request = json!({"type": "request", "uri": "ssap://test", "payload": {"n": n}});
        let answer = client.request(request).await.unwrap();
        assert_eq!(answer["payload"]["n"], n);
    }
    // every request got its own id
    let ids: Vec<Value> = tv.received().iter().map(|f| f["id"].clone()).collect();
    assert_eq!(ids.len(), 3);
    assert!(ids[0] != ids[1] && ids[1] != ids[2] && ids[0] != ids[2]);
}

/// Mock TV that handles the two luna steps of enabling Wake-on-LAN. and getinfo.
fn luna_script(create_reply: &'static str) -> impl FnMut(&Value) -> Vec<Step> + Send {
    move |frame: &Value| match frame["uri"].as_str() {
        Some("ssap://system.notifications/createAlert") => vec![reply(create_reply, frame)],
        Some("ssap://system.notifications/closeAlert") => vec![reply(ALERT_CLOSED, frame)],
        Some(GETINFO_URI) => vec![reply(GETINFO, frame)],
        _ => vec![],
    }
}

#[tokio::test]
async fn enable_wake_on_lan_creates_and_closes_the_alert() {
    let tv = MockTv::start(false, luna_script(ALERT_CREATED)).await;
    let mut client = tv.connect(Timeouts::default()).await;
    assert!(pairing::enable_wake_on_lan(&mut client).await);

    let sent = tv.received();
    assert_eq!(sent.len(), 2);
    let settings = &sent[0]["payload"]["onclose"]["params"]["settings"];
    assert_eq!(settings["wolwowlOnOff"], "true");
    assert_eq!(
        sent[1]["payload"]["alertId"],
        "com.webos.service.apiadapter-1700000000000"
    );
}

#[tokio::test]
async fn enable_wake_on_lan_fails_without_alert_id() {
    const NO_ALERT: &str = r#"{"type":"response","id":"ID","payload":{"returnValue":false}}"#;
    let tv = MockTv::start(false, luna_script(NO_ALERT)).await;
    let mut client = tv.connect(Timeouts::default()).await;
    assert!(!pairing::enable_wake_on_lan(&mut client).await);
    // no close request after a failed create
    assert_eq!(tv.received().len(), 1);
}

fn temp_config(contents: &str) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("lgtvc-pair-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.json");
    std::fs::write(&path, contents).unwrap();
    path
}

fn device(key: &str) -> Device {
    Device {
        id: "Device1".to_string(),
        ip: "127.0.0.1".to_string(),
        session_key: key.to_string(),
        ..Device::default()
    }
}

#[tokio::test]
async fn pair_saves_the_key_and_enables_wake_on_lan() {
    let path = temp_config(
        r#"{"Device1": {"IP": "127.0.0.1", "SessionKey": ""}, "LGTV Companion": {"Version": 3}}"#,
    );
    let mut luna = luna_script(ALERT_CREATED);
    let tv = MockTv::start(false, move |frame| {
        if frame["type"] == "register" {
            vec![reply(PROMPT, frame), reply(NEW_KEY, frame)]
        } else {
            luna(frame)
        }
    })
    .await;
    let client = tv.connect(Timeouts::default()).await;
    let report = pairing::pair_on(client, &device(""), &path).await.unwrap();
    assert_eq!(
        report,
        PairReport::Paired {
            wake_on_lan_enabled: true,
            macs_added: vec![WIRED.to_string(), WIFI.to_string()],
        }
    );
    let saved: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        saved["Device1"]["SessionKey"],
        "0123456789abcdef0123456789abcdef"
    );
    assert_eq!(saved["Device1"]["IP"], "127.0.0.1");
    assert_eq!(saved["Device1"]["MAC"], json!([WIRED, WIFI]));
}

/// Mock TV that accepts the stored key and answers getinfo.
fn accepting_tv(frame: &Value) -> Vec<Step> {
    if frame["type"] == "register" {
        vec![reply(STORED_KEY, frame)]
    } else if frame["uri"] == GETINFO_URI {
        vec![reply(GETINFO, frame)]
    } else {
        vec![]
    }
}

#[tokio::test]
async fn pair_with_accepted_key_and_all_macs_changes_nothing() {
    let original = r#"{"Device1": {"SessionKey": "STOREDKEY", "MAC": ["aa:bb:cc:dd:ee:02", "AA-BB-CC-DD-EE-01"]}, "LGTV Companion": {"Version": 3}}"#;
    let path = temp_config(original);
    let tv = MockTv::start(true, accepting_tv).await;
    let client = tv.connect(Timeouts::default()).await;
    let report = pairing::pair_on(client, &device("STOREDKEY"), &path)
        .await
        .unwrap();
    assert_eq!(report, PairReport::AlreadyPaired { macs_added: vec![] });
    assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
    // register and getinfo only: no luna requests
    let uris: Vec<Value> = tv.received().iter().map(|f| f["uri"].clone()).collect();
    assert_eq!(uris, [Value::Null, json!(GETINFO_URI)]);
}

#[tokio::test]
async fn pair_with_accepted_key_adds_the_missing_mac() {
    let path = temp_config(
        r#"{"Device1": {"SessionKey": "STOREDKEY", "MAC": ["AA:BB:CC:DD:EE:01"]}, "LGTV Companion": {"Version": 3}}"#,
    );
    let tv = MockTv::start(true, accepting_tv).await;
    let client = tv.connect(Timeouts::default()).await;
    let report = pairing::pair_on(client, &device("STOREDKEY"), &path)
        .await
        .unwrap();
    assert_eq!(
        report,
        PairReport::AlreadyPaired {
            macs_added: vec![WIFI.to_string()]
        }
    );
    let saved: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved["Device1"]["MAC"], json!([WIRED, WIFI]));
    assert_eq!(saved["Device1"]["SessionKey"], "STOREDKEY");
}

/// getinfo unanswered: pairing still succeeds, nothing is added.
#[tokio::test]
async fn pair_without_getinfo_answer_adds_nothing() {
    let original = r#"{"Device1": {"SessionKey": "STOREDKEY"}, "LGTV Companion": {"Version": 3}}"#;
    let path = temp_config(original);
    let tv = MockTv::start(false, |frame| {
        if frame["type"] == "register" {
            vec![reply(STORED_KEY, frame)]
        } else {
            vec![]
        }
    })
    .await;
    let client = tv.connect(quick()).await;
    let report = pairing::pair_on(client, &device("STOREDKEY"), &path)
        .await
        .unwrap();
    assert_eq!(report, PairReport::AlreadyPaired { macs_added: vec![] });
    assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
}

#[tokio::test]
async fn tv_macs_skips_wifi_direct_and_duplicates() {
    const SAME: &str = r#"{"type":"response","id":"x","payload":{"returnValue":true,
        "wiredInfo":{"macAddress":"aa:bb:cc:dd:ee:01"},"wifiInfo":{"macAddress":"AA-BB-CC-DD-EE-01"},
        "p2pInfo":{"macAddress":"aa:bb:cc:dd:ee:03"}}}"#;
    let tv = MockTv::start(false, |frame| vec![reply(SAME, frame)]).await;
    let mut client = tv.connect(Timeouts::default()).await;
    assert_eq!(pairing::tv_macs(&mut client).await, [WIRED]);

    let tv = MockTv::start(false, |frame| vec![reply(GETINFO, frame)]).await;
    let mut client = tv.connect(Timeouts::default()).await;
    assert_eq!(pairing::tv_macs(&mut client).await, [WIRED, WIFI]);
}

/// `-setup` on a new TV: the prompt notice fires once, the new key comes back with
/// both MACs and network wake turned on; nothing is written anywhere.
#[tokio::test]
async fn setup_pairing_with_prompt() {
    let mut luna = luna_script(ALERT_CREATED);
    let tv = MockTv::start(false, move |frame| {
        if frame["type"] == "register" {
            vec![reply(PROMPT, frame), reply(NEW_KEY, frame)]
        } else {
            luna(frame)
        }
    })
    .await;
    let client = tv.connect(Timeouts::default()).await;
    let mut notices = 0;
    let report = pairing::pair_for_setup(client, "", || notices += 1)
        .await
        .unwrap();
    assert_eq!(notices, 1);
    assert_eq!(
        report,
        SetupPairReport::Paired(SetupPairing {
            key: "0123456789abcdef0123456789abcdef".into(),
            new_key: true,
            wake_on_lan_enabled: true,
            macs: vec![WIRED.to_string(), WIFI.to_string()],
        })
    );
}

/// A configured TV re-paired by `-setup`: the stored key is accepted silently, no
/// network-wake request (only after a new key, like `-pair`).
#[tokio::test]
async fn setup_pairing_with_stored_key() {
    let tv = MockTv::start(true, accepting_tv).await;
    let client = tv.connect(Timeouts::default()).await;
    let mut notices = 0;
    let report = pairing::pair_for_setup(client, "STOREDKEY", || notices += 1)
        .await
        .unwrap();
    assert_eq!(notices, 0);
    assert_eq!(
        report,
        SetupPairReport::Paired(SetupPairing {
            key: "STOREDKEY".into(),
            new_key: false,
            wake_on_lan_enabled: false,
            macs: vec![WIRED.to_string(), WIFI.to_string()],
        })
    );
    let uris: Vec<Value> = tv.received().iter().map(|f| f["uri"].clone()).collect();
    assert_eq!(uris, [Value::Null, json!(GETINFO_URI)]);
}

#[tokio::test]
async fn setup_pairing_rejected() {
    let tv = MockTv::start(false, |frame| {
        vec![reply(PROMPT, frame), reply(REJECTED, frame)]
    })
    .await;
    let client = tv.connect(Timeouts::default()).await;
    let report = pairing::pair_for_setup(client, "", || {}).await.unwrap();
    assert_eq!(
        report,
        SetupPairReport::Rejected(Some("403 User rejected pairing".to_string()))
    );
}

/// Before a TV command the stored key must be "registered" at once; a PROMPT answer
/// (wrong key) is reported as invalid without waiting for the user.
#[tokio::test]
async fn register_existing_key() {
    let tv = MockTv::start(false, |frame| vec![reply(STORED_KEY, frame)]).await;
    let mut client = tv.connect(Timeouts::default()).await;
    assert!(
        pairing::register_existing(&mut client, "STOREDKEY")
            .await
            .unwrap()
    );

    let tv = MockTv::start(false, |frame| vec![reply(PROMPT, frame)]).await;
    let mut client = tv.connect(Timeouts::default()).await;
    assert!(
        !pairing::register_existing(&mut client, "WRONG")
            .await
            .unwrap()
    );
}
