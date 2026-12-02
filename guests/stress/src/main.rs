use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Instant;

const STACK_SIZE: usize = 64 * 1024;

fn spawn<F: FnOnce() + Send + 'static>(f: F) -> thread::JoinHandle<()> {
    thread::Builder::new().stack_size(STACK_SIZE).spawn(f).expect("spawn")
}

fn arg(args: &[String], i: usize) -> u64 {
    args.get(i).and_then(|s| s.parse().ok()).unwrap_or_else(|| panic!("missing numeric arg {i}"))
}

/// N threads each bump a shared Mutex once.
fn spawn_many(n: u64) {
    let counter = Arc::new(Mutex::new(0u64));
    let handles: Vec<_> = (0..n)
        .map(|_| {
            let c = counter.clone();
            spawn(move || *c.lock().unwrap() += 1)
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    assert_eq!(*counter.lock().unwrap(), n);
}

/// R rounds of `spawn_many(n)`: keeps spawning long enough to profile.
fn spawn_rounds(n: u64, rounds: u64) {
    for _ in 0..rounds {
        spawn_many(n);
    }
}

/// P pairs bounce a token M round trips through rendezvous channels.
fn pingpong(pairs: u64, rounds: u64) {
    let handles: Vec<_> = (0..pairs)
        .flat_map(|_| {
            let (to_b, from_a) = mpsc::sync_channel::<u64>(0);
            let (to_a, from_b) = mpsc::sync_channel::<u64>(0);
            let a = spawn(move || {
                for i in 0..rounds {
                    to_b.send(i).unwrap();
                    assert_eq!(from_b.recv().unwrap(), i);
                }
            });
            let b = spawn(move || {
                for v in from_a {
                    to_a.send(v).unwrap();
                }
            });
            [a, b]
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
}

/// P pairs: A asks R times; B answers only even rounds. A waits without a
/// timeout on even rounds and with a 200 µs timeout on odd ones, which must
/// time out. Exercises timed waits mixed with wakeups.
fn timeouts(pairs: u64, rounds: u64) {
    let handles: Vec<_> = (0..pairs)
        .flat_map(|_| {
            let (to_b, from_a) = mpsc::channel::<u64>();
            let (to_a, from_b) = mpsc::channel::<u64>();
            let a = spawn(move || {
                let mut answered = 0;
                for i in 0..rounds {
                    to_b.send(i).unwrap();
                    if i % 2 == 0 {
                        assert_eq!(from_b.recv().unwrap(), i);
                        answered += 1;
                    } else {
                        match from_b.recv_timeout(std::time::Duration::from_micros(200)) {
                            Err(mpsc::RecvTimeoutError::Timeout) => {}
                            other => panic!("odd round {i}: expected a timeout, got {other:?}"),
                        }
                    }
                }
                assert_eq!(answered, rounds.div_ceil(2));
            });
            let b = spawn(move || {
                for v in from_a {
                    if v % 2 == 0 {
                        to_a.send(v).unwrap();
                    }
                }
            });
            [a, b]
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
}

/// One thread computes for CPU_ITERS iterations while a pingpong pair does
/// ROUNDS round trips; reports how long the pair took. Without preemption on
/// a single worker, the pair cannot run until the compute thread finishes.
fn starve(cpu_iters: u64, rounds: u64) {
    let hog = spawn(move || {
        let mut x = 1u64;
        for i in 0..cpu_iters {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(i);
        }
        std::hint::black_box(x);
    });
    let started = Instant::now();
    pingpong(1, rounds);
    let pair = started.elapsed();
    hog.join().unwrap();
    println!("starve pair_done_after={pair:?} total={:?}", started.elapsed());
}

/// T threads do W iterations of pure arithmetic each.
fn cpu(threads: u64, work: u64) {
    let handles: Vec<_> = (0..threads)
        .map(|t| {
            spawn(move || {
                let mut x = t;
                for i in 0..work {
                    x = x.wrapping_mul(6364136223846793005).wrapping_add(i);
                }
                std::hint::black_box(x);
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
}

fn mix(seed: u64, k: u64) -> u64 {
    (seed ^ k.wrapping_mul(0x9e37_79b9_7f4a_7c15)).wrapping_mul(0xbf58_476d_1ce4_e5b9).rotate_left(k as u32 + 7)
}

/// T threads each sleep ROUNDS times for 3 ms while holding values computed
/// before the sleep, then check them. A host's native frames keep those values
/// across the call, so a parked thread whose stack the runtime moved out and
/// back (greent's stack compaction) must get every one of them back intact.
fn sleepers(threads: u64, rounds: u64) {
    let handles: Vec<_> = (0..threads)
        .map(|t| {
            spawn(move || {
                for r in 0..rounds {
                    let seed = std::hint::black_box(t << 32 | r);
                    let v = [mix(seed, 1), mix(seed, 2), mix(seed, 3), mix(seed, 4), mix(seed, 5), mix(seed, 6)];
                    thread::sleep(std::time::Duration::from_millis(3));
                    let again = std::hint::black_box(t << 32 | r);
                    for (k, &x) in v.iter().enumerate() {
                        assert_eq!(x, mix(again, k as u64 + 1), "thread {t} round {r} value {k}");
                    }
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
}

/// Recursion depth for `deepstack`: about 40 KiB of guest stack.
const DEEP: u64 = 64;
const FRAME_WORDS: usize = 64;

/// One frame whose array lives in the guest's linear memory (its address
/// escapes), checked after everything below it has returned. Waits at the
/// bottom when `wait_at_bottom`.
#[inline(never)]
fn deep(depth: u64, seed: u64, wait_at_bottom: bool) -> u64 {
    let mut frame = [0u64; FRAME_WORDS];
    for (k, x) in frame.iter_mut().enumerate() {
        *x = mix(seed ^ depth, k as u64);
    }
    std::hint::black_box(&mut frame);
    let below = if depth > 0 {
        deep(depth - 1, seed, wait_at_bottom)
    } else {
        if wait_at_bottom {
            thread::sleep(std::time::Duration::from_millis(3));
        }
        0
    };
    std::hint::black_box(&mut frame);
    for (k, &x) in frame.iter().enumerate() {
        assert_eq!(x, mix(seed ^ depth, k as u64), "frame at depth {depth} word {k}");
    }
    below.wrapping_add(frame[1])
}

thread_local! {
    /// Lives in the thread's TLS block, right above its stack.
    static MINE: std::cell::Cell<[u64; 8]> = const { std::cell::Cell::new([0; 8]) };
}

fn check_tls(t: u64) {
    let want: [u64; 8] = std::array::from_fn(|k| mix(t, 100 + k as u64));
    assert_eq!(MINE.with(|m| m.get()), want, "thread {t}: thread-local data changed");
}

/// Threads that wait with live data in their guest stacks, after deep calls
/// have left pages below the stack pointer, and at the bottom of a deep call.
/// greent returns the pages below a waiting thread's stack pointer to the OS;
/// everything above it, and every thread's TLS block, must survive.
fn deepstack(threads: u64, rounds: u64) {
    let handles: Vec<_> = (0..threads)
        .map(|t| {
            spawn(move || {
                MINE.with(|m| m.set(std::array::from_fn(|k| mix(t, 100 + k as u64))));
                for r in 0..rounds {
                    let seed = std::hint::black_box(t << 32 | r);
                    check_tls(t);
                    deep(DEEP, seed, false);
                    let mut v = [0u64; FRAME_WORDS];
                    for (k, x) in v.iter_mut().enumerate() {
                        *x = mix(seed, k as u64);
                    }
                    std::hint::black_box(&mut v);
                    // Long enough for the compactor to run on a busy CI machine.
                    thread::sleep(std::time::Duration::from_millis(20));
                    std::hint::black_box(&mut v);
                    for (k, &x) in v.iter().enumerate() {
                        assert_eq!(x, mix(seed, k as u64), "thread {t} round {r} word {k}");
                    }
                    deep(DEEP, !seed, true);
                    check_tls(t);
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
}

/// A spawned thread executes `unreachable` in a named function, so the
/// host's report can be checked for the backtrace (scripts/check.sh).
#[inline(never)]
fn trap_in_thread() -> ! {
    core::arch::wasm32::unreachable()
}

fn trap() {
    spawn(|| trap_in_thread()).join().unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let started = Instant::now();
    match args.get(1).map(String::as_str) {
        Some("spawn") => spawn_many(arg(&args, 2)),
        Some("spawnloop") => spawn_rounds(arg(&args, 2), arg(&args, 3)),
        Some("pingpong") => pingpong(arg(&args, 2), arg(&args, 3)),
        Some("cpu") => cpu(arg(&args, 2), arg(&args, 3)),
        Some("timeouts") => timeouts(arg(&args, 2), arg(&args, 3)),
        Some("starve") => starve(arg(&args, 2), arg(&args, 3)),
        Some("sleepers") => sleepers(arg(&args, 2), arg(&args, 3)),
        Some("deepstack") => deepstack(arg(&args, 2), arg(&args, 3)),
        Some("trap") => trap(),
        _ => panic!("usage: stress spawn N | spawnloop N ROUNDS | pingpong PAIRS ROUNDS | cpu THREADS WORK | timeouts PAIRS ROUNDS | sleepers THREADS ROUNDS | deepstack THREADS ROUNDS | trap"),
    }
    println!("{} {:?}", args[1..].join(" "), started.elapsed());
}
