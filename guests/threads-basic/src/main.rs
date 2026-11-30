use std::sync::{Arc, Mutex, mpsc};
use std::thread;

const THREADS: u64 = 100;
const WORK: u64 = 100_000;

fn main() {
    let counter = Arc::new(Mutex::new(0u64));
    let (tx, rx) = mpsc::channel();
    let handles: Vec<_> = (0..THREADS)
        .map(|i| {
            let (counter, tx) = (counter.clone(), tx.clone());
            thread::spawn(move || {
                let local = (0..WORK).fold(0u64, |acc, k| acc.wrapping_add(k ^ i));
                *counter.lock().unwrap() += 1;
                tx.send(local).unwrap();
            })
        })
        .collect();
    drop(tx);
    let received = rx.iter().count();
    for h in handles {
        h.join().unwrap();
    }
    println!("threads={THREADS} received={received} counter={}", *counter.lock().unwrap());
}
