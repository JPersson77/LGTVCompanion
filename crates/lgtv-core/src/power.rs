//! Powering TVs on and off, and blanking the screen (`-poweron`, `-screenon`,
//! `-poweroff`, `-screenoff`), with the service's state checks (plan.md decisions
//! 2026-11-26 and M5, 2026-12-11).
//!
//! Two layers:
//! - On one open, registered connection: [`power_on_connected`] and
//!   [`off_connected`] ask `getPowerState` and act on the answer, as the service's
//!   `onRead()` does, written as straight-line code.
//! - Around them: connecting, registering with the stored key, retrying with the
//!   service's rules, the Wake-on-LAN packets and the deadline ([`power_on`],
//!   [`power_off`]).

use crate::config::Device;
use crate::lg_api::{LG_URI_GETPOWERSTATE, LG_URI_POWEROFF, LG_URI_SCREENOFF, LG_URI_SCREENON};
use crate::pairing;
use crate::ssap::{SsapClient, SsapError, Timeouts};
use crate::wol::{self, PacketSender, UdpSender};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::time::{Instant, sleep};

/// SSAP port without TLS.
// Port of: LGTV Companion Console/Console.cpp PORT
pub const PORT: u16 = 3000;
/// SSAP port with TLS (config `NewSockConnect`).
// Port of: LGTV Companion Console/Console.cpp PORT_SSL
pub const PORT_SSL: u16 = 3001;
/// How long one connection attempt may take.
// Port of: LGTV Companion Service/web_os_client.cpp TIMER_ASYNC_TIMEOUT
pub const CONNECT_TIMEOUT: Duration = Duration::from_millis(3000);
/// Connect timeout for powering off (the TLS handshake keeps the 3 s).
// Port of: web_os_client.cpp onResolve() (`WORK_POWER_OFF ? 1000 : TIMER_ASYNC_TIMEOUT`)
pub const POWER_OFF_CONNECT_TIMEOUT: Duration = Duration::from_millis(1000);
/// Wait before retrying when the last attempt started less than this long ago.
// Port of: web_os_client.cpp TIMER_RETRY_WAIT
pub const RETRY_WAIT: Duration = Duration::from_millis(2000);
/// Wait before retrying when the last attempt took longer than `RETRY_WAIT`, or
/// after a lost connection.
// Port of: web_os_client.cpp onError() (expires_after 50 ms)
const QUICK_RETRY: Duration = Duration::from_millis(50);
/// Wait between two `getPowerState` polls.
// Port of: web_os_client.cpp TIMER_POWER_POLL_WAIT
pub const POWER_POLL_WAIT: Duration = Duration::from_millis(1000);
/// `-poweron` stops this long after `PowerOnTimeOut` at the latest (plan.md M5
/// decision: one deadline, like the C++ CLI's `power_on_timeout_ + 1`).
const DEADLINE_EXTRA: Duration = Duration::from_secs(1);
/// Off and blank: attempts in all (the first plus two retries).
// Port of: web_os_client.cpp onError() (`retry_count_ < 2`)
const OFF_ATTEMPTS: usize = 3;

/// An SSAP request without payload, e.g. `getPowerState`.
fn request(uri: &str) -> Value {
    json!({ "type": "request", "uri": format!("ssap://{uri}"), "payload": {} })
}

/// `payload.state` of a `getPowerState` reply, if it is a successful one.
fn power_state(reply: &Value) -> Option<&str> {
    if reply["type"] != "response" {
        return None;
    }
    reply["payload"]["state"].as_str()
}

/// True while the TV reports a transition, e.g. `"processing":"Screen On"`.
// Port of: `!payload["processing"].empty()` (nlohmann: only a missing/null value is
// empty; an empty string counts as present).
fn is_processing(reply: &Value) -> bool {
    !reply["payload"]["processing"].is_null()
}

// ---------------------------------------------------------------------------------
// Power on

/// How `-poweron` ended.
#[derive(Debug, Clone, PartialEq)]
pub enum PowerOnOutcome {
    /// The payload of the last `getPowerState` (state "Active").
    PoweredOn(Value),
    /// The TV didn't accept the stored key.
    InvalidKey,
    /// Not on within the deadline, or the TV answered something unexpected.
    Failed,
}

/// What the power-on logic did on one connection.
#[derive(Debug, Clone, PartialEq)]
pub enum OnConnection {
    /// The payload of the last `getPowerState`.
    PoweredOn(Value),
    /// The TV answered something the service doesn't handle; it gives up then.
    Aborted,
}

/// Power on over one open, registered connection: ask `getPowerState`, then
/// - "Active" without `processing`: done;
/// - "Screen Off": `turnOnScreen`, then ask again;
/// - "Active Standby" without `processing`: toggle with `system/turnOff`, then poll;
/// - anything else (starting, shutting down): poll every `poll`.
///
/// `Err` means the connection broke (the caller reconnects).
///
/// Port of: LGTV Companion Service/web_os_client.cpp onRead() (WORK_POWER_ON),
/// onWait()
// PORT-NOTE: the service is done right after the `turnOnScreen` reply. Here the
// state is asked again until "Active", so the output is always that payload (plan.md
// M5 decision). The service also counts an *error* reply to `turnOnScreen` as on;
// then the next `getPowerState` payload is returned, whatever it says.
// PORT-NOTE: no unmute for `MuteSpeakers` (plan.md M5 decision, Q6): the CLI is used
// for scripting, not the idle automation.
pub async fn power_on_connected(
    client: &mut SsapClient,
    poll: Duration,
) -> Result<OnConnection, SsapError> {
    let mut unblank_failed = false;
    let mut just_unblanked = false;
    loop {
        let reply = client.request(request(LG_URI_GETPOWERSTATE)).await?;
        if unblank_failed {
            return Ok(OnConnection::PoweredOn(reply["payload"].clone()));
        }
        // An error reply, or one without a state: "Unmanaged response … Aborting!"
        let Some(state) = power_state(&reply) else {
            return Ok(OnConnection::Aborted);
        };
        let processing = is_processing(&reply);
        if state == "Active" && !processing {
            return Ok(OnConnection::PoweredOn(reply["payload"].clone()));
        } else if state == "Screen Off" && !just_unblanked {
            let answer = client.request(request(LG_URI_SCREENON)).await?;
            match answer["type"].as_str() {
                Some("response") => just_unblanked = true,
                Some("error") => unblank_failed = true,
                _ => return Ok(OnConnection::Aborted),
            }
            // Ask again at once: the TV switches the screen on immediately.
            continue;
        } else if state == "Active Standby" && !processing {
            let answer = client.request(request(LG_URI_POWEROFF)).await?;
            if answer["type"] != "response" {
                return Ok(OnConnection::Aborted);
            }
        }
        // Still "Screen Off" right after `turnOnScreen`: wait before trying again,
        // so the two requests don't repeat back to back.
        just_unblanked = false;
        sleep(poll).await;
    }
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

/// One power-on attempt. The real one is [`TvAttempt`]; tests use a fake.
pub(crate) trait PowerOnAttempt {
    async fn attempt(&mut self) -> Result<OnConnection, AttemptError>;
}

/// Connect to `device` and register with its stored key.
///
/// Port of: web_os_client.cpp run() … onWinsockHandshake(), onRead() (`registered`;
/// the service counts as connected from its first read on)
async fn open(device: &Device, timeouts: Timeouts) -> Result<SsapClient, AttemptError> {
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

/// The real power-on attempt: connect, register, [`power_on_connected`].
struct TvAttempt<'a> {
    device: &'a Device,
}

impl PowerOnAttempt for TvAttempt<'_> {
    async fn attempt(&mut self) -> Result<OnConnection, AttemptError> {
        let mut client = open(self.device, Timeouts::default()).await?;
        let result = power_on_connected(&mut client, POWER_POLL_WAIT).await;
        match result {
            Ok(done) => {
                client.close().await;
                Ok(done)
            }
            Err(error) => Err(AttemptError::Lost(error)),
        }
    }
}

/// Power on `device`: magic packets every second, connection attempts with the
/// service's retry rules, and the state logic of [`power_on_connected`], all
/// within `timeout` (the configured `PowerOnTimeOut`) + 1 s.
pub async fn power_on(device: &Device, timeout: Duration) -> PowerOnOutcome {
    let mut sender = UdpSender::new(&device.ip);
    let mut attempt = TvAttempt { device };
    power_on_with(device, timeout, &mut sender, &mut attempt).await
}

/// Run the magic-packet loop and the attempts side by side, until the attempts have
/// a result or the deadline passes.
///
/// Port of: web_os_client.cpp startNextWork() (WORK_POWER_ON: run() + runWOL())
// PORT-NOTE: one deadline, `timeout` + 1 s, like the C++ CLI (plan.md M5 decision);
// the service lets a running attempt continue until its watchdog (`timeout` + 10 s).
async fn power_on_with(
    device: &Device,
    timeout: Duration,
    sender: &mut impl PacketSender,
    attempt: &mut impl PowerOnAttempt,
) -> PowerOnOutcome {
    let start = Instant::now();
    let work = async {
        // `pin!` fixes the future in memory so that `select!` can poll it by
        // reference and we can keep awaiting it afterwards. (A Rust future is a state
        // machine that runs only while someone polls it, like an asio handler chain.)
        let mut attempts = std::pin::pin!(keep_trying(start, timeout, attempt));
        let packets = wol::send_until(device, start, timeout, sender);
        // `select!` waits for whichever finishes first; the other one is dropped,
        // which cancels it. If the packets stop first (timeout), the attempts go on
        // until the deadline.
        tokio::select! {
            outcome = &mut attempts => return outcome,
            () = packets => {}
        }
        attempts.await
    };
    match tokio::time::timeout_at(start + timeout + DEADLINE_EXTRA, work).await {
        Ok(outcome) => outcome,
        Err(_) => PowerOnOutcome::Failed,
    }
}

/// Attempt after attempt, with the service's retry rules, until one has a result or
/// the timeout / retry limit is reached.
///
/// Port of: web_os_client.cpp onError() (WORK_POWER_ON) and onRetryConnection()
// PORT-NOTE: C++ compares whole seconds of wall-clock time (time(0)); this uses the
// monotonic clock, truncated to whole seconds for the same comparisons. As in C++,
// the limit of `timeout / 2` retries can end the attempt before `timeout` has passed
// (e.g. when every attempt is refused at once).
async fn keep_trying(
    start: Instant,
    timeout: Duration,
    attempt: &mut impl PowerOnAttempt,
) -> PowerOnOutcome {
    let timeout_secs = timeout.as_secs();
    let max_retries = timeout_secs / RETRY_WAIT.as_secs();
    let mut retry_count = 0;
    // C++ `timestamp_retry_` starts at 0, i.e. "long ago": the first retry is quick.
    let mut last_retry: Option<Instant> = None;
    loop {
        let wait = match attempt.attempt().await {
            Ok(OnConnection::PoweredOn(payload)) => return PowerOnOutcome::PoweredOn(payload),
            // C++ logs "Unmanaged response during POWER ON … Aborting!"
            Ok(OnConnection::Aborted) => return PowerOnOutcome::Failed,
            // Console.cpp PowerOnDevice(): "Invalid pairing key." at once
            Err(AttemptError::InvalidKey) => return PowerOnOutcome::InvalidKey,
            // SOCKET_CONNECTING branch
            Err(AttemptError::Connecting(_)) => {
                if start.elapsed().as_secs() >= timeout_secs || retry_count >= max_retries {
                    // C++ logs "Finished retrying connection"
                    return PowerOnOutcome::Failed;
                }
                let recent =
                    last_retry.is_some_and(|t| t.elapsed().as_secs() <= RETRY_WAIT.as_secs());
                if recent { RETRY_WAIT } else { QUICK_RETRY }
            }
            // SOCKET_CONNECTED branch ("tried to write on invalid/closed socket")
            Err(AttemptError::Lost(_)) => {
                if retry_count >= max_retries {
                    return PowerOnOutcome::Failed;
                }
                QUICK_RETRY
            }
        };
        sleep(wait).await;
        retry_count += 1;
        last_retry = Some(Instant::now());
    }
}

// ---------------------------------------------------------------------------------
// Power off and blank screen

/// `-poweroff` or `-screenoff`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OffAction {
    /// `system/turnOff` (a toggle!), only when the TV is "Active" or "Screen Off".
    PowerOff,
    /// `turnOffScreen`, only when the TV is "Active".
    ScreenOff,
}

/// What [`off_connected`] got from the TV.
#[derive(Debug, Clone, PartialEq)]
pub struct OffReply {
    /// True if the TV was told to switch off / blank.
    pub acted: bool,
    /// The TV's reply to that request; else the `getPowerState` reply (nothing to
    /// do, or not a usable answer).
    pub frame: Value,
}

/// Power off or blank over one open, registered connection: ask `getPowerState`
/// and send the request only when needed, so `-poweroff` never toggles a TV in
/// standby back on.
///
/// Port of: web_os_client.cpp onRead() (WORK_POWER_OFF, WORK_BLANK_SCREEN; forced,
/// so without the HDMI-input check)
// PORT-NOTE: the C++ CLI sends `turnOff` / `turnOffScreen` without asking first.
// PORT-NOTE: no mute for `MuteSpeakers` when blanking (plan.md M5 decision, Q6).
pub async fn off_connected(
    client: &mut SsapClient,
    action: OffAction,
) -> Result<OffReply, SsapError> {
    let reply = client.request(request(LG_URI_GETPOWERSTATE)).await?;
    let needed = match (action, power_state(&reply)) {
        (OffAction::PowerOff, Some(state)) => state == "Active" || state == "Screen Off",
        (OffAction::ScreenOff, Some(state)) => state == "Active",
        // An error reply, or one without a state: the service gives up
        (_, None) => false,
    };
    if !needed {
        return Ok(OffReply {
            acted: false,
            frame: reply,
        });
    }
    let uri = match action {
        OffAction::PowerOff => LG_URI_POWEROFF,
        OffAction::ScreenOff => LG_URI_SCREENOFF,
    };
    let frame = client.request(request(uri)).await?;
    Ok(OffReply { acted: true, frame })
}

/// How `-poweroff` / `-screenoff` ended.
#[derive(Debug)]
pub enum OffOutcome {
    Reply(OffReply),
    InvalidKey,
    /// No connection at all: the TV is off without Always Ready, unplugged, or the
    /// IP is wrong.
    Unreachable,
    /// Connected, but then something failed.
    Failed(SsapError),
}

/// One off/blank attempt. The real one is [`TvOffAttempt`]; tests use a fake.
pub(crate) trait OffAttempt {
    async fn attempt(&mut self) -> Result<OffReply, AttemptError>;
}

struct TvOffAttempt<'a> {
    device: &'a Device,
    action: OffAction,
}

impl OffAttempt for TvOffAttempt<'_> {
    async fn attempt(&mut self) -> Result<OffReply, AttemptError> {
        let timeouts = match self.action {
            OffAction::PowerOff => Timeouts {
                connect: POWER_OFF_CONNECT_TIMEOUT,
                ..Timeouts::default()
            },
            OffAction::ScreenOff => Timeouts::default(),
        };
        let mut client = open(self.device, timeouts).await?;
        match off_connected(&mut client, self.action).await {
            Ok(reply) => {
                client.close().await;
                Ok(reply)
            }
            Err(error) => Err(AttemptError::Lost(error)),
        }
    }
}

/// `-poweroff` / `-screenoff` for `device`: up to three attempts, 50 ms apart.
pub async fn power_off(device: &Device, action: OffAction) -> OffOutcome {
    off_with(&mut TvOffAttempt { device, action }).await
}

/// Port of: web_os_client.cpp onError() (WORK_POWER_OFF / WORK_BLANK_SCREEN:
/// `retry_count_ < 2`, 50 ms)
async fn off_with(attempt: &mut impl OffAttempt) -> OffOutcome {
    let mut last_error = None;
    for number in 0..OFF_ATTEMPTS {
        if number > 0 {
            sleep(QUICK_RETRY).await;
        }
        match attempt.attempt().await {
            Ok(reply) => return OffOutcome::Reply(reply),
            Err(AttemptError::InvalidKey) => return OffOutcome::InvalidKey,
            Err(error) => last_error = Some(error),
        }
    }
    match last_error {
        Some(AttemptError::Connecting(SsapError::Connect(_) | SsapError::ConnectTimeout)) => {
            OffOutcome::Unreachable
        }
        Some(AttemptError::Connecting(error) | AttemptError::Lost(error)) => {
            OffOutcome::Failed(error)
        }
        Some(AttemptError::InvalidKey) | None => unreachable!("handled in the loop"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::WakeMethod;
    use crate::wol::tests::{FakeSender, test_device};
    use std::collections::VecDeque;

    /// Attempt results from a script of (how long the attempt takes, result); when
    /// the script is used up, every attempt fails to connect after 3 s. Records the
    /// start time of each attempt.
    struct FakeAttempt<T> {
        start: Instant,
        script: VecDeque<(u64, Result<T, AttemptError>)>,
        attempts: Vec<u128>,
    }

    impl<T> FakeAttempt<T> {
        fn new(script: Vec<(u64, Result<T, AttemptError>)>) -> Self {
            FakeAttempt {
                start: Instant::now(),
                script: script.into(),
                attempts: Vec::new(),
            }
        }

        async fn next(&mut self) -> Result<T, AttemptError> {
            self.attempts.push(self.start.elapsed().as_millis());
            let (millis, result) = self.script.pop_front().unwrap_or((
                3000,
                Err(AttemptError::Connecting(SsapError::ConnectTimeout)),
            ));
            sleep(Duration::from_millis(millis)).await;
            result
        }
    }

    impl PowerOnAttempt for FakeAttempt<OnConnection> {
        async fn attempt(&mut self) -> Result<OnConnection, AttemptError> {
            self.next().await
        }
    }

    impl OffAttempt for FakeAttempt<OffReply> {
        async fn attempt(&mut self) -> Result<OffReply, AttemptError> {
            self.next().await
        }
    }

    fn refused() -> AttemptError {
        AttemptError::Connecting(SsapError::Connect(
            std::io::ErrorKind::ConnectionRefused.into(),
        ))
    }

    fn on() -> Result<OnConnection, AttemptError> {
        Ok(OnConnection::PoweredOn(json!({"state": "Active"})))
    }

    fn device() -> Device {
        Device {
            wake_method: WakeMethod::NetworkBroadcast,
            ..test_device()
        }
    }

    fn sender() -> FakeSender {
        FakeSender {
            start: Some(Instant::now()),
            ..FakeSender::default()
        }
    }

    fn packet_times(sender: &FakeSender) -> Vec<u128> {
        sender.sent.iter().map(|(t, _, _)| t.as_millis()).collect()
    }

    #[tokio::test(start_paused = true)]
    async fn stops_sending_when_the_tv_is_on() {
        let mut sender = sender();
        let mut attempt =
            FakeAttempt::new(vec![(0, Err(refused())), (0, Err(refused())), (0, on())]);
        let outcome = power_on_with(
            &device(),
            Duration::from_secs(40),
            &mut sender,
            &mut attempt,
        )
        .await;
        assert_eq!(
            outcome,
            PowerOnOutcome::PoweredOn(json!({"state": "Active"}))
        );
        // first retry after 50 ms, then 2 s apart because attempts fail at once
        assert_eq!(attempt.attempts, [0, 50, 2050]);
        // packets at 200 ms and 1200 ms, none after the TV was on at 2050 ms
        assert_eq!(packet_times(&sender), [200, 1200]);
    }

    /// One deadline (plan.md M5 decision): a slow attempt is cut off at timeout + 1 s.
    #[tokio::test(start_paused = true)]
    async fn slow_attempts_retry_quickly_until_the_deadline() {
        let mut sender = sender();
        let mut attempt = FakeAttempt::<OnConnection>::new(vec![]);
        let start = Instant::now();
        let outcome = power_on_with(
            &device(),
            Duration::from_secs(10),
            &mut sender,
            &mut attempt,
        )
        .await;
        assert_eq!(outcome, PowerOnOutcome::Failed);
        // each attempt times out after 3 s; the next one starts 50 ms later
        assert_eq!(attempt.attempts, [0, 3050, 6100, 9150]);
        assert_eq!(start.elapsed().as_millis(), 11000);
        // packets every second for 10 s
        assert_eq!(
            packet_times(&sender),
            [200, 1200, 2200, 3200, 4200, 5200, 6200, 7200, 8200, 9200]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn retry_limit_can_end_before_timeout() {
        let mut sender = FakeSender::default();
        // every attempt is refused at once; timeout 5 s allows 5 / 2 = 2 retries
        let mut attempt = FakeAttempt::new((0..10).map(|_| (0, Err(refused()))).collect());
        let start = Instant::now();
        let outcome =
            power_on_with(&device(), Duration::from_secs(5), &mut sender, &mut attempt).await;
        assert_eq!(outcome, PowerOnOutcome::Failed);
        assert_eq!(attempt.attempts, [0, 50, 2050]);
        assert_eq!(start.elapsed().as_millis(), 2050);
    }

    /// A connection that breaks after the register is retried after 50 ms.
    #[tokio::test(start_paused = true)]
    async fn lost_connection_retries_quickly() {
        let mut sender = FakeSender::default();
        let mut attempt = FakeAttempt::new(vec![
            (1500, Err(AttemptError::Lost(SsapError::Closed))),
            (2000, Err(AttemptError::Lost(SsapError::Closed))),
            (0, on()),
        ]);
        let outcome = power_on_with(
            &device(),
            Duration::from_secs(40),
            &mut sender,
            &mut attempt,
        )
        .await;
        assert!(matches!(outcome, PowerOnOutcome::PoweredOn(_)));
        assert_eq!(attempt.attempts, [0, 1550, 3600]);
    }

    #[tokio::test(start_paused = true)]
    async fn invalid_key_and_aborts_end_at_once() {
        let mut sender = FakeSender::default();
        let mut attempt = FakeAttempt::new(vec![(0, Err(AttemptError::InvalidKey))]);
        let outcome = power_on_with(
            &device(),
            Duration::from_secs(40),
            &mut sender,
            &mut attempt,
        )
        .await;
        assert_eq!(outcome, PowerOnOutcome::InvalidKey);
        assert_eq!(attempt.attempts, [0]);

        let mut attempt = FakeAttempt::new(vec![(0, Ok(OnConnection::Aborted))]);
        let outcome = power_on_with(
            &device(),
            Duration::from_secs(40),
            &mut sender,
            &mut attempt,
        )
        .await;
        assert_eq!(outcome, PowerOnOutcome::Failed);
        assert_eq!(attempt.attempts, [0]);
    }

    fn off_reply() -> Result<OffReply, AttemptError> {
        Ok(OffReply {
            acted: true,
            frame: json!({"type": "response"}),
        })
    }

    #[tokio::test(start_paused = true)]
    async fn off_tries_three_times_50_ms_apart() {
        let mut attempt = FakeAttempt::<OffReply>::new(vec![
            (
                1000,
                Err(AttemptError::Connecting(SsapError::ConnectTimeout)),
            ),
            (
                1000,
                Err(AttemptError::Connecting(SsapError::ConnectTimeout)),
            ),
            (
                1000,
                Err(AttemptError::Connecting(SsapError::ConnectTimeout)),
            ),
        ]);
        assert!(matches!(
            off_with(&mut attempt).await,
            OffOutcome::Unreachable
        ));
        assert_eq!(attempt.attempts, [0, 1050, 2100]);

        let mut attempt = FakeAttempt::new(vec![(0, Err(refused())), (0, off_reply())]);
        assert!(matches!(off_with(&mut attempt).await, OffOutcome::Reply(_)));
        assert_eq!(attempt.attempts, [0, 50]);
    }

    /// Connected (or TLS answered) but failed: an error with the reason, not "off".
    #[tokio::test(start_paused = true)]
    async fn off_failures_after_connecting_keep_their_reason() {
        let mut attempt = FakeAttempt::<OffReply>::new(vec![
            (0, Err(refused())),
            (0, Err(refused())),
            (0, Err(AttemptError::Lost(SsapError::ReplyTimeout))),
        ]);
        let outcome = off_with(&mut attempt).await;
        assert!(matches!(
            outcome,
            OffOutcome::Failed(SsapError::ReplyTimeout)
        ));

        let mut attempt = FakeAttempt::<OffReply>::new(vec![(0, Err(AttemptError::InvalidKey))]);
        assert!(matches!(
            off_with(&mut attempt).await,
            OffOutcome::InvalidKey
        ));
        assert_eq!(attempt.attempts, [0]);
    }

    #[test]
    fn state_and_processing() {
        let reply = json!({"type": "response", "payload": {"state": "Active", "processing": ""}});
        assert_eq!(power_state(&reply), Some("Active"));
        assert!(is_processing(&reply));
        let error = json!({"type": "error", "payload": {"state": "Active"}});
        assert_eq!(power_state(&error), None);
        assert!(!is_processing(&json!({"payload": {"state": "Active"}})));
    }
}
