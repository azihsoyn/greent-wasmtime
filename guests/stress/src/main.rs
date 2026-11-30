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
        _ => panic!("usage: stress spawn N | spawnloop N ROUNDS | pingpong PAIRS ROUNDS | cpu THREADS WORK | timeouts PAIRS ROUNDS"),
    }
    println!("{} {:?}", args[1..].join(" "), started.elapsed());
}
