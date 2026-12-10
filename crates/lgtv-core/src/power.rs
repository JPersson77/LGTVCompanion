//! Powering TVs on.
//!
//! Milestone M2: Wake-on-LAN plus a temporary "does the TV answer?" check, which is
//! a plain TCP connect to the SSAP port. M5 replaces the check with the service's
//! full logic (register, getPowerState, unblank / Active Standby toggle).

use crate::config::Device;
use crate::wol::{self, PacketSender, UdpSender};
use std::time::Duration;
use tokio::net::TcpStream;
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
/// Wait before retrying when the last attempt started less than this long ago.
// Port of: web_os_client.cpp TIMER_RETRY_WAIT
pub const RETRY_WAIT: Duration = Duration::from_millis(2000);
/// Wait before retrying when the last attempt took longer than `RETRY_WAIT`.
// Port of: web_os_client.cpp onError() (expires_after 50 ms)
const QUICK_RETRY: Duration = Duration::from_millis(50);

/// How a power-on attempt ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerOnOutcome {
    /// M2: a TCP connection to the TV's SSAP port succeeded.
    Answered,
    /// The TV didn't answer before the timeout or the retry limit.
    TimedOut,
}

/// Wake `device` and wait until it answers, for about `timeout` (the configured
/// `PowerOnTimeOut`). Magic packets go out every second meanwhile.
pub async fn power_on(device: &Device, timeout: Duration) -> PowerOnOutcome {
    let mut sender = UdpSender::new(&device.ip);
    let mut probe = TcpProbe { device };
    power_on_with(device, timeout, &mut sender, &mut probe).await
}

/// Checks whether the TV answers. The real one is [`TcpProbe`]; tests use a fake.
pub(crate) trait Probe {
    /// One connection attempt.
    async fn tv_answers(&mut self) -> bool;
}

/// M2's temporary check: can a TCP connection to the SSAP port be opened?
struct TcpProbe<'a> {
    device: &'a Device,
}

impl Probe for TcpProbe<'_> {
    async fn tv_answers(&mut self) -> bool {
        let port = if self.device.ssl { PORT_SSL } else { PORT };
        // `timeout` wraps the connect future and gives Err if it takes too long.
        // `matches!` checks both layers: no timeout, and the connect itself succeeded.
        // The stream is dropped (closed) right away.
        let connect = TcpStream::connect((self.device.ip.as_str(), port));
        matches!(
            tokio::time::timeout(CONNECT_TIMEOUT, connect).await,
            Ok(Ok(_))
        )
    }
}

/// Run the magic-packet loop and the answer check side by side; stop both as soon
/// as the check has a result.
///
/// Port of: web_os_client.cpp startNextWork() (WORK_POWER_ON: run() + runWOL())
async fn power_on_with(
    device: &Device,
    timeout: Duration,
    sender: &mut impl PacketSender,
    probe: &mut impl Probe,
) -> PowerOnOutcome {
    let start = Instant::now();
    // `pin!` fixes the future in memory so that `select!` can poll it by reference
    // and we can keep awaiting it afterwards. (A Rust future is a state machine that
    // runs only while someone polls it, roughly like an asio handler chain.)
    let mut answer = std::pin::pin!(wait_for_answer(start, timeout, probe));
    let packets = wol::send_until(device, start, timeout, sender);
    // `select!` waits for whichever finishes first; the other one is dropped, which
    // cancels it. If the packets stop first (timeout), keep waiting for the check to
    // end, as C++ lets the running connection attempt finish.
    tokio::select! {
        outcome = &mut answer => return outcome,
        () = packets => {}
    }
    answer.await
}

/// Try to reach the TV, retrying with the service's rules, until it answers or the
/// timeout / retry limit is reached.
///
/// Port of: web_os_client.cpp onError() (WORK_POWER_ON, SOCKET_CONNECTING branch) and
/// onRetryConnection()
// PORT-NOTE: C++ compares whole seconds of wall-clock time (time(0)); this uses the
// monotonic clock, truncated to whole seconds for the same comparisons. As in C++,
// the limit of `timeout / 2` retries can end the attempt before `timeout` has passed
// (e.g. when every attempt is refused at once), and an attempt that has already
// started can run up to 3 s past the timeout.
async fn wait_for_answer(
    start: Instant,
    timeout: Duration,
    probe: &mut impl Probe,
) -> PowerOnOutcome {
    let timeout_secs = timeout.as_secs();
    let max_retries = timeout_secs / RETRY_WAIT.as_secs();
    let mut retry_count = 0;
    // C++ `timestamp_retry_` starts at 0, i.e. "long ago": the first retry is quick.
    let mut last_retry: Option<Instant> = None;
    loop {
        if probe.tv_answers().await {
            return PowerOnOutcome::Answered;
        }
        if start.elapsed().as_secs() >= timeout_secs || retry_count >= max_retries {
            // C++ logs "Finished retrying connection"
            return PowerOnOutcome::TimedOut;
        }
        let recent = last_retry.is_some_and(|t| t.elapsed().as_secs() <= RETRY_WAIT.as_secs());
        sleep(if recent { RETRY_WAIT } else { QUICK_RETRY }).await;
        retry_count += 1;
        last_retry = Some(Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::WakeMethod;
    use crate::wol::tests::{FakeSender, test_device};
    use std::collections::VecDeque;

    /// Answers from a script of (how long the attempt takes, result); when the
    /// script is used up, every attempt times out after 3 s. Records attempt times.
    struct FakeProbe {
        start: Instant,
        script: VecDeque<(u64, bool)>,
        attempts: Vec<u128>,
    }

    impl FakeProbe {
        fn new(script: &[(u64, bool)]) -> Self {
            FakeProbe {
                start: Instant::now(),
                script: script.iter().copied().collect(),
                attempts: Vec::new(),
            }
        }
    }

    impl Probe for FakeProbe {
        async fn tv_answers(&mut self) -> bool {
            self.attempts.push(self.start.elapsed().as_millis());
            let (millis, answers) = self.script.pop_front().unwrap_or((3000, false));
            sleep(Duration::from_millis(millis)).await;
            answers
        }
    }

    fn device() -> Device {
        Device {
            wake_method: WakeMethod::NetworkBroadcast,
            ..test_device()
        }
    }

    fn packet_times(sender: &FakeSender) -> Vec<u128> {
        sender.sent.iter().map(|(t, _, _)| t.as_millis()).collect()
    }

    #[tokio::test(start_paused = true)]
    async fn stops_sending_when_the_tv_answers() {
        let mut sender = FakeSender {
            start: Some(Instant::now()),
            ..FakeSender::default()
        };
        let mut probe = FakeProbe::new(&[(0, false), (0, false), (0, true)]);
        let outcome =
            power_on_with(&device(), Duration::from_secs(40), &mut sender, &mut probe).await;
        assert_eq!(outcome, PowerOnOutcome::Answered);
        // first retry after 50 ms, then 2 s apart because attempts fail at once
        assert_eq!(probe.attempts, [0, 50, 2050]);
        // packets at 200 ms and 1200 ms, none after the TV answered at 2050 ms
        assert_eq!(packet_times(&sender), [200, 1200]);
    }

    #[tokio::test(start_paused = true)]
    async fn slow_attempts_retry_quickly_until_timeout() {
        let mut sender = FakeSender {
            start: Some(Instant::now()),
            ..FakeSender::default()
        };
        let mut probe = FakeProbe::new(&[]);
        let start = Instant::now();
        let outcome =
            power_on_with(&device(), Duration::from_secs(10), &mut sender, &mut probe).await;
        assert_eq!(outcome, PowerOnOutcome::TimedOut);
        // each attempt times out after 3 s; the next one starts 50 ms later
        assert_eq!(probe.attempts, [0, 3050, 6100, 9150]);
        // the attempt started at 9.15 s is allowed to finish
        assert_eq!(start.elapsed().as_millis(), 12150);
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
        let mut probe = FakeProbe::new(&[(0, false); 10]);
        let start = Instant::now();
        let outcome =
            power_on_with(&device(), Duration::from_secs(5), &mut sender, &mut probe).await;
        assert_eq!(outcome, PowerOnOutcome::TimedOut);
        assert_eq!(probe.attempts, [0, 50, 2050]);
        assert_eq!(start.elapsed().as_millis(), 2050);
    }
}
