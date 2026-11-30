//! guests/wat/pingpong.wat re-written as plain tokio tasks that park through
//! greent's Parker: the same wait/notify protocol and addresses, minus Wasm,
//! fibers and host calls. Separates the Parker's cost from the Wasm side's.
//!
//! Usage: parker_pingpong <workers> <pairs> <rounds>

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

use greent_wasmtime::parker::{Parker, WaiterHandle};

const SHARDS: usize = 1024;
/// Same addresses as the WAT guest: turn words start at byte 128, 128 bytes apart.
const TURN_BASE: u64 = 128;
const TURN_STRIDE: u64 = 128;

fn main() {
    let args: Vec<u64> = std::env::args().skip(1).map(|a| a.parse().expect("number")).collect();
    let [workers, pairs, rounds] = args[..] else {
        panic!("usage: parker_pingpong <workers> <pairs> <rounds>");
    };
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(workers as usize)
        .enable_all()
        .build()
        .unwrap();
    let parker = Arc::new(Parker::new(SHARDS));
    let turns: Arc<Vec<AtomicU32>> = Arc::new((0..pairs).map(|_| AtomicU32::new(0)).collect());
    let started = Instant::now();
    rt.block_on(async {
        let mut handles = Vec::new();
        for pair in 0..pairs {
            for me in 0..2u32 {
                let (parker, turns) = (parker.clone(), turns.clone());
                handles.push(tokio::spawn(async move {
                    let turn = &turns[pair as usize];
                    let waiter = WaiterHandle::new();
                    let addr = TURN_BASE + pair * TURN_STRIDE;
                    for _ in 0..rounds {
                        loop {
                            let v = turn.load(Ordering::SeqCst);
                            if v == me {
                                break;
                            }
                            parker.wait(waiter.get(), addr, || turn.load(Ordering::SeqCst) == v, None).await;
                        }
                        turn.store(me ^ 1, Ordering::SeqCst);
                        parker.notify(addr, 1);
                    }
                }));
            }
        }
        for h in handles {
            h.await.unwrap();
        }
    });
    println!("workers={workers} pairs={pairs} rounds={rounds} {:?}", started.elapsed());
}
