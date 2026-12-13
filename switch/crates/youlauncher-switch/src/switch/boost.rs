//! The CPU boost while the game loads: libnx's `appletSetCpuBoostMode(FastLoad)`, the mode games
//! use for their loading screens (CPU 1785 MHz instead of 1020, GPU at its minimum). Nintendo's
//! own clocks, not an overclock. Loading is CPU-bound on the Switch: with it, Horizon NX loaded
//! its resources in 88 s instead of 174 s on a console (KoHaku743/horizon-nx,
//! crates/horizon-nx/src/boost.rs, LGPL-3.0, whose policy this follows).
//!
//! On from the start, until the player is in a world ([`Hooks::playing`], the engine's
//! horizon-hooks) or touches a control in the menus: at the GPU's minimum the menus draw slowly.
//! On again while a world loads, from the moment the title closes until the world is drawn.
//! Only an application may boost (hbmenu opened over a game, R held); an applet keeps the normal
//! clocks. An empty `sdmc:/switch/YOUlauncher/no-boost` keeps them too, to compare.
//!
//! Only without the maximum clocks ([`super::clocks`]), which already give the CPU 1785 MHz.

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use horizon_hooks::{Activity, Hooks};
use nx_sys as nx;

use crate::log;

/// What the boost is on for, and since when.
#[derive(Clone, Copy, PartialEq)]
enum Reason {
    /// The game's own loading: ends at the world, or at an input in the menus.
    Launch,
    /// A world's loading: ends at the world, or back at the menus.
    World,
}

static BOOST: Mutex<Option<(Reason, Instant)>> = Mutex::new(None);
/// An application that has not been refused the boost.
static ALLOWED: AtomicBool = AtomicBool::new(false);
/// The last [`Hooks::playing`]: a world change while playing (a LAN status, a dimension) is no
/// world loading.
static PLAYING: AtomicBool = AtomicBool::new(false);

/// Before the game starts: the boost on for its loading, and the hooks that end it.
pub fn start() {
    if super::clocks::start() {
        log!("boost: none, the maximum clocks already (CPU 1785 MHz, the GPU's too)");
        return;
    }
    if Path::new(super::DATA_DIR).join("no-boost").exists() {
        log!("boost: none (no-boost file)");
        return;
    }
    // SAFETY: libnx sets it before main and never changes it.
    let applet = unsafe { nx::__nx_applet_type };
    if applet != nx::AppletType_Application {
        log!("boost: none, applet type {applet} is not an application");
        return;
    }
    ALLOWED.store(true, Ordering::Relaxed);
    if let Err(e) = horizon_hooks::register(&BoostHooks) {
        log!("boost: none, {e}");
        return;
    }
    if switch_on(Reason::Launch) {
        log!("boost: on while the game loads (CPU 1785 MHz, GPU at its minimum)");
        watch_input();
    }
}

/// Sets the boost on for `reason`; false if the system refused it (and then never again).
fn switch_on(reason: Reason) -> bool {
    let mut boost = BOOST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((current, _)) = boost.as_mut() {
        *current = reason;
        return true;
    }
    // SAFETY: a plain applet call; libnx opens the applet service before main.
    let rc = unsafe { nx::appletSetCpuBoostMode(nx::CpuBoostMode_FastLoad) };
    if rc != 0 {
        ALLOWED.store(false, Ordering::Relaxed);
        log!("boost: appletSetCpuBoostMode(FastLoad) failed ({rc:#x}), normal clocks");
        return false;
    }
    *boost = Some((reason, Instant::now()));
    true
}

/// Sets the boost off if it is on for one of `reasons`.
fn switch_off(reasons: &[Reason], why: &str) {
    let mut boost = BOOST.lock().unwrap_or_else(|e| e.into_inner());
    let Some((reason, since)) = *boost else { return };
    if !reasons.contains(&reason) {
        return;
    }
    *boost = None;
    // SAFETY: as in `switch_on`.
    let rc = unsafe { nx::appletSetCpuBoostMode(nx::CpuBoostMode_Normal) };
    log!("boost: off after {:.1} s, {why} (result {rc:#x})", since.elapsed().as_secs_f32());
}

/// While the launch boost lasts: a button, a tilted stick or a finger on the screen ends it, so
/// the menus get the GPU back. Read ten times a second on a thread of its own, which ends with
/// the boost (the pad is read from HID's shared memory: the game's own reading is not disturbed).
fn watch_input() {
    const TILTED: i32 = nx::JOYSTICK_MAX / 4;
    let watcher = std::thread::Builder::new().name("boost input".into()).spawn(|| {
        let mut pad = nx::PadState::new_default();
        loop {
            std::thread::sleep(Duration::from_millis(100));
            if !matches!(*BOOST.lock().unwrap_or_else(|e| e.into_inner()), Some((Reason::Launch, _))) {
                return;
            }
            pad.update();
            let tilted = (0..2).any(|i| {
                let s = pad.stick(i);
                s.x.abs() > TILTED || s.y.abs() > TILTED
            });
            if pad.buttons() != 0 || tilted || super::touch().is_some() {
                switch_off(&[Reason::Launch], "input in the menus");
                return;
            }
        }
    });
    if let Err(e) = watcher {
        log!("boost: no input watcher ({e}), on until the world");
    }
}

struct BoostHooks;

impl Hooks for BoostHooks {
    fn playing(&self, playing: bool) {
        PLAYING.store(playing, Ordering::Relaxed);
        if playing {
            switch_off(&[Reason::Launch, Reason::World], "the world is shown");
        }
    }

    fn activity(&self, now: Activity) {
        match now {
            // The title closed: a world loads until `playing`.
            Activity::World { .. } if !PLAYING.load(Ordering::Relaxed) && ALLOWED.load(Ordering::Relaxed) => {
                let was_off = BOOST.lock().unwrap_or_else(|e| e.into_inner()).is_none();
                if switch_on(Reason::World) && was_off {
                    log!("boost: on while the world loads");
                }
            },
            Activity::Menus => switch_off(&[Reason::World], "back in the menus"),
            // A world while playing, or an activity a later engine adds: the boost stays as it is.
            _ => {},
        }
    }
}
