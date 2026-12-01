//! TCP echo server on the socket greent hands in with --tcplisten (fd 3).
//! Serves CONNECTIONS connections, one thread each, then exits.
//!   greent --tcplisten 127.0.0.1:PORT net_echo.wasm CONNECTIONS
//! Where threads cannot be spawned (a wasm32-wasip1 build), it serves the
//! connections one by one.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::fd::FromRawFd;
use std::thread;

const LISTEN_FD: i32 = 3;
/// Rust's default 2 MiB per thread would cap the server near 500 connections
/// within the default 1 GiB of guest memory.
const STACK_SIZE: usize = 64 * 1024;

fn echo(mut conn: TcpStream) -> usize {
    let mut buf = [0u8; 4096];
    let mut total = 0;
    loop {
        let n = conn.read(&mut buf).expect("read");
        if n == 0 {
            return total;
        }
        conn.write_all(&buf[..n]).expect("write");
        total += n;
    }
}

fn main() {
    let connections: usize = std::env::args().nth(1).map_or(1, |a| a.parse().unwrap());
    // SAFETY: greent puts the listening socket at fd 3 when no directory is preopened.
    let listener = unsafe { TcpListener::from_raw_fd(LISTEN_FD) };
    let mut bytes = 0;
    if thread::Builder::new().spawn(|| {}).is_ok() {
        let handles: Vec<_> = (0..connections)
            .map(|_| {
                let (conn, _) = listener.accept().expect("accept");
                thread::Builder::new().stack_size(STACK_SIZE).spawn(move || echo(conn)).expect("spawn")
            })
            .collect();
        bytes = handles.into_iter().map(|h| h.join().unwrap()).sum();
    } else {
        for _ in 0..connections {
            bytes += echo(listener.accept().expect("accept").0);
        }
    }
    println!("served connections={connections} bytes={bytes}");
}
