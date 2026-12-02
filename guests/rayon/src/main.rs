//! rayon on greent: data-parallel iterators, join, scope, broadcast and a
//! second thread pool, each checked against a sequential answer.
//! usage: rayon_guest [ROUNDS]   (pool size: RAYON_NUM_THREADS, default 1 on WASI)

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use rayon::prelude::*;

const N: u64 = 2_000_000;
const SORT_LEN: u32 = 500_000;
const FIB_N: u64 = 27;
const FIB_ANSWER: u64 = 196_418;
const FIB_SEQUENTIAL_BELOW: u64 = 15;
const SCOPE_TASKS: usize = 1000;
const SECOND_POOL_THREADS: usize = 3;

fn fib(n: u64) -> u64 {
    if n < FIB_SEQUENTIAL_BELOW {
        return if n < 2 { n } else { fib(n - 1) + fib(n - 2) };
    }
    let (a, b) = rayon::join(|| fib(n - 1), || fib(n - 2));
    a + b
}

fn round(seed: u64) {
    let sum: u64 = (0..N).into_par_iter().map(|x| (x ^ seed) % 7).sum();
    assert_eq!(sum, (0..N).map(|x| (x ^ seed) % 7).sum::<u64>());

    let mut v: Vec<u32> = (0..SORT_LEN).map(|i| i.wrapping_mul(2_654_435_761) ^ seed as u32).collect();
    let mut want = v.clone();
    want.sort_unstable();
    v.par_sort_unstable();
    assert_eq!(v, want);

    assert_eq!(fib(FIB_N), FIB_ANSWER);

    let mut slots = vec![0u64; SCOPE_TASKS];
    rayon::scope(|s| {
        for (i, slot) in slots.iter_mut().enumerate() {
            s.spawn(move |_| *slot = i as u64 * seed);
        }
    });
    assert!(slots.iter().enumerate().all(|(i, &x)| x == i as u64 * seed));

    let seen = AtomicUsize::new(0);
    let ids = rayon::broadcast(|ctx| {
        seen.fetch_add(1, Ordering::Relaxed);
        ctx.index()
    });
    assert_eq!(ids, (0..rayon::current_num_threads()).collect::<Vec<_>>());
    assert_eq!(seen.load(Ordering::Relaxed), rayon::current_num_threads());

    // A second pool, entered from inside the global one.
    let pool = rayon::ThreadPoolBuilder::new().num_threads(SECOND_POOL_THREADS).build().unwrap();
    let nested: u64 = (0..8u64)
        .into_par_iter()
        .map(|k| pool.install(|| (0..N / 8).into_par_iter().map(|x| x * k).sum::<u64>()))
        .sum();
    let m = N / 8;
    assert_eq!(nested, (0..8u64).sum::<u64>() * (m * (m - 1) / 2));
}

fn main() {
    let rounds: u64 = std::env::args().nth(1).map_or(3, |a| a.parse().expect("ROUNDS"));
    let started = Instant::now();
    for r in 0..rounds {
        round(r + 1);
    }
    println!("rayon threads={} rounds={rounds} {:.2?}", rayon::current_num_threads(), started.elapsed());
}
