//! A log on the SD card (`sdmc:/switch/YOUlauncher/youlauncher-switch.log`), copied to the
//! kernel debug output so Ryujinx's log shows it too, and to the PC when nxlink started the
//! homebrew (`switch/test-console.ps1`). The previous start's log is kept beside it
//! (`youlauncher-switch.prev.log`, and `console.prev.log`): what ended a run that crashed stays on
//! the card when the game is started again.

use std::fs::{self, File};
use std::io::Write;
use std::sync::Mutex;
use std::time::Instant;

static LOG: Mutex<Option<(File, Instant)>> = Mutex::new(None);

unsafe extern "C" {
    /// libnx (nxlink.h): the address of the PC that sent this homebrew through hbmenu's
    /// netloader (`nxlink`), 0 when started otherwise.
    static __nxlink_host: u32;
}

pub fn init() {
    let _ = fs::create_dir_all(super::DATA_DIR);
    for name in ["console", "youlauncher-switch"] {
        let _ = fs::rename(format!("{}/{name}.log", super::DATA_DIR), format!("{}/{name}.prev.log", super::DATA_DIR));
    }
    // stdout and stderr go nowhere on the Switch: the game's own messages (eprintln, the exit
    // reasons of its startup checks) land in console.log instead, through nx-sys's device that never
    // fails (src/stdio.c): a failed println! would panic, and so end the game.
    let console = File::create(format!("{}/console.log", super::DATA_DIR)).map_or(-1, |file| {
        use std::os::fd::IntoRawFd;
        file.into_raw_fd()
    });
    unsafe { nx_sys::nx_stdio_init(console) };
    let path = format!("{}/youlauncher-switch.log", super::DATA_DIR);
    if let Ok(file) = File::create(&path) {
        *LOG.lock().unwrap() = Some((file, Instant::now()));
    }
    // Whatever ends the process (`std::process::exit` from the game, or main returning).
    unsafe { libc::atexit(at_exit) };
    // Panics abort the process (panic = "abort"): say where before it goes.
    std::panic::set_hook(Box::new(|info| {
        let thread = std::thread::current();
        let msg = format!("PANIC in thread '{}': {info}\n", thread.name().unwrap_or("?"));
        nx_sys::debug_log(&msg);
        to_nxlink(&msg);
        // try_lock: the panic may come from inside `write`, which holds the lock.
        if let Ok(mut guard) = LOG.try_lock() {
            if let Some((file, _)) = guard.as_mut() {
                let _ = file.write_all(msg.as_bytes());
                let _ = file.flush();
            }
        }
    }));
}

/// The PC that sent this homebrew through nxlink, as libnx keeps it (network order); 0 without.
pub fn nxlink_host() -> u32 {
    // SAFETY: libnx sets it before main and never changes it.
    unsafe { __nxlink_host }
}

/// Started by nxlink (`nxlink -s`, waiting on the PC): stdout and stderr, the game's messages
/// included, go to the PC instead of console.log, until the PC stops listening (the end of a test
/// run): console.log from then on. Needs the sockets (`socketInitialize`).
pub fn connect_nxlink() {
    let host = nxlink_host();
    if host == 0 {
        return;
    }
    // nxlink starts listening on the PC once the upload is over, a few seconds at times (3.7 s on
    // 09/12/2026, when the game, faster, found no one and sent the PC nothing for the whole run).
    const TRIES: u32 = 20;
    let mut fd = -1;
    for _ in 0..TRIES {
        fd = unsafe { nx_sys::nxlinkConnectToHost(false, false) };
        if fd >= 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    if fd < 0 {
        crate::log!("nxlink: no connection to the PC that sent the homebrew ({TRIES} tries over 5 s)");
        return;
    }
    unsafe { nx_sys::nx_stdio_to_pc(fd) };
    let [a, b, c, d] = host.to_le_bytes();
    crate::log!("nxlink: output to {a}.{b}.{c}.{d} (console.log once it stops listening)");
}

/// The line to the PC through nxlink's socket, while it listens (not to console.log: the line is
/// in this log already).
fn to_nxlink(line: &str) {
    unsafe { nx_sys::nx_stdio_pc_write(line.as_ptr().cast(), line.len()) };
}

pub fn write(msg: &str) {
    let mut guard = LOG.lock().unwrap();
    let line = match guard.as_ref() {
        Some((_, start)) => format!("[{:>8.3}] {msg}\n", start.elapsed().as_secs_f32()),
        None => format!("{msg}\n"),
    };
    nx_sys::debug_log(&line);
    to_nxlink(&line);
    if let Some((file, _)) = guard.as_mut() {
        let _ = file.write_all(line.as_bytes());
        let _ = file.flush();
    }
}

#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => { $crate::switch::log::write(&format!($($arg)*)) };
}

/// The last of the process's `atexit` functions (registered first): the game has saved and ended.
/// The application ends here, at once. Past this point newlib would flush and close its streams
/// and libnx close its services (`__appExit`) and go back to hbloader, while the engine's other
/// threads (workers, audio, the clocks, the network) still run on them: on the console the first
/// exit of a whole test ended on "the software was closed because an error occurred"
/// (08/12/2026), and Ryujinx stopped in `_write_r` there. `svcExitProcess` alone showed the same
/// message (build38): the system is told the application exits ([`nx_sys::exit_application`]),
/// then it ends the process and closes every handle, the files' included; the console goes back
/// to the HOME menu.
extern "C" fn at_exit() {
    super::game::log_reports();
    super::launcher::game_ended();
    write("process exit");
    nx_sys::exit_application()
}
