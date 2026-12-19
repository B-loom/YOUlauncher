//! The Switch side: log, std self-check, EGL/GLES window, Joy-Con and touch screen.

mod boost;
mod clocks;
mod frames;
mod ftp;
mod game;
mod gfx;
mod i18n;
mod launcher;
mod log;
mod pad;
mod quality;
mod remote;
mod selfcheck;
mod session;
mod transfer;
mod update;

use std::time::{Duration, Instant};

use nx_sys as nx;

use crate::log;

/// Where the homebrew keeps its files on the SD card (assets, saves, log).
pub const DATA_DIR: &str = "sdmc:/switch/YOUlauncher";

pub fn run() {
    log::init();
    // The SD card as the current device: POSIX paths (`/switch/…`) resolve on it. An NRO
    // started without arguments (an emulator) has no current directory otherwise.
    if let Err(e) = std::env::set_current_dir("sdmc:/") {
        log!("cannot enter sdmc:/: {e}");
    }
    // Sockets: the integrated server, LAN games and online servers go through libnx's BSD service.
    // First, so that nxlink gets every line from here on (test-console.ps1 reads the applet type).
    // Each blocking call holds one of its sessions until it returns: the PC's service (remote.rs)
    // and the game's control endpoint each wait in accept, and with libnx's 3 by default the
    // game's own calls could wait for a free one. 8, else the default.
    let mut config = unsafe { *nx::socketGetDefaultInitConfig() };
    config.num_bsd_sessions = 8;
    let mut rc = unsafe { nx::socketInitialize(&config) };
    if rc != 0 {
        log!("sockets: 8 BSD sessions refused ({rc:#x}), the default 3 instead");
        rc = unsafe { nx::socketInitialize(std::ptr::null()) };
    }
    if rc != 0 {
        log!("sockets: socketInitialize failed ({rc:#x}), no network");
    } else {
        log::connect_nxlink();
        remote::start(log::nxlink_host());
    }

    log!("YOUlauncher Horizon {} (Switch) starting", env!("CARGO_PKG_VERSION"));
    let applet = unsafe { nx::__nx_applet_type };
    log!(
        "applet type {applet} ({}), operation mode {}",
        if full_memory() {
            "application: full memory"
        } else {
            "applet: reduced memory, start from a game's title for full memory"
        },
        if unsafe { nx::appletGetOperationMode() } == nx::AppletOperationMode_Console { "docked" } else { "handheld" },
    );

    selfcheck::run();

    // An allocation the heap refuses ends the process (Atmosphère's error screen): first its size
    // and where it came from, in the log (addresses: switch/tools symbolize them from the ELF).
    std::alloc::set_alloc_error_hook(refused_allocation);

    let paths = game::Paths::on_sd_card();
    if paths.resources_ready() {
        game::prepare(&paths);
        // Options from nxlink are the PC's test (test-console.ps1): the game at once.
        if game::nxlink_args().is_empty() {
            // The game's "Quit Game" comes back here: the launcher again, until it quits.
            loop {
                match launcher::run(&paths, &game::player_name()) {
                    launcher::Outcome::Play(session, options) => {
                        game::run(&paths, session, options);
                        launcher::game_ended();
                        log!("game: ended, back to the launcher");
                    },
                    launcher::Outcome::Started(thread) => {
                        game::finish(thread);
                        transfer::end_game_exchange();
                        launcher::game_ended();
                        log!("game: ended, back to the launcher");
                    },
                    launcher::Outcome::Quit => {
                        log!("launcher: quit");
                        break;
                    },
                }
            }
        } else {
            game::run(&paths, session::Session::load(), Vec::new());
        }
        log!("bye");
        return;
    }
    log!(
        "game: no prepared resources in {} (horizon-resources.json): the test screen instead",
        paths.resources.display()
    );

    unsafe {
        nx::padConfigureInput(1, nx::HidNpadStyleSet_NpadStandard);
        nx::hidInitializeTouchScreen();
    }
    let mut pad = nx::PadState::new_default();

    let docked = unsafe { nx::appletGetOperationMode() } == nx::AppletOperationMode_Console;
    let (width, height) = if docked { (1920, 1080) } else { (1280, 720) };
    let gfx = match gfx::Gfx::new(width, height) {
        Ok(g) => g,
        Err(e) => {
            log!("graphics: {e}");
            return;
        }
    };
    log!("graphics: {} {}x{}", gfx.gl_version, gfx.width, gfx.height);

    let mut scene = Scene::new(gfx.width, gfx.height);
    let mut frames = 0u32;
    let mut since = Instant::now();
    while unsafe { nx::appletMainLoop() } {
        pad.update();
        if pad.buttons_down() & nx::HidNpadButton_Plus != 0 {
            log!("+ pressed: exit");
            break;
        }
        scene.input(&pad, touch());
        gfx.draw(&scene);
        frames += 1;
        if since.elapsed() >= Duration::from_secs(5) {
            log!("{:.1} FPS, square at ({:.0}, {:.0})", frames as f32 / since.elapsed().as_secs_f32(), scene.x, scene.y);
            frames = 0;
            since = Instant::now();
        }
    }
    drop(gfx);
    log!("bye");
}

/// The first finger on the touch screen, in screen pixels (1280x720).
fn touch() -> Option<(f32, f32)> {
    let mut state = nx::HidTouchScreenState::default();
    let n = unsafe { nx::hidGetTouchScreenStates(&mut state, 1) };
    (n > 0 && state.count > 0).then(|| (state.touches[0].x as f32, state.touches[0].y as f32))
}

/// What step (a) shows: a square the left stick or a finger moves, coloured by the face buttons.
pub struct Scene {
    pub width: u32,
    pub height: u32,
    pub x: f32,
    pub y: f32,
    pub color: [f32; 3],
    pub background: [f32; 3],
}

impl Scene {
    const SIZE: f32 = 96.0;

    fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            x: width as f32 / 2.0,
            y: height as f32 / 2.0,
            color: [0.95, 0.95, 0.95],
            background: [0.08, 0.10, 0.14],
        }
    }

    fn input(&mut self, pad: &nx::PadState, touch: Option<(f32, f32)>) {
        let stick = pad.stick(0);
        let speed = 12.0;
        self.x += stick.x as f32 / nx::JOYSTICK_MAX as f32 * speed;
        // Stick up is positive, screen y grows downwards.
        self.y -= stick.y as f32 / nx::JOYSTICK_MAX as f32 * speed;
        if let Some((tx, ty)) = touch {
            // The touch panel is 1280x720 whatever the render size.
            self.x = tx * self.width as f32 / 1280.0;
            self.y = ty * self.height as f32 / 720.0;
        }
        let half = Self::SIZE / 2.0;
        self.x = self.x.clamp(half, self.width as f32 - half);
        self.y = self.y.clamp(half, self.height as f32 - half);

        let down = pad.buttons_down();
        for (button, color) in [
            (nx::HidNpadButton_A, [0.86, 0.24, 0.24]),
            (nx::HidNpadButton_B, [0.95, 0.80, 0.20]),
            (nx::HidNpadButton_X, [0.25, 0.50, 0.95]),
            (nx::HidNpadButton_Y, [0.30, 0.80, 0.40]),
        ] {
            if down & button != 0 {
                self.color = color;
            }
        }
        // ZL/ZR (break/place in the game) tint the background, to show the triggers work.
        let held = pad.buttons();
        self.background = match (held & nx::HidNpadButton_ZL != 0, held & nx::HidNpadButton_ZR != 0) {
            (true, false) => [0.20, 0.08, 0.08],
            (false, true) => [0.08, 0.20, 0.08],
            (true, true) => [0.20, 0.20, 0.08],
            _ => [0.08, 0.10, 0.14],
        };
    }
}

/// An allocation the heap refused: its size and the return addresses of the calls that led to
/// it, from the frame records (the target keeps frame pointers: `frame-pointer` in
/// targets/aarch64-nintendo-switch-libnx.json). std's backtrace has no unwinder on Horizon. The
/// PC symbolizes them: the address of this function in the ELF (`nm`) minus `here` is the shift
/// to add to each one, then `aarch64-none-elf-addr2line -f -C -e youlauncher-switch.elf`.
#[inline(never)]
fn refused_allocation(layout: std::alloc::Layout) {
    let mut frames = String::new();
    #[cfg(target_arch = "aarch64")]
    unsafe {
        let mut fp: *const usize;
        std::arch::asm!("mov {}, x29", out(reg) fp);
        for _ in 0..48 {
            if fp.is_null() || (fp as usize) % 8 != 0 {
                break;
            }
            let (next, lr) = (*fp as *const usize, *fp.add(1));
            if lr == 0 {
                break;
            }
            frames.push_str(&format!(" {lr:#x}"));
            // Frames go up the stack: a record below this one ends the chain.
            if (next as usize) <= (fp as usize) {
                break;
            }
            fp = next;
        }
    }
    log!(
        "memory: an allocation of {} bytes refused; here {:#x}; return addresses:{frames}",
        layout.size(),
        refused_allocation as fn(std::alloc::Layout) as usize
    );
}

/// Started as an application (a game's title held with R), not as an applet (the Homebrew Menu
/// from the Album): only then does the Switch give the memory the game needs.
pub fn full_memory() -> bool {
    let applet = unsafe { nx::__nx_applet_type };
    applet == nx::AppletType_Application || applet == nx::AppletType_SystemApplication
}
