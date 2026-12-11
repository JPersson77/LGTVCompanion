//! Short jobs on a configured TV (one request, power off, blank screen): connect,
//! check the stored key, do the job, close; with the service's retry rule for
//! these jobs (three attempts, 50 ms apart). Power-on has its own, longer retry
//! logic in [`crate::power`].

use crate::config::Device;
use crate::pairing;
use crate::ssap::{SsapClient, SsapError, Timeouts};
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
            Err(error) => last_error = Some(error),
        }
    }
    match last_error {
        Some(AttemptError::Connecting(SsapError::Connect(_) | SsapError::ConnectTimeout)) => {
            Outcome::Unreachable
        }
        Some(AttemptError::Connecting(error) | AttemptError::Lost(error)) => Outcome::Failed(error),
        Some(AttemptError::InvalidKey) | None => unreachable!("handled in the loop"),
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
}
