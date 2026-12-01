//! Load generator for echo servers (guests/net-echo, guests/cbench echo):
//! opens CONNS connections and keeps all of them open, then every connection
//! sends SIZE bytes and reads the echo back, all at once.
//!
//! usage: cargo run --release --example echo_load -- ADDR CONNS [SIZE] [SOURCES]
//! SOURCES > 1 spreads connections over source addresses 127.0.0.1..=127.0.0.N
//! (Linux routes all of 127/8 to loopback), because one source address runs
//! out of ephemeral ports at about 28,000 connections.
//! ECHO_LOAD_HOLD_MS keeps every connection open and idle that long before
//! the echo starts (to measure the server's memory per connection).

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream};
use tokio::sync::Semaphore;

/// Connects in flight at once: more than the server's listen backlog (128 on
/// macOS) only makes SYNs get dropped and retried after a second.
const CONNECT_CONCURRENCY: usize = 100;
const CONNECT_RETRIES: u32 = 20;

async fn connect(addr: SocketAddr, source: Option<Ipv4Addr>) -> std::io::Result<TcpStream> {
    let mut last = None;
    for attempt in 0..CONNECT_RETRIES {
        let socket = TcpSocket::new_v4()?;
        if let Some(ip) = source {
            socket.bind(SocketAddr::new(IpAddr::V4(ip), 0))?;
        }
        match socket.connect(addr).await {
            Ok(s) => return Ok(s),
            Err(e) => {
                last = Some(e);
                tokio::time::sleep(Duration::from_millis(10 << attempt.min(6))).await;
            }
        }
    }
    Err(last.unwrap())
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let addr: SocketAddr = args.get(1).expect("usage: echo_load ADDR CONNS [SIZE] [SOURCES]").parse().unwrap();
    let conns: usize = args.get(2).map_or(1000, |a| a.parse().unwrap());
    let size: usize = args.get(3).map_or(1000, |a| a.parse().unwrap());
    let sources: u8 = args.get(4).map_or(1, |a| a.parse().unwrap());

    let started = Instant::now();
    let gate = Arc::new(Semaphore::new(CONNECT_CONCURRENCY));
    let connecting: Vec<_> = (0..conns)
        .map(|i| {
            let gate = gate.clone();
            let source = (sources > 1).then(|| Ipv4Addr::new(127, 0, 0, 1 + (i % sources as usize) as u8));
            tokio::spawn(async move {
                let _permit = gate.acquire().await.unwrap();
                connect(addr, source).await
            })
        })
        .collect();
    let mut streams = Vec::with_capacity(conns);
    for c in connecting {
        streams.push(c.await.unwrap().expect("connect"));
    }
    let connected = started.elapsed();
    if let Ok(ms) = std::env::var("ECHO_LOAD_HOLD_MS") {
        eprintln!("holding {conns} connections");
        tokio::time::sleep(Duration::from_millis(ms.parse().unwrap())).await;
    }

    let echo_started = Instant::now();
    let tasks: Vec<_> = streams
        .into_iter()
        .enumerate()
        .map(|(i, s)| {
            tokio::spawn(async move {
                let payload: Vec<u8> = (0..size).map(|k| ((i + k) % 251) as u8).collect();
                let (mut r, mut w) = s.into_split();
                let send = {
                    let payload = payload.clone();
                    tokio::spawn(async move {
                        w.write_all(&payload).await.unwrap();
                        w.shutdown().await.unwrap();
                    })
                };
                let mut got = Vec::with_capacity(size);
                r.read_to_end(&mut got).await.unwrap();
                send.await.unwrap();
                got == payload
            })
        })
        .collect();
    let mut ok = 0;
    for t in tasks {
        ok += usize::from(t.await.unwrap());
    }
    let echoed = echo_started.elapsed();
    println!(
        "echo {} connections={conns} ok={ok} size={size} connect={connected:.2?} echo={echoed:.2?}",
        if ok == conns { "ok" } else { "FAILED" }
    );
    if ok != conns {
        std::process::exit(1);
    }
}
