//! Proves at start-up that the std port works on this console: threads on the three cores,
//! channels, mutexes, time, random hashing and the SD card. Each result goes to the log.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use crate::log;

pub fn run() {
    log!("std: args {:?}", env::args().collect::<Vec<_>>());
    log!("std: {} hardware threads", thread::available_parallelism().map(|n| n.get()).unwrap_or(0));

    // Three workers, like the chunk meshing pool will have. Each also spins 50 ms and notes the
    // cores it ran on: on several cores, the three spins take 50 ms in all, not 150.
    let total = Arc::new(Mutex::new(0u64));
    let cores = Arc::new(AtomicU32::new(0));
    let (tx, rx) = mpsc::channel();
    let start = Instant::now();
    let workers: Vec<_> = (0..3u64)
        .map(|i| {
            let total = Arc::clone(&total);
            let tx = tx.clone();
            let cores = Arc::clone(&cores);
            thread::Builder::new()
                .name(format!("check-{i}"))
                .stack_size(256 * 1024)
                .spawn(move || {
                    let sum: u64 = (i * 1_000_000..(i + 1) * 1_000_000).sum();
                    *total.lock().unwrap() += sum;
                    let spin = Instant::now();
                    while spin.elapsed() < Duration::from_millis(50) {
                        cores.fetch_or(1 << nx_sys::current_core(), Ordering::Relaxed);
                    }
                    tx.send(i).unwrap();
                })
                .expect("spawn")
        })
        .collect();
    drop(tx);
    for w in workers {
        w.join().expect("join");
    }
    let done: Vec<u64> = rx.iter().collect();
    let expected: u64 = (0..3_000_000u64).sum();
    let got = *total.lock().unwrap();
    log!(
        "std: threads {} ({} finished, sum {got} {} expected) in {:?}",
        if got == expected && done.len() == 3 { "OK" } else { "FAILED" },
        done.len(),
        if got == expected { "=" } else { "!=" },
        start.elapsed()
    );
    let (refused, rc) = nx_sys::spread_failures();
    log!(
        "std: game threads allowed on cores {:#05b}, the checks ran on {:#05b}; {refused} refused ({rc:#x})",
        nx_sys::game_cores(),
        cores.load(Ordering::Relaxed)
    );

    let t = Instant::now();
    thread::sleep(Duration::from_millis(20));
    let slept = t.elapsed();
    log!("std: sleep 20 ms took {slept:?} ({})", if slept >= Duration::from_millis(20) { "OK" } else { "FAILED" });

    // HashMap's default hasher seeds itself from getrandom.
    let mut map = HashMap::new();
    for i in 0..1000 {
        map.insert(i, i * 2);
    }
    log!("std: HashMap {}", if map.get(&500) == Some(&1000) { "OK" } else { "FAILED" });

    let path = format!("{}/selfcheck.txt", super::DATA_DIR);
    let text = "YOUlauncher Horizon std check";
    let fs_ok = fs::write(&path, text).is_ok() && fs::read_to_string(&path).ok().as_deref() == Some(text);
    let listed = fs::read_dir(super::DATA_DIR).map(|d| d.count()).unwrap_or(0);
    let _ = fs::remove_file(&path);
    log!("std: SD card write/read {} ({listed} entries in {})", if fs_ok { "OK" } else { "FAILED" }, super::DATA_DIR);

    // A save replaces its file through a renamed temporary file (nx-sys wraps `rename`).
    let (old, new) = (format!("{}/rename-a.txt", super::DATA_DIR), format!("{}/rename-b.txt", super::DATA_DIR));
    let replaced = fs::write(&new, "old").is_ok()
        && fs::write(&old, "new").is_ok()
        && fs::rename(&old, &new).is_ok()
        && fs::read_to_string(&new).ok().as_deref() == Some("new")
        && fs::metadata(&old).is_err();
    let _ = fs::remove_file(&new);
    log!("std: rename over an existing file {}", if replaced { "OK" } else { "FAILED" });

    speed();
}

/// The cost of what the engine does all the time, to tell a slow console or emulator from a
/// slow part of the port (TLS through pthread keys, newlib's malloc, locks).
fn speed() {
    use std::cell::Cell;
    use std::hint::black_box;

    fn per_op(start: Instant, ops: u64) -> f64 {
        start.elapsed().as_nanos() as f64 / ops as f64
    }

    const N: u64 = 1_000_000;
    let t = Instant::now();
    let mut x = black_box(0x9E37_79B9_7F4A_7C15u64);
    for _ in 0..10 * N {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
    }
    black_box(x);
    let compute = per_op(t, 10 * N);

    let t = Instant::now();
    for i in 0..N {
        black_box(Box::new([i as u8; 64]));
    }
    let malloc = per_op(t, N);

    thread_local!(static COUNT: Cell<u64> = const { Cell::new(0) });
    let t = Instant::now();
    for _ in 0..N {
        COUNT.with(|c| c.set(black_box(c.get() + 1)));
    }
    let tls = per_op(t, N);

    let lock = Mutex::new(0u64);
    let t = Instant::now();
    for _ in 0..N {
        *black_box(&lock).lock().unwrap() += 1;
    }
    let mutex = per_op(t, N);

    let t = Instant::now();
    for _ in 0..N / 10 {
        black_box(Instant::now());
    }
    let clock = per_op(t, N / 10);

    // Three threads allocating at once: newlib's malloc has one lock.
    let t = Instant::now();
    let threads: Vec<_> = (0..3)
        .map(|_| {
            thread::spawn(|| {
                for i in 0..N / 3 {
                    black_box(Box::new([i as u8; 64]));
                }
            })
        })
        .collect();
    for th in threads {
        let _ = th.join();
    }
    let contended = per_op(t, N);

    log!(
        "speed (ns per operation): xorshift {compute:.1}, malloc+free {malloc:.1}, \
         thread_local {tls:.1}, mutex {mutex:.1}, Instant::now {clock:.1}, \
         malloc+free on 3 threads {contended:.1}"
    );
}
