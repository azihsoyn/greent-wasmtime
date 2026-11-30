//! Renders the Mandelbrot set with a pool of std threads and writes a PGM image
//! to stdout. Rows are handed out through an atomic counter; finished rows come
//! back over a channel. The same source builds natively, so the image can be
//! compared byte for byte.
//!
//! usage: mandelbrot WIDTH HEIGHT MAX_ITER THREADS > out.pgm
//! THREADS=0 renders on the main thread without spawning (for runtimes or
//! targets without threads, e.g. wasm32-wasip1).

use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Instant;

const STACK_SIZE: usize = 256 * 1024;
const X_RANGE: (f64, f64) = (-2.2, 0.8);
const Y_RANGE: (f64, f64) = (-1.2, 1.2);

fn arg(args: &[String], i: usize, name: &str) -> usize {
    args.get(i).and_then(|s| s.parse().ok()).unwrap_or_else(|| {
        eprintln!("usage: mandelbrot WIDTH HEIGHT MAX_ITER THREADS > out.pgm (missing {name})");
        std::process::exit(2)
    })
}

/// Escape time of one point, mapped to a gray level.
fn shade(cx: f64, cy: f64, max_iter: usize) -> u8 {
    let (mut x, mut y) = (0.0f64, 0.0f64);
    for i in 0..max_iter {
        let (x2, y2) = (x * x, y * y);
        if x2 + y2 > 4.0 {
            return (255 * i / max_iter) as u8;
        }
        y = 2.0 * x * y + cy;
        x = x2 - y2 + cx;
    }
    255
}

fn render_row(row: usize, width: usize, height: usize, max_iter: usize) -> Vec<u8> {
    let cy = Y_RANGE.0 + (Y_RANGE.1 - Y_RANGE.0) * row as f64 / height as f64;
    (0..width)
        .map(|col| {
            let cx = X_RANGE.0 + (X_RANGE.1 - X_RANGE.0) * col as f64 / width as f64;
            shade(cx, cy, max_iter)
        })
        .collect()
}

/// FNV-1a, to compare images without diffing files.
fn fnv1a(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (width, height) = (arg(&args, 1, "WIDTH"), arg(&args, 2, "HEIGHT"));
    let (max_iter, threads) = (arg(&args, 3, "MAX_ITER"), arg(&args, 4, "THREADS"));

    let started = Instant::now();
    if threads == 0 {
        let image: Vec<u8> = (0..height).flat_map(|row| render_row(row, width, height, max_iter)).collect();
        let elapsed = started.elapsed();
        let mut out = std::io::stdout().lock();
        write!(out, "P5\n{width} {height}\n255\n").unwrap();
        out.write_all(&image).unwrap();
        eprintln!(
            "mandelbrot {width}x{height} max_iter={max_iter} threads=0 render={elapsed:?} fnv1a={:016x}",
            fnv1a(&image)
        );
        return;
    }
    let next_row = Arc::new(AtomicUsize::new(0));
    let (tx, rx) = mpsc::channel::<(usize, usize, Vec<u8>)>();
    let workers: Vec<_> = (0..threads)
        .map(|id| {
            let (next_row, tx) = (next_row.clone(), tx.clone());
            thread::Builder::new()
                .stack_size(STACK_SIZE)
                .spawn(move || loop {
                    let row = next_row.fetch_add(1, Ordering::Relaxed);
                    if row >= height {
                        break;
                    }
                    tx.send((id, row, render_row(row, width, height, max_iter))).unwrap();
                })
                .expect("spawn worker")
        })
        .collect();
    drop(tx);

    let mut image = vec![0u8; width * height];
    let mut rows_by_thread = vec![0usize; threads];
    for (id, row, pixels) in rx {
        image[row * width..(row + 1) * width].copy_from_slice(&pixels);
        rows_by_thread[id] += 1;
    }
    for w in workers {
        w.join().unwrap();
    }
    let elapsed = started.elapsed();

    let mut out = std::io::stdout().lock();
    write!(out, "P5\n{width} {height}\n255\n").unwrap();
    out.write_all(&image).unwrap();
    out.flush().unwrap();
    eprintln!(
        "mandelbrot {width}x{height} max_iter={max_iter} threads={threads} render={elapsed:?} fnv1a={:016x} rows_per_thread={rows_by_thread:?}",
        fnv1a(&image)
    );
}
