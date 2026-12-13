//! The console's files, screenshots and the game's control from the PC, over the local network
//! (`switch/console.ps1`, `switch/test-console.ps1`). On only when the PC started the homebrew
//! through nxlink, or when `sdmc:/switch/YOUlauncher/remote.txt` names the PC (an emulator, or a
//! console started from hbmenu): a TCP port the PC connects to, which answers that PC's address
//! alone and reaches only the files under `sdmc:/switch/YOUlauncher/`.
//!
//! One request per line, every answer either `ok <length>\n` and that many bytes, or `err <why>\n`:
//!
//! - `ls <path>`: the folder's entries, a line each, `d <name>` or `f <size> <name>`;
//! - `get <path>`: the file's bytes;
//! - `put <size> <path>`, then that many bytes: the file, written whole or not at all;
//! - `rm <path>`: a file, or a folder with everything in it (never the whole folder);
//! - `go`: lets the game start when the homebrew waits for the PC (`--wait-for-pc`), or plays
//!   from the launcher, as its Jouer button;
//! - `ctl <command>`: one line to the game's control endpoint (`horizon-ctl`'s commands: `status`,
//!   `memory`, `key tap F3`, `screenshot <path>`...), its JSON answer back;
//! - `shot`: a screenshot of the game, or of the launcher while it is shown, its PNG bytes;
//! - `sample <seconds> [rate]`: where the threads were, `rate` times a second (100 by default),
//!   nx-sys's `sample` in bytes (`switch/tools/samples.py` reads them).

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::log;

/// The port the console listens on.
pub const PORT: u16 = 28772;
/// The game's control endpoint, which the homebrew asks the engine to open (`--control-socket`):
/// a `.json` path makes it a TCP port on 127.0.0.1 with a token, written in that file.
pub const CONTROL: &str = "/switch/YOUlauncher/home/control.json";
/// Where `shot` has the game write its screenshot, read back and deleted.
const SHOT: &str = "/switch/YOUlauncher/home/remote-shot.png";
/// The largest file `put` takes: the homebrew itself is 80 MB.
const MAX_PUT: u64 = 512 << 20;

/// The PC allowed to connect, once the service listens.
static PC: OnceLock<Ipv4Addr> = OnceLock::new();
/// `go` arrived.
static GO: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());
/// The launcher's frame for `shot`: asked by the service, given by the launcher's loop.
static FRAME: (Mutex<Frame>, Condvar) = (Mutex::new(Frame { shown: false, wanted: false, png: None }), Condvar::new());

struct Frame {
    /// The launcher draws (`launcher_shown`).
    shown: bool,
    /// `shot` waits for the next frame.
    wanted: bool,
    png: Option<Result<Vec<u8>, String>>,
}

unsafe extern "C" {
    /// libnx (socket.c): the console's own IPv4 address, in network order.
    fn gethostid() -> libc::c_long;
}

/// The console's address on the Wi-Fi, 0.0.0.0 while it has none.
pub fn console_address() -> Ipv4Addr {
    Ipv4Addr::from((unsafe { gethostid() } as u32).to_le_bytes())
}

/// Whether the service runs.
pub fn started() -> bool {
    PC.get().is_some()
}

/// Listens for the PC that started the homebrew (`nxlink_host`, 0 without nxlink) or the one
/// `remote.txt` names. Needs the sockets.
pub fn start(nxlink_host: u32) {
    let pc = if nxlink_host != 0 {
        Some(Ipv4Addr::from(nxlink_host.to_le_bytes()))
    } else {
        named_pc()
    };
    let Some(pc) = pc else { return };
    let listener = match TcpListener::bind((Ipv4Addr::UNSPECIFIED, PORT)) {
        Ok(listener) => listener,
        Err(e) => {
            log!("remote: cannot listen on port {PORT}: {e}");
            return;
        },
    };
    let [a, b, c, d] = console_address().octets();
    let _ = PC.set(pc);
    // The engine's control endpoint answers each connection through a copy of its socket
    // (`try_clone`, `fcntl(F_DUPFD_CLOEXEC)`): say whether libnx makes one.
    if let Err(e) = listener.try_clone() {
        log!("remote: a socket cannot be duplicated here ({e}): the game's control (ctl, shot) may fail");
    }
    let spawned = std::thread::Builder::new().name("remote".into()).stack_size(256 << 10).spawn(move || {
        loop {
            match listener.accept() {
                Ok((stream, peer)) if peer.ip() == pc => {
                    log!("remote: {peer} connected");
                    serve(stream);
                },
                Ok((_, peer)) => log!("remote: refused {peer} (only {pc} may connect)"),
                Err(e) => {
                    log!("remote: {e}");
                    std::thread::sleep(Duration::from_secs(1));
                },
            }
        }
    });
    match spawned {
        Ok(_) => log!("remote: files and screenshots on {a}.{b}.{c}.{d}:{PORT}, for {pc} only"),
        Err(e) => log!("remote: no thread: {e}"),
    }
}

/// The address in `remote.txt`'s first line.
fn named_pc() -> Option<Ipv4Addr> {
    let path = Path::new(super::DATA_DIR).join("remote.txt");
    let text = fs::read_to_string(&path).ok()?;
    match text.lines().next().unwrap_or("").trim().parse() {
        Ok(pc) => Some(pc),
        Err(_) => {
            log!("remote: {} does not start with an IPv4 address", path.display());
            None
        },
    }
}

/// Holds the game's start until the PC says `go`, or `timeout` passes. Nothing without the
/// service.
pub fn wait_for_go(timeout: Duration) {
    if !started() {
        log!("remote: --wait-for-pc without the network service: the game starts now");
        return;
    }
    log!("remote: waiting for the PC (go) before starting the game");
    let (lock, ready) = &GO;
    let go = lock.lock().unwrap_or_else(|e| e.into_inner());
    let (go, _) = ready.wait_timeout_while(go, timeout, |go| !*go).unwrap_or_else(|e| e.into_inner());
    log!("remote: {}", if *go { "go" } else { "no go from the PC in time: the game starts" });
}

/// Takes a `go` the PC sent: the launcher plays.
pub fn take_go() -> bool {
    let mut go = GO.0.lock().unwrap_or_else(|e| e.into_inner());
    std::mem::take(&mut *go)
}

/// The launcher draws (`true`) or is gone (`false`): `shot` takes its frame meanwhile.
pub fn launcher_shown(shown: bool) {
    let mut frame = FRAME.0.lock().unwrap_or_else(|e| e.into_inner());
    frame.shown = shown;
    if !shown && frame.wanted {
        frame.wanted = false;
        frame.png = Some(Err("the launcher closed".into()));
        FRAME.1.notify_all();
    }
}

/// Whether `shot` waits for the launcher's frame.
pub fn frame_wanted() -> bool {
    FRAME.0.lock().unwrap_or_else(|e| e.into_inner()).wanted
}

/// The launcher's frame `shot` waited for, as a PNG.
pub fn give_frame(png: Result<Vec<u8>, String>) {
    let mut frame = FRAME.0.lock().unwrap_or_else(|e| e.into_inner());
    frame.wanted = false;
    frame.png = Some(png);
    FRAME.1.notify_all();
}

/// The launcher's next frame, if it is shown.
fn launcher_shot() -> Option<Result<Vec<u8>, String>> {
    let (lock, ready) = &FRAME;
    let mut frame = lock.lock().unwrap_or_else(|e| e.into_inner());
    if !frame.shown {
        return None;
    }
    frame.wanted = true;
    frame.png = None;
    let (mut frame, _) = ready
        .wait_timeout_while(frame, Duration::from_secs(10), |f| f.png.is_none())
        .unwrap_or_else(|e| e.into_inner());
    frame.wanted = false;
    Some(frame.png.take().unwrap_or_else(|| Err("the launcher drew no frame in 10 s".into())))
}

enum Reply {
    Bytes(Vec<u8>),
    Empty,
}

/// One PC's requests, until it disconnects. Read and written through the one socket: libnx may
/// not duplicate it.
fn serve(stream: TcpStream) {
    let _ = stream.set_nodelay(true);
    let mut out = &stream;
    let mut input = BufReader::new(&stream);
    let mut control = None;
    loop {
        let mut line = String::new();
        match input.read_line(&mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {},
        }
        let line = line.trim_end_matches(['\r', '\n']);
        let (command, rest) = line.split_once(' ').unwrap_or((line, ""));
        let reply = match command {
            "ls" => list(rest).map(Reply::Bytes),
            "get" => resolve(rest).and_then(|path| fs::read(&path).map_err(|e| e.to_string())).map(Reply::Bytes),
            "put" => put(&mut input, rest).map(|()| Reply::Empty),
            "rm" => remove(rest).map(|()| Reply::Empty),
            "go" => {
                let (lock, ready) = &GO;
                *lock.lock().unwrap_or_else(|e| e.into_inner()) = true;
                ready.notify_all();
                Ok(Reply::Empty)
            },
            "ctl" => ask_game(&mut control, rest).map(|answer| Reply::Bytes(answer.into_bytes())),
            "shot" => shot(&mut control).map(Reply::Bytes),
            "sample" => sample(rest).map(Reply::Bytes),
            "" => continue,
            _ => Err(format!("unknown request {command:?}: ls, get, put, rm, go, ctl, shot, sample")),
        };
        let written = match reply {
            Ok(Reply::Bytes(bytes)) => write!(out, "ok {}\n", bytes.len()).and_then(|()| out.write_all(&bytes)),
            Ok(Reply::Empty) => out.write_all(b"ok 0\n"),
            Err(why) => writeln!(out, "err {}", why.replace(['\r', '\n'], " ")),
        };
        if written.and_then(|()| out.flush()).is_err() {
            return;
        }
    }
}

/// `sample <seconds> [rate]`: nx-sys's samples of the threads, its words in little-endian bytes.
fn sample(args: &str) -> Result<Vec<u8>, String> {
    let usage = || "sample <seconds, at most 50> [rate, 100 by default]".to_string();
    let mut args = args.split_whitespace();
    let seconds: f32 = args.next().ok_or_else(usage)?.parse().map_err(|_| usage())?;
    let rate: u32 = args.next().map_or(Ok(100), |r| r.parse().map_err(|_| usage()))?;
    log!("remote: sampling the threads for {seconds} s, {rate} times a second");
    let words = nx_sys::sample(seconds, rate);
    Ok(words.iter().flat_map(|w| w.to_le_bytes()).collect())
}

/// `rel` under the homebrew's folder: `/`-separated, nothing that leaves it (`..`, a device).
fn resolve(rel: &str) -> Result<PathBuf, String> {
    let rel = rel.trim().trim_start_matches('/');
    if rel.contains(['\\', ':']) {
        return Err(format!("{rel:?}: a path under sdmc:/switch/YOUlauncher, with /"));
    }
    let mut path = PathBuf::from(super::DATA_DIR);
    for part in Path::new(rel).components() {
        match part {
            Component::Normal(name) => path.push(name),
            Component::CurDir => {},
            _ => return Err(format!("{rel:?} leaves sdmc:/switch/YOUlauncher")),
        }
    }
    Ok(path)
}

fn list(rel: &str) -> Result<Vec<u8>, String> {
    let path = resolve(rel)?;
    let mut lines: Vec<String> = fs::read_dir(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .flatten()
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            match entry.metadata() {
                Ok(meta) if meta.is_dir() => format!("d {name}"),
                Ok(meta) => format!("f {} {name}", meta.len()),
                Err(_) => format!("? {name}"),
            }
        })
        .collect();
    lines.sort();
    Ok(lines.into_iter().flat_map(|l| [l, "\n".into()]).collect::<String>().into_bytes())
}

/// `<size> <path>` and the bytes: into `<path>.part` first, so a cut connection leaves the old
/// file.
fn put(input: &mut BufReader<&TcpStream>, args: &str) -> Result<(), String> {
    let (size, rel) = args.split_once(' ').ok_or("put <size> <path>")?;
    let size: u64 = size.parse().map_err(|_| format!("{size:?} is not a size"))?;
    let path = resolve(rel)?;
    if size > MAX_PUT {
        return Err(format!("{size} bytes: more than {MAX_PUT}"));
    }
    let mut bytes = Vec::with_capacity(size as usize);
    input.by_ref().take(size).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() as u64 != size {
        return Err(format!("{} bytes of {size} came", bytes.len()));
    }
    if path == Path::new(super::DATA_DIR) {
        return Err("a file needs a name".into());
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let part = path.with_extension(match path.extension() {
        Some(ext) => format!("{}.part", ext.to_string_lossy()),
        None => "part".into(),
    });
    fs::write(&part, &bytes).map_err(|e| format!("{}: {e}", part.display()))?;
    // Over an existing file too: nx-sys wraps `rename` so that it replaces its target.
    fs::rename(&part, &path).map_err(|e| format!("{}: {e}", path.display()))
}

fn remove(rel: &str) -> Result<(), String> {
    let path = resolve(rel)?;
    if path == Path::new(super::DATA_DIR) {
        return Err("not the whole sdmc:/switch/YOUlauncher".into());
    }
    let meta = fs::metadata(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let removed = if meta.is_dir() { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
    removed.map_err(|e| format!("{}: {e}", path.display()))
}

/// A connection to the game's control endpoint, authenticated: written through `get_mut`.
struct Control {
    input: BufReader<TcpStream>,
}

fn connect_game() -> Result<Control, String> {
    let text = fs::read_to_string(CONTROL)
        .map_err(|_| "the game's control is not open yet (title screen not reached?)".to_string())?;
    let endpoint: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{CONTROL}: {e}"))?;
    let port = endpoint["port"].as_u64().and_then(|p| u16::try_from(p).ok()).ok_or("no port in the endpoint")?;
    let token = endpoint["token"].as_str().ok_or("no token in the endpoint")?;
    let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).map_err(|e| format!("the game's control: {e}"))?;
    let _ = stream.set_nodelay(true);
    let mut input = BufReader::new(stream);
    writeln!(input.get_mut(), "auth {token}").map_err(|e| e.to_string())?;
    let mut answer = String::new();
    input.read_line(&mut answer).map_err(|e| e.to_string())?;
    if !answer.contains("\"ok\"") {
        return Err(format!("the game refused: {}", answer.trim()));
    }
    Ok(Control { input })
}

/// One command line to the game, its answer line. A broken connection is opened again once.
fn ask_game(control: &mut Option<Control>, line: &str) -> Result<String, String> {
    for attempt in 0..2 {
        if control.is_none() {
            *control = Some(connect_game()?);
        }
        let c = control.as_mut().unwrap();
        let mut answer = String::new();
        let asked = writeln!(c.input.get_mut(), "{}", line.trim()).and_then(|()| c.input.read_line(&mut answer));
        match asked {
            Ok(n) if n > 0 => return Ok(answer.trim_end().to_owned()),
            _ if attempt == 0 => *control = None,
            Ok(_) => return Err("the game closed its control".into()),
            Err(e) => return Err(e.to_string()),
        }
    }
    unreachable!()
}

/// The game's next frame as a PNG: written by the game, read back, deleted.
fn shot(control: &mut Option<Control>) -> Result<Vec<u8>, String> {
    if let Some(png) = launcher_shot() {
        return png;
    }
    let _ = fs::remove_file(SHOT);
    let answer = ask_game(control, &format!("screenshot {SHOT}"))?;
    if !answer.contains("\"ok\"") {
        return Err(answer);
    }
    // The game may still be writing the file when it answers: wait for its size to settle.
    let start = Instant::now();
    let mut last = None;
    while start.elapsed() < Duration::from_secs(20) {
        let size = fs::metadata(SHOT).ok().map(|m| m.len()).filter(|&s| s > 0);
        if size.is_some() && size == last {
            let bytes = fs::read(SHOT).map_err(|e| e.to_string())?;
            let _ = fs::remove_file(SHOT);
            return Ok(bytes);
        }
        last = size;
        std::thread::sleep(Duration::from_millis(250));
    }
    Err(format!("the game answered {answer} but wrote no {SHOT}"))
}
