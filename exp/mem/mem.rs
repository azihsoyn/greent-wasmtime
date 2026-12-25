// One-thread programs whose memory grows: the time each takes, by its own clock.
use std::{collections::BTreeMap, hint::black_box, time::Instant};

struct Node(Option<Box<Node>>, Option<Box<Node>>, u64);

fn tree(depth: u32) -> Option<Box<Node>> {
    (depth > 0).then(|| Box::new(Node(tree(depth - 1), tree(depth - 1), depth as u64)))
}

fn sum(n: &Option<Box<Node>>) -> u64 {
    n.as_ref().map_or(0, |n| n.2 + sum(&n.0) + sum(&n.1))
}

fn main() {
    let what = std::env::args().nth(1).unwrap();
    let start = Instant::now();
    let result = match what.as_str() {
        "hello" => 1,
        // A big structure first, then threads that read it.
        "tree-then-threads" => {
            let t = std::sync::Arc::new(tree(20));
            let threads = (0..8).map(|_| std::thread::spawn({
                let t = t.clone();
                move || sum(&t)
            }));
            threads.collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap()).sum()
        }
        "trees-in-threads" => {
            let threads = (0..4).map(|_| std::thread::spawn(|| sum(black_box(&tree(18)))));
            threads.collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap()).sum()
        }
        "tree" => sum(black_box(&tree(20))),
        // A small allocation between about a microsecond of other work.
        "mixed" => {
            let threads = (0..4).map(|t| std::thread::spawn(move || {
                let mut x: u64 = t + 1;
                for _ in 0..20_000 {
                    let mut v = black_box(vec![x; 8]);
                    for i in 0..1000 {
                        x = x.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ i;
                    }
                    v[0] = x;
                    x ^= black_box(&v).iter().sum::<u64>() & 1;
                }
                x
            }));
            threads.collect::<Vec<_>>().into_iter().fold(0, |a, t| a ^ t.join().unwrap())
        }
        // Two threads that take turns, waiting with `yield_now`.
        "turns" | "spin-turns" => {
            let spins = if what == "turns" { 0 } else { 63 };
            static TURN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            use std::sync::atomic::Ordering::SeqCst;
            let threads = (0..2).map(|me| std::thread::spawn(move || {
                for i in 0..20_000 {
                    let mut n = 0;
                    while TURN.load(SeqCst) != i * 2 + me {
                        n += 1;
                        if n > spins {
                            n = 0;
                            std::thread::yield_now();
                        }
                    }
                    TURN.fetch_add(1, SeqCst);
                }
                1
            }));
            threads.collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap()).sum()
        }
        // Many threads that only yield.
        "yields" => {
            let threads = (0..64).map(|_| std::thread::spawn(|| {
                (0..5000).for_each(|_| std::thread::yield_now());
                1
            }));
            threads.collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap()).sum()
        }
        "vec" => {
            let mut v = Vec::new();
            for i in 0..8_000_000u64 {
                v.push(i.wrapping_mul(0x9E37_79B9_7F4A_7C15));
            }
            black_box(&v).iter().fold(0, |a, b| a ^ b)
        }
        "map" => {
            let mut m = BTreeMap::new();
            for i in 0..400_000u64 {
                m.insert(i.wrapping_mul(0x9E37_79B9_7F4A_7C15), i.to_string());
            }
            m.values().map(|s| s.len() as u64).sum()
        }
        _ => panic!(),
    };
    println!("{} {}", start.elapsed().as_nanos(), black_box(result));
}
