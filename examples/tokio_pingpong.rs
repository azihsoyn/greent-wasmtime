//! Baseline without Wasm: the same pingpong as guests/stress, as plain tokio tasks.
//! If this shows the same worker-count curve, the curve comes from tokio or the
//! hardware rather than from greent.
//!
//! Usage: tokio_pingpong <workers> <pairs> <rounds>

use std::time::Instant;

use tokio::sync::mpsc;

fn main() {
    let args: Vec<u64> = std::env::args().skip(1).map(|a| a.parse().expect("number")).collect();
    let [workers, pairs, rounds] = args[..] else {
        panic!("usage: tokio_pingpong <workers> <pairs> <rounds>");
    };
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(workers as usize)
        .build()
        .unwrap();
    let started = Instant::now();
    rt.block_on(async {
        let mut handles = Vec::new();
        for _ in 0..pairs {
            let (to_b, mut from_a) = mpsc::channel::<u64>(1);
            let (to_a, mut from_b) = mpsc::channel::<u64>(1);
            handles.push(tokio::spawn(async move {
                for i in 0..rounds {
                    to_b.send(i).await.unwrap();
                    assert_eq!(from_b.recv().await, Some(i));
                }
            }));
            handles.push(tokio::spawn(async move {
                while let Some(v) = from_a.recv().await {
                    to_a.send(v).await.unwrap();
                }
            }));
        }
        for h in handles {
            h.await.unwrap();
        }
    });
    println!("workers={workers} pairs={pairs} rounds={rounds} {:?}", started.elapsed());
}
