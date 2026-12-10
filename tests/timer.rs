//! Timers (`src/timer.rs`): a sleep never ends early, ends within the slack
//! plus scheduling noise, and a dropped sleep wakes nobody, both for short
//! timeouts (straight into the heap) and long ones (through `incoming`).

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant};

use greent_wasmtime::timer;

/// How late a sleep may end: the slack (at most 1 ms) plus a loaded machine.
const LATE: Duration = Duration::from_millis(30);
/// A few sleeps past LATE are tolerated; a missed wake makes many sleeps
/// late, or one very late.
const LATE_SHARE: f64 = 0.05;
const VERY_LATE: Duration = Duration::from_millis(500);
/// The OS sleep `OsStalls` measures with.
const OS_TICK: Duration = Duration::from_millis(1);

/// A sleep that ended more than LATE late.
struct Late {
    what: String,
    start: Instant,
    end: Instant,
    /// How long past its deadline it ended.
    over: Duration,
}

impl Late {
    fn new(what: String, start: Instant, d: Duration) -> Late {
        let end = Instant::now();
        Late { what, start, end, over: end - start - d }
    }
}

/// How late the OS's own sleeps end meanwhile: a CI machine sometimes stalls
/// every thread for tens of milliseconds at once, and a timer cannot do better
/// than the OS. Each record is when an OS sleep began and how late it ended.
struct OsStalls {
    stop: Arc<AtomicBool>,
    records: Arc<Mutex<Vec<(Instant, Duration)>>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl OsStalls {
    fn start() -> OsStalls {
        let (stop, records) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(Vec::new())));
        let (s, r) = (stop.clone(), records.clone());
        let thread = std::thread::spawn(move || {
            while !s.load(Ordering::Relaxed) {
                let began = Instant::now();
                std::thread::sleep(OS_TICK);
                let over = began.elapsed().saturating_sub(OS_TICK);
                if over > LATE / 4 {
                    r.lock().unwrap().push((began, over));
                }
            }
        });
        OsStalls { stop, records, thread: Some(thread) }
    }

    /// Fails if more than LATE_SHARE of the `total` sleeps were late,
    /// counting only those that no OS stall during them explains.
    fn check(mut self, late: Vec<Late>, total: usize) {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.take().unwrap().join().unwrap();
        let stalls = self.records.lock().unwrap();
        let unexplained: Vec<String> = late
            .into_iter()
            .filter(|l| !stalls.iter().any(|&(at, over)| at >= l.start && at <= l.end && over + LATE >= l.over))
            .map(|l| l.what)
            .collect();
        assert!(
            (unexplained.len() as f64) <= LATE_SHARE * total as f64,
            "{} of {total} sleeps ended more than {LATE:?} late with no OS stall to explain it: {unexplained:?} \
             (OS stalls: {stalls:?})",
            unexplained.len()
        );
    }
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
    let stalls = OsStalls::start();
    let threads: Vec<_> = (0..40)
        .map(|i| {
            let d = durations[i % durations.len()];
            std::thread::spawn(move || -> Option<Late> {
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
                (took >= d + LATE).then(|| Late::new(format!("{d:?} took {took:?}"), start, d))
            })
        })
        .collect();
    let n = threads.len();
    let late: Vec<Late> = threads.into_iter().filter_map(|t| t.join().unwrap()).collect();
    stalls.check(late, n);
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
    let stalls = OsStalls::start();
    let threads: Vec<_> = (0..8)
        .map(|i| {
            std::thread::spawn(move || -> Vec<Late> {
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
                        late.push(Late::new(format!("round {round}: {d:?} took {took:?}"), start, d));
                    }
                }
                late
            })
        })
        .collect();
    let n = threads.len() * ROUNDS as usize;
    let late: Vec<Late> = threads.into_iter().flat_map(|t| t.join().unwrap()).collect();
    stalls.check(late, n);
}
