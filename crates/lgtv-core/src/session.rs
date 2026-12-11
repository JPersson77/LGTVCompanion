//! Short jobs on a configured TV (one request, power off, blank screen): connect,
//! check the stored key, do the job, close; with the service's retry rule for
//! these jobs (three attempts, 50 ms apart). Power-on has its own, longer retry
//! logic in [`crate::power`].

use crate::command::Command;
use crate::config::Device;
use crate::lg_api::{
    JSON_LUNA_CLOSE_ALERT, LG_LUNA_SET_DEVICE_INFO, LG_LUNA_SET_SYSTEM_SETT, LG_URI_CREATEALERT,
};
use crate::pairing;
use crate::ssap::{SsapClient, SsapError, Timeouts};
use crate::tools::atoi;
use serde_json::{Value, json};
use std::time::Duration;
use tokio::time::sleep;

/// Attempts in all (the first plus two retries).
// Port of: LGTV Companion Service/web_os_client.cpp onError() (`retry_count_ < 2`)
const ATTEMPTS: usize = 3;
/// Wait before a retry.
// Port of: web_os_client.cpp onError() (expires_after 50 ms)
pub(crate) const QUICK_RETRY: Duration = Duration::from_millis(50);

/// How a short job ended.
#[derive(Debug)]
pub enum Outcome<T> {
    /// The job's result (e.g. the TV's reply frame).
    Done(T),
    /// The TV answered the register with something else than "registered".
    InvalidKey,
    /// No connection at all: the TV is off without Always Ready, unplugged, or the
    /// IP is wrong (plan.md decisions M5/M6).
    Unreachable,
    /// Connected, but then something failed.
    Failed(SsapError),
}

/// Why one attempt (connect, register, work) ended without a result.
#[derive(Debug)]
pub(crate) enum AttemptError {
    /// The TV answered the register with something else than "registered".
    InvalidKey,
    /// No connection, or it broke before the TV answered the register.
    Connecting(SsapError),
    /// The connection broke afterwards.
    Lost(SsapError),
    /// Failed at a point where trying again could do harm (a luna alert may already
    /// exist on the TV): no retry.
    Final(SsapError),
}

/// One attempt at a job. `Output` is what the job produces (an "associated type":
/// like a typedef each implementation must provide, e.g. `using Output = Value;`).
pub(crate) trait Attempt {
    type Output;
    async fn attempt(&mut self) -> Result<Self::Output, AttemptError>;
}

/// Connect to `device` and register with its stored key.
///
/// Port of: web_os_client.cpp run() … onWinsockHandshake(), onRead() (`registered`;
/// the service counts as connected from its first read on)
pub(crate) async fn open(device: &Device, timeouts: Timeouts) -> Result<SsapClient, AttemptError> {
    let mut client = SsapClient::connect_device(device, timeouts)
        .await
        .map_err(AttemptError::Connecting)?;
    match pairing::register_existing(&mut client, &device.session_key).await {
        Ok(true) => Ok(client),
        Ok(false) => {
            client.close().await;
            Err(AttemptError::InvalidKey)
        }
        Err(error) => Err(AttemptError::Connecting(error)),
    }
}

/// Run `attempt` up to three times, 50 ms apart; an invalid key ends at once.
///
/// Port of: web_os_client.cpp onError() (WORK_POWER_OFF, WORK_BLANK_SCREEN,
/// WORK_REQUEST: `retry_count_ < 2`, 50 ms)
// PORT-NOTE: the C++ CLI tries once.
pub(crate) async fn with_retries<A: Attempt>(attempt: &mut A) -> Outcome<A::Output> {
    let mut last_error = None;
    for number in 0..ATTEMPTS {
        if number > 0 {
            sleep(QUICK_RETRY).await;
        }
        match attempt.attempt().await {
            Ok(output) => return Outcome::Done(output),
            Err(AttemptError::InvalidKey) => return Outcome::InvalidKey,
            Err(AttemptError::Final(error)) => return Outcome::Failed(error),
            Err(error) => last_error = Some(error),
        }
    }
    match last_error {
        Some(AttemptError::Connecting(SsapError::Connect(_) | SsapError::ConnectTimeout)) => {
            Outcome::Unreachable
        }
        Some(AttemptError::Connecting(error) | AttemptError::Lost(error)) => Outcome::Failed(error),
        Some(AttemptError::InvalidKey | AttemptError::Final(_)) | None => {
            unreachable!("handled in the loop")
        }
    }
}

/// The request message for `ssap://<uri>`; no `uri` key when `uri` is empty, no
/// `payload` key when there is none (`-unmute`). The `id` is set by the client.
///
/// Port of: LGTV Companion Console/Console.cpp CreateRequestJson()
// PORT-NOTE: C++ sends every request with `"id": 33`; the Rust client gives each its
// own id and matches the reply by it (plan.md improvement 1).
pub fn request_message(uri: &str, payload: Option<&Value>) -> Value {
    let mut message = json!({ "type": "request" });
    if !uri.is_empty() {
        message["uri"] = Value::String(format!("ssap://{uri}"));
    }
    if let Some(payload) = payload {
        message["payload"] = payload.clone();
    }
    message
}

/// Send one request to `device` and return the TV's reply frame (`-request`,
/// `-start_app`, `-volume`, …).
///
/// Port of: LGTV Companion Console/Console.cpp SendRequest() (non-luna path; the
/// output format is the CLI's)
pub async fn request(device: &Device, message: &Value) -> Outcome<Value> {
    with_retries(&mut RequestAttempt { device, message }).await
}

/// [`request`] on an open, registered connection (tests use the mock TV).
pub async fn request_on(client: &mut SsapClient, message: &Value) -> Result<Value, SsapError> {
    client.request(message.clone()).await
}

struct RequestAttempt<'a> {
    device: &'a Device,
    message: &'a Value,
}

impl Attempt for RequestAttempt<'_> {
    type Output = Value;

    async fn attempt(&mut self) -> Result<Value, AttemptError> {
        let mut client = open(self.device, Timeouts::default()).await?;
        match request_on(&mut client, self.message).await {
            Ok(frame) => {
                client.close().await;
                Ok(frame)
            }
            Err(error) => Err(AttemptError::Lost(error)),
        }
    }
}

// ---------------------------------------------------------------------------------
// Luna calls. The TV doesn't accept `luna://` URIs over SSAP directly; the trick (from
// the C++ app) is an invisible alert whose close action is the luna call: create the
// alert, then close it at once, and the TV runs the call. The TV never reports the
// call's own result.

/// The `createAlert` request that runs `luna_uri` with `params` when closed.
///
/// Port of: LGTV Companion Console/Console.cpp CreateRawLunaJson()
pub fn luna_message(luna_uri: &str, params: &Value) -> Value {
    let event = json!({ "uri": luna_uri, "params": params });
    let payload = json!({
        "message": " ",
        "buttons": [{ "label": "", "onClick": luna_uri, "params": params }],
        "onclose": event,
        "onfail": event,
    });
    request_message(LG_URI_CREATEALERT, Some(&payload))
}

/// The `createAlert` request for a luna command, or None if `command` isn't one
/// (`Sequence` is handled by the caller, step by step).
///
/// Port of: LGTV Companion Console/Console.cpp ProcessEvent() (EVENT_LUNA_* cases),
/// CreateLunaSystemSettingJson()
pub fn luna_command_message(command: &Command) -> Option<Value> {
    let message = match command {
        Command::LunaSetSystemSetting {
            category,
            setting,
            value,
            int_format,
        } => {
            let value = if *int_format {
                Value::from(atoi(value))
            } else {
                Value::String(value.clone())
            };
            let mut settings = serde_json::Map::new();
            settings.insert(setting.clone(), value);
            let params = json!({ "category": category, "settings": settings });
            luna_message(LG_LUNA_SET_SYSTEM_SETT, &params)
        }
        Command::LunaSetSystemSettings { category, settings } => {
            let params = json!({ "category": category, "settings": settings });
            luna_message(LG_LUNA_SET_SYSTEM_SETT, &params)
        }
        Command::LunaSetDeviceInfo { input, icon, label } => {
            let params = json!({ "id": input, "icon": format!("{icon}.png"), "label": label });
            luna_message(LG_LUNA_SET_DEVICE_INFO, &params)
        }
        Command::Luna { uri, params } => luna_message(uri, params),
        _ => return None,
    };
    Some(message)
}

/// How one luna call went on the TV.
#[derive(Debug, Clone, PartialEq)]
pub enum LunaResult {
    /// The alert was created and closed: the TV runs the call (no result available).
    Sent,
    /// The `createAlert` reply had no usable `alertId`.
    InvalidAlertId,
    /// The TV refused `createAlert` or `closeAlert`: that reply frame (type "error",
    /// or something unexpected).
    Refused(Value),
}

/// The ID `closeAlert` needs: the text after the first `-` of `alertId`
/// ("com.webos.service.apiadapter-1234" → "1234"); None if there is none.
///
/// Port of: Console.cpp SendRequest() (luna path)
pub fn alert_number(alert_id: &str) -> Option<&str> {
    alert_id
        .split_once('-')
        .map(|(_, rest)| rest)
        .filter(|rest| !rest.is_empty())
}

/// Run one luna call on an open, registered connection.
///
/// Port of: Console.cpp SendRequest() (luna path: createAlert, closeAlert)
// PORT-NOTE: C++ ignores the closeAlert reply and always reports success; here a
// refused closeAlert is reported (plan.md decision M7). C++ doesn't check
// `returnValue` in the createAlert reply either (the service does); kept.
pub async fn luna_on(client: &mut SsapClient, create: &Value) -> Result<LunaResult, SsapError> {
    let reply = client.request(create.clone()).await?;
    if reply["type"] != "response" {
        return Ok(LunaResult::Refused(reply));
    }
    let Some(number) = reply["payload"]["alertId"].as_str().and_then(alert_number) else {
        return Ok(LunaResult::InvalidAlertId);
    };
    let close_text = JSON_LUNA_CLOSE_ALERT.replace("#ARG#", number);
    let close: Value = match serde_json::from_str(&close_text) {
        Ok(close) => close,
        // A number containing `"` or `\` would break the JSON template.
        Err(_) => return Ok(LunaResult::InvalidAlertId),
    };
    let reply = client.request(close).await?;
    if reply["type"] == "response" {
        Ok(LunaResult::Sent)
    } else {
        Ok(LunaResult::Refused(reply))
    }
}

/// Run luna calls in order on an open, registered connection; stops at the first one
/// that doesn't succeed and returns its result, else the last one's.
pub async fn luna_all_on(
    client: &mut SsapClient,
    messages: &[Value],
) -> Result<LunaResult, SsapError> {
    let mut result = LunaResult::Sent;
    for message in messages {
        result = luna_on(client, message).await?;
        if result != LunaResult::Sent {
            break;
        }
    }
    Ok(result)
}

/// Run luna calls on `device`, in order on one connection; stops at the first one
/// that doesn't succeed and returns its result, else the last one's (`-set_curvature`
/// sends four, plan.md decision M7). Connecting is tried up to three times; once a
/// `createAlert` was sent there is no retry, so no stray alert is left on screen
/// (plan.md decision M7).
pub async fn luna(device: &Device, messages: &[Value]) -> Outcome<LunaResult> {
    with_retries(&mut LunaAttempt { device, messages }).await
}

struct LunaAttempt<'a> {
    device: &'a Device,
    messages: &'a [Value],
}

impl Attempt for LunaAttempt<'_> {
    type Output = LunaResult;

    async fn attempt(&mut self) -> Result<LunaResult, AttemptError> {
        let mut client = open(self.device, Timeouts::default()).await?;
        let result = luna_all_on(&mut client, self.messages)
            .await
            .map_err(AttemptError::Final)?;
        client.close().await;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use tokio::time::Instant;

    /// Results from a script of (how long the attempt takes, result); records the
    /// start time of each attempt.
    struct FakeAttempt {
        start: Instant,
        script: VecDeque<(u64, Result<&'static str, AttemptError>)>,
        attempts: Vec<u128>,
    }

    impl FakeAttempt {
        fn new(script: Vec<(u64, Result<&'static str, AttemptError>)>) -> Self {
            FakeAttempt {
                start: Instant::now(),
                script: script.into(),
                attempts: Vec::new(),
            }
        }
    }

    impl Attempt for FakeAttempt {
        type Output = &'static str;
        async fn attempt(&mut self) -> Result<&'static str, AttemptError> {
            self.attempts.push(self.start.elapsed().as_millis());
            let (millis, result) = self.script.pop_front().expect("scripted attempt");
            sleep(Duration::from_millis(millis)).await;
            result
        }
    }

    fn refused() -> AttemptError {
        AttemptError::Connecting(SsapError::Connect(
            std::io::ErrorKind::ConnectionRefused.into(),
        ))
    }

    #[tokio::test(start_paused = true)]
    async fn three_attempts_50_ms_apart() {
        let timed_out = || AttemptError::Connecting(SsapError::ConnectTimeout);
        let mut attempt = FakeAttempt::new(vec![
            (1000, Err(timed_out())),
            (1000, Err(timed_out())),
            (1000, Err(timed_out())),
        ]);
        assert!(matches!(
            with_retries(&mut attempt).await,
            Outcome::Unreachable
        ));
        assert_eq!(attempt.attempts, [0, 1050, 2100]);

        let mut attempt = FakeAttempt::new(vec![(0, Err(refused())), (0, Ok("reply"))]);
        assert!(matches!(
            with_retries(&mut attempt).await,
            Outcome::Done("reply")
        ));
        assert_eq!(attempt.attempts, [0, 50]);
    }

    /// Connected (or TLS answered) but failed: an error with the reason, not "off".
    #[tokio::test(start_paused = true)]
    async fn failures_after_connecting_keep_their_reason() {
        let mut attempt = FakeAttempt::new(vec![
            (0, Err(refused())),
            (0, Err(refused())),
            (0, Err(AttemptError::Lost(SsapError::ReplyTimeout))),
        ]);
        assert!(matches!(
            with_retries(&mut attempt).await,
            Outcome::Failed(SsapError::ReplyTimeout)
        ));

        let mut attempt = FakeAttempt::new(vec![(0, Err(AttemptError::InvalidKey))]);
        assert!(matches!(
            with_retries(&mut attempt).await,
            Outcome::InvalidKey
        ));
        assert_eq!(attempt.attempts, [0]);
    }

    #[test]
    fn request_messages_like_cpp() {
        assert_eq!(
            request_message("audio/setMute", Some(&json!({"mute": "true"}))),
            json!({"type": "request", "uri": "ssap://audio/setMute", "payload": {"mute": "true"}})
        );
        // -unmute: no payload key at all
        assert_eq!(
            request_message("audio/setMute", None),
            json!({"type": "request", "uri": "ssap://audio/setMute"})
        );
        assert_eq!(request_message("", None), json!({"type": "request"}));
    }

    /// Once a createAlert may have been sent: no retry, even after a quick failure.
    #[tokio::test(start_paused = true)]
    async fn final_errors_are_not_retried() {
        let mut attempt =
            FakeAttempt::new(vec![(0, Err(AttemptError::Final(SsapError::ReplyTimeout)))]);
        assert!(matches!(
            with_retries(&mut attempt).await,
            Outcome::Failed(SsapError::ReplyTimeout)
        ));
        assert_eq!(attempt.attempts, [0]);
    }

    /// The exact createAlert request, as C++ CreateLunaSystemSettingJson() /
    /// CreateRawLunaJson() build it (apart from `id`).
    #[test]
    fn luna_messages_like_cpp() {
        let command = Command::LunaSetSystemSetting {
            category: "picture".into(),
            setting: "backlight".into(),
            value: "50".into(),
            int_format: false,
        };
        let params = json!({"category": "picture", "settings": {"backlight": "50"}});
        let event =
            json!({"uri": "luna://com.webos.settingsservice/setSystemSettings", "params": params});
        assert_eq!(
            luna_command_message(&command).unwrap(),
            json!({
                "type": "request",
                "uri": "ssap://system.notifications/createAlert",
                "payload": {
                    "message": " ",
                    "buttons": [{"label": "", "onClick": "luna://com.webos.settingsservice/setSystemSettings", "params": params}],
                    "onclose": event,
                    "onfail": event
                }
            })
        );
    }

    /// The luna params per command kind.
    #[test]
    fn luna_params() {
        let params = |command: Command| {
            let message = luna_command_message(&command).unwrap();
            let payload = &message["payload"];
            assert_eq!(payload["onclose"], payload["onfail"]);
            assert_eq!(
                payload["buttons"][0]["params"],
                payload["onclose"]["params"]
            );
            assert_eq!(payload["buttons"][0]["onClick"], payload["onclose"]["uri"]);
            (
                payload["onclose"]["uri"].as_str().unwrap().to_string(),
                payload["onclose"]["params"].clone(),
            )
        };
        // ValFormat:int → a number, via atoi
        let (_, p) = params(Command::LunaSetSystemSetting {
            category: "other".into(),
            setting: "blackStabilizer".into(),
            value: "7x".into(),
            int_format: true,
        });
        assert_eq!(p["settings"]["blackStabilizer"], json!(7));
        let (uri, p) = params(Command::LunaSetSystemSettings {
            category: "picture".into(),
            settings: json!({"contrast": "85"}),
        });
        assert_eq!(uri, LG_LUNA_SET_SYSTEM_SETT);
        assert_eq!(
            p,
            json!({"category": "picture", "settings": {"contrast": "85"}})
        );
        // -set_input_type appends ".png"
        let (uri, p) = params(Command::LunaSetDeviceInfo {
            input: "HDMI_1".into(),
            icon: "pc".into(),
            label: "PC".into(),
        });
        assert_eq!(uri, LG_LUNA_SET_DEVICE_INFO);
        assert_eq!(p, json!({"id": "HDMI_1", "icon": "pc.png", "label": "PC"}));
        let (uri, p) = params(Command::Luna {
            uri: "luna://x/y".into(),
            params: json!({"a": 1}),
        });
        assert_eq!((uri.as_str(), p), ("luna://x/y", json!({"a": 1})));
        assert_eq!(luna_command_message(&Command::PowerOff), None);
    }

    #[test]
    fn alert_numbers() {
        assert_eq!(
            alert_number("com.webos.service.apiadapter-1234"),
            Some("1234")
        );
        // only the first '-' counts (C++ find('-'))
        assert_eq!(alert_number("a-b-c"), Some("b-c"));
        assert_eq!(alert_number("com.webos.service.apiadapter-"), None);
        assert_eq!(alert_number("1234"), None);
        assert_eq!(alert_number(""), None);
    }
}
