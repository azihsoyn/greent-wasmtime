//! Timers (`src/timer.rs`): a sleep never ends early, ends within the slack
//! plus scheduling noise, and a dropped sleep wakes nobody, both for short
//! timeouts (straight into the heap) and long ones (through `incoming`).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant};

use greent_wasmtime::timer;

/// How late a sleep may end: the slack (at most 1 ms) plus a loaded machine.
const LATE: Duration = Duration::from_millis(30);
/// A CI machine sometimes stalls every thread for tens of milliseconds at
/// once, so a few sleeps past LATE are tolerated; a missed wake makes many
/// sleeps late, or one very late.
const LATE_SHARE: f64 = 0.05;
const VERY_LATE: Duration = Duration::from_millis(500);

/// Fails if more than LATE_SHARE of `late` out of `total` sleeps were late.
fn check_late(late: &[String], total: usize) {
    assert!(
        (late.len() as f64) <= LATE_SHARE * total as f64,
        "{} of {total} sleeps ended more than {LATE:?} late: {late:?}",
        late.len()
    );
}

struct Count(AtomicUsize, std::thread::Thread);

impl Wake for Count {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
        self.1.unpark();
    }
}

fn poll_once(sleep: &mut timer::Sleep, waker: &Waker) -> Poll<()> {
    std::pin::Pin::new(sleep).poll(&mut Context::from_waker(waker))
}

use std::future::Future;

#[test]
fn sleeps_end_on_time() {
    let durations = [
        Duration::from_micros(100),
        Duration::from_micros(1500),
        Duration::from_millis(3),
        Duration::from_millis(20),
        Duration::from_millis(80),
    ];
    let threads: Vec<_> = (0..40)
        .map(|i| {
            let d = durations[i % durations.len()];
            std::thread::spawn(move || -> Option<String> {
                let count = Arc::new(Count(AtomicUsize::new(0), std::thread::current()));
                let waker = Waker::from(count.clone());
                let start = Instant::now();
                let mut sleep = timer::sleep(d);
                while poll_once(&mut sleep, &waker).is_pending() {
                    std::thread::park_timeout(Duration::from_millis(200));
                }
                let took = start.elapsed();
                assert!(took >= d, "{d:?} sleep ended after {took:?}");
                assert!(took < d + VERY_LATE, "{d:?} sleep ended after {took:?}");
                assert!(count.0.load(Ordering::SeqCst) >= 1, "{d:?} sleep ended without a wake");
                (took >= d + LATE).then(|| format!("{d:?} took {took:?}"))
            })
        })
        .collect();
    let n = threads.len();
    let late: Vec<String> = threads.into_iter().filter_map(|t| t.join().unwrap()).collect();
    check_late(&late, n);
}

#[test]
fn dropped_sleeps_wake_nobody() {
    let count = Arc::new(Count(AtomicUsize::new(0), std::thread::current()));
    let waker = Waker::from(count.clone());
    // Sleeps dropped at or after their deadline: the thread may have been
    // descheduled between the poll and the drop, and the timer rightly woke
    // the task of a sleep that was still there.
    let mut late = 0;
    for d in [Duration::from_micros(500), Duration::from_millis(5), Duration::from_millis(15)] {
        for _ in 0..1000 {
            let start = Instant::now();
            let mut sleep = timer::sleep(d);
            assert!(poll_once(&mut sleep, &waker).is_pending());
            drop(sleep);
            if start.elapsed() >= d {
                late += 1;
            }
        }
    }
    // Past every deadline and the timer threads' next passes.
    std::thread::sleep(Duration::from_millis(60));
    let woken = count.0.load(Ordering::SeqCst);
    assert!(woken <= late, "{woken} dropped sleeps woke their task ({late} dropped at or past their deadline)");
}

/// Bursts of sleeps from several threads while the timer thread is busy
/// waking the previous burst: a new entry must not be missed while the timer
/// thread is between looking at its queues and going to sleep.
#[test]
fn bursts_while_the_timer_thread_is_awake() {
    const ROUNDS: u64 = 150;
    let threads: Vec<_> = (0..8)
        .map(|i| {
            std::thread::spawn(move || -> Vec<String> {
                let count = Arc::new(Count(AtomicUsize::new(0), std::thread::current()));
                let waker = Waker::from(count.clone());
                let mut late = Vec::new();
                for round in 0..ROUNDS {
                    // Short and long timeouts, so both the heap and `incoming` see traffic.
                    let d = Duration::from_micros(if (round + i) % 3 == 0 { 300 } else { 3000 + 100 * (round % 7) });
                    let start = Instant::now();
                    let mut sleep = timer::sleep(d);
                    while poll_once(&mut sleep, &waker).is_pending() {
                        std::thread::park_timeout(Duration::from_millis(500));
                    }
                    let took = start.elapsed();
                    assert!(took < d + VERY_LATE, "round {round}: {d:?} sleep ended after {took:?}");
                    if took >= d + LATE {
                        late.push(format!("round {round}: {d:?} took {took:?}"));
                    }
                }
                late
            })
        })
        .collect();
    let n = threads.len() * ROUNDS as usize;
    let late: Vec<String> = threads.into_iter().flat_map(|t| t.join().unwrap()).collect();
    check_late(&late, n);
}
