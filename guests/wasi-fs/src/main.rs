//! WASI file system checks, run with the directory to use preopened as /work:
//!   greent --dir <host dir>::/work wasi_fs.wasm [threads]
//! Every thread shares one fd table, so files opened on one thread are used on others.
//! `wasi_fs.wasm cat` copies stdin to stdout from a spawned thread instead.
//! With 0 threads every check runs on the main thread, so a `wasm32-wasip1`
//! (no threads) build exercises the same calls.

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::ffi::CString;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const ROOT: &str = "/work/wasi-fs-test";
const SLEEP: Duration = Duration::from_millis(50);
/// Upper bound for the sleep check. Shared CI machines stall for a few hundred
/// milliseconds now and then; sleeps taken one after another would take
/// `threads` times `SLEEP` (1.6 s for 32), so this still tells them apart.
const SLEEP_LIMIT: Duration = Duration::from_secs(1);
const CHUNK: usize = 64;

/// `std::os::wasi::fs::symlink_path` is unstable.
fn symlink(target: &str, link: &str) -> std::io::Result<()> {
    let (t, l) = (CString::new(target).unwrap(), CString::new(link).unwrap());
    // SAFETY: two NUL-terminated strings.
    if unsafe { libc::symlink(t.as_ptr(), l.as_ptr()) } == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("cat") {
        // Blocks in fd_read on stdin while the main thread waits in join.
        let copy = || std::io::copy(&mut std::io::stdin(), &mut std::io::stdout()).unwrap();
        // A wasm32-wasip1 build cannot spawn threads; copy on the main thread there.
        let copied = thread::Builder::new().spawn(copy).map_or_else(|_| copy(), |h| h.join().unwrap());
        eprintln!("copied={copied}");
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("read") {
        return read_bench();
    }
    let threads: usize = std::env::args().nth(1).map_or(16, |a| a.parse().unwrap());
    let mut checks = 0;
    let mut check = |ok: bool, what: &str| {
        assert!(ok, "check failed: {what}");
        checks += 1;
    };

    check(std::env::var("GREENT_TEST").as_deref() == Ok("yes"), "env var");
    // HashMap::new seeds itself from random_get.
    check(HashMap::<u32, u32>::new().is_empty(), "random_get");

    let _ = fs::remove_dir_all(ROOT);
    fs::create_dir(ROOT).unwrap();

    // Each thread writes, seeks, reads back and renames its own file.
    let handles: Vec<_> = (0..threads)
        .map(|i| {
            thread::spawn(move || {
                let path = format!("{ROOT}/f{i}");
                let body = format!("thread {i} ").repeat(100);
                let mut f = OpenOptions::new().create(true).read(true).write(true).open(&path).unwrap();
                f.write_all(body.as_bytes()).unwrap();
                f.seek(SeekFrom::Start(0)).unwrap();
                let mut back = String::new();
                f.read_to_string(&mut back).unwrap();
                assert_eq!(back, body);
                assert_eq!(fs::metadata(&path).unwrap().len(), body.len() as u64);
                fs::rename(&path, format!("{ROOT}/g{i}")).unwrap();
            })
        })
        .collect();
    handles.into_iter().for_each(|h| h.join().unwrap());
    let mut names: Vec<_> = fs::read_dir(ROOT).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    let mut want: Vec<_> = (0..threads).map(|i| format!("g{i}")).collect();
    want.sort();
    check(names == want, "readdir after renames from every thread");

    // One fd, opened here and read by every thread: the threads share its
    // file position, so each read takes a different chunk.
    let data: Vec<u8> = (0..threads).flat_map(|i| [i as u8; CHUNK]).collect();
    fs::write(format!("{ROOT}/shared"), &data).unwrap();
    let reader = Arc::new(File::open(format!("{ROOT}/shared")).unwrap());
    let handles: Vec<_> = (0..threads)
        .map(|_| {
            let reader = reader.clone();
            thread::spawn(move || {
                let mut buf = [0u8; CHUNK];
                (&*reader).read_exact(&mut buf).unwrap();
                assert!(buf.iter().all(|&b| b == buf[0]), "torn chunk");
                buf[0]
            })
        })
        .collect();
    let mut got: Vec<u8> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    got.sort();
    check(got == (0..threads).map(|i| i as u8).collect::<Vec<_>>(), "reads on a shared fd from every thread");

    // Append, truncate, symlink, readlink.
    let log = format!("{ROOT}/log");
    for line in ["a\n", "b\n"] {
        OpenOptions::new().create(true).append(true).open(&log).unwrap().write_all(line.as_bytes()).unwrap();
    }
    check(fs::read_to_string(&log).unwrap() == "a\nb\n", "append");
    OpenOptions::new().write(true).open(&log).unwrap().set_len(1).unwrap();
    check(fs::read_to_string(&log).unwrap() == "a", "truncate");
    symlink("log", &format!("{ROOT}/link")).unwrap();
    check(fs::read_link(format!("{ROOT}/link")).unwrap().to_str() == Some("log"), "readlink");
    check(fs::read_to_string(format!("{ROOT}/link")).unwrap() == "a", "read through symlink");
    check(fs::symlink_metadata(format!("{ROOT}/link")).unwrap().file_type().is_symlink(), "lstat");

    // The preopen is the whole world.
    check(File::open("/work/../../etc/passwd").is_err(), "no escape through ..");
    let escape = format!("{ROOT}/escape");
    check(symlink("/etc/passwd", &escape).is_err() || File::open(&escape).is_err(), "no escape through an absolute symlink");
    check(File::open("/etc/passwd").is_err(), "no access outside the preopen");

    // Errors come back as the right errno.
    check(File::open(format!("{ROOT}/missing")).unwrap_err().kind() == std::io::ErrorKind::NotFound, "ENOENT");
    check(fs::create_dir(ROOT).unwrap_err().kind() == std::io::ErrorKind::AlreadyExists, "EEXIST");

    // sleep goes through poll_oneoff and only parks this green thread.
    let t = Instant::now();
    if threads == 0 {
        thread::sleep(SLEEP);
    }
    let sleepers: Vec<_> = (0..threads).map(|_| thread::spawn(|| thread::sleep(SLEEP))).collect();
    sleepers.into_iter().for_each(|h| h.join().unwrap());
    let slept = t.elapsed();
    check(slept >= SLEEP && slept < SLEEP_LIMIT, &format!("sleep in every thread at once (took {slept:?})"));

    fs::remove_dir_all(ROOT).unwrap();
    check(fs::metadata(ROOT).is_err(), "remove_dir_all");
    println!("wasi-fs ok checks={checks} threads={threads}");
}

/// `wasi_fs.wasm read PATH CHUNK THREADS`: every thread reads the whole file in
/// CHUNK-byte reads; prints the time and bytes read.
fn read_bench() {
    let args: Vec<String> = std::env::args().collect();
    let (path, chunk, threads) = (args[2].clone(), args[3].parse::<usize>().unwrap(), args[4].parse::<usize>().unwrap());
    let t = Instant::now();
    let total: usize = (0..threads)
        .map(|_| {
            let path = path.clone();
            thread::spawn(move || {
                let mut f = File::open(path).unwrap();
                let mut buf = vec![0u8; chunk];
                let mut n = 0;
                loop {
                    let got = f.read(&mut buf).unwrap();
                    if got == 0 {
                        return n;
                    }
                    n += got;
                }
            })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|h| h.join().unwrap())
        .sum();
    println!("read bytes={total} chunk={chunk} threads={threads} elapsed={:?}", t.elapsed());
}
