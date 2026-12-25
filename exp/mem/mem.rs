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
