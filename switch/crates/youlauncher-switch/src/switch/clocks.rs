//! The clocks of Nintendo's fastest official performance configurations, for the whole game: CPU
//! 1785 MHz (the loading boost's), GPU 460.8 MHz in handheld and 768 MHz docked (the most a game
//! gets in each mode), memory 1600 MHz. No clock above what the system itself uses: no overclock.
//! Without them the game runs at a game's usual 1020 MHz once the boost ends, its GPU at the
//! system's choice.
//!
//! clkrst (8.0.0+) sets them, as the system does for its performance configurations; the system
//! sets its own again when the mode changes (docked, handheld, sleep), so a thread puts them back
//! every second. The SoC's temperature (ts) is read too: from 80 °C, the usual clocks until it is
//! down to 70 °C (the hardware's own protection is a shutdown, which would lose the world's
//! last minutes). Out of focus (HOME, the system's menus), the clocks it found at the start.
//!
//! Only an application gets them; an empty `sdmc:/switch/YOUlauncher/no-max-clocks` keeps the
//! usual clocks (and the loading boost), to compare.

use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use nx_sys as nx;

use crate::log;

const CPU_HZ: u32 = 1_785_000_000;
const GPU_HANDHELD_HZ: u32 = 460_800_000;
const GPU_DOCKED_HZ: u32 = 768_000_000;
const EMC_HZ: u32 = 1_600_000_000;
/// A game's usual clocks, while the SoC is hot.
const CPU_USUAL_HZ: u32 = 1_020_000_000;
const GPU_USUAL_HANDHELD_HZ: u32 = 384_000_000;
/// From this temperature of the SoC (°C), the usual clocks; the maximum again below `COOLED`.
const HOT: f32 = 80.0;
const COOLED: f32 = 70.0;
/// `AppletFocusState_InFocus` (applet.h).
const IN_FOCUS: u32 = 1;

struct Clocks {
    /// CPU, GPU, memory.
    modules: [nx::ServiceSession; 3],
    /// Their clocks at the start, put back out of focus and at exit.
    found: [u32; 3],
    temperature: nx::ServiceSession,
}

static CLOCKS: Mutex<Option<Clocks>> = Mutex::new(None);

impl Clocks {
    fn open() -> Result<Self, String> {
        let check = |what: &str, rc: nx::Result| if rc == 0 { Ok(()) } else { Err(format!("{what} failed ({rc:#x})")) };
        // SAFETY: plain service calls; each session is written by libnx before it is used.
        unsafe {
            check("clkrstInitialize", nx::clkrstInitialize())?;
            check("tsInitialize", nx::tsInitialize())?;
            let mut modules: [nx::ServiceSession; 3] = Default::default();
            for (session, id) in modules.iter_mut().zip([nx::PcvModuleId_CpuBus, nx::PcvModuleId_GPU, nx::PcvModuleId_EMC]) {
                check("clkrstOpenSession", nx::clkrstOpenSession(session, id, 3))?;
            }
            let mut temperature = nx::ServiceSession::default();
            check("tsOpenSession", nx::tsOpenSession(&mut temperature, nx::TsDeviceCode_LocationExternal))?;
            let mut clocks = Clocks { modules, found: [0; 3], temperature };
            clocks.found = clocks.rates()?;
            clocks.temperature()?;
            Ok(clocks)
        }
    }

    fn rates(&mut self) -> Result<[u32; 3], String> {
        let mut rates = [0; 3];
        for (session, hz) in self.modules.iter_mut().zip(rates.iter_mut()) {
            // SAFETY: an open session.
            let rc = unsafe { nx::clkrstGetClockRate(session, hz) };
            if rc != 0 {
                return Err(format!("clkrstGetClockRate failed ({rc:#x})"));
            }
        }
        Ok(rates)
    }

    /// Sets the clocks that differ from `rates`; how many it set.
    fn set(&mut self, rates: [u32; 3]) -> Result<usize, String> {
        let now = self.rates()?;
        let mut set = 0;
        for ((session, hz), was) in self.modules.iter_mut().zip(rates).zip(now) {
            if hz != was {
                // SAFETY: an open session.
                let rc = unsafe { nx::clkrstSetClockRate(session, hz) };
                if rc != 0 {
                    return Err(format!("clkrstSetClockRate({hz}) failed ({rc:#x})"));
                }
                set += 1;
            }
        }
        Ok(set)
    }

    fn temperature(&mut self) -> Result<f32, String> {
        let mut celsius = 0.0;
        // SAFETY: an open session.
        let rc = unsafe { nx::tsSessionGetTemperature(&mut self.temperature, &mut celsius) };
        if rc == 0 { Ok(celsius) } else { Err(format!("tsSessionGetTemperature failed ({rc:#x})")) }
    }
}

fn docked() -> bool {
    // SAFETY: a plain applet call; libnx opens the applet service before main.
    unsafe { nx::appletGetOperationMode() == nx::AppletOperationMode_Console }
}

fn mhz(rates: [u32; 3]) -> String {
    format!("CPU {} MHz, GPU {:.1} MHz, memory {} MHz", rates[0] / 1_000_000, rates[1] as f32 / 1e6, rates[2] / 1_000_000)
}

/// The maximum clocks from now on; false (and the usual ones) if the system refuses them.
pub fn start() -> bool {
    if Path::new(super::DATA_DIR).join("no-max-clocks").exists() {
        log!("clocks: usual (no-max-clocks file)");
        return false;
    }
    // SAFETY: libnx sets it before main and never changes it.
    if unsafe { nx::__nx_applet_type } != nx::AppletType_Application {
        log!("clocks: usual, not an application");
        return false;
    }
    let mut clocks = match Clocks::open() {
        Ok(c) => c,
        Err(e) => {
            log!("clocks: usual, {e}");
            return false;
        },
    };
    let found = clocks.found;
    let celsius = clocks.temperature().unwrap_or(f32::NAN);
    *CLOCKS.lock().unwrap_or_else(|e| e.into_inner()) = Some(clocks);
    let watcher = std::thread::Builder::new().name("clocks".into()).spawn(keep);
    if let Err(e) = watcher {
        CLOCKS.lock().unwrap_or_else(|e| e.into_inner()).take();
        log!("clocks: usual, no thread ({e})");
        return false;
    }
    // SAFETY: registers a plain function for the end of the process.
    unsafe { libc::atexit(put_back) };
    log!("clocks: found {} (SoC {celsius:.0} °C); the maximum from now on", mhz(found));
    true
}

/// Once a second: the maximum, the usual clocks while hot, the found ones out of focus.
fn keep() {
    let mut hot = false;
    let mut last: Option<(bool, bool, bool)> = None;
    loop {
        let mut guard = CLOCKS.lock().unwrap_or_else(|e| e.into_inner());
        let Some(clocks) = guard.as_mut() else { return };
        let celsius = match clocks.temperature() {
            Ok(c) => c,
            Err(e) => {
                // Without the temperature, no maximum.
                let _ = clocks.set(clocks.found);
                guard.take();
                log!("clocks: back to the found ones, {e}");
                return;
            },
        };
        hot = if hot { celsius > COOLED } else { celsius >= HOT };
        let docked = docked();
        // SAFETY: as in `docked`.
        let focused = unsafe { nx::appletGetFocusState() } == IN_FOCUS;
        let rates = if !focused {
            clocks.found
        } else if hot {
            [CPU_USUAL_HZ, if docked { GPU_DOCKED_HZ } else { GPU_USUAL_HANDHELD_HZ }, EMC_HZ]
        } else {
            [CPU_HZ, if docked { GPU_DOCKED_HZ } else { GPU_HANDHELD_HZ }, EMC_HZ]
        };
        match clocks.set(rates) {
            Ok(_) if last != Some((hot, docked, focused)) => {
                let now = clocks.rates().map(mhz).unwrap_or_default();
                let why = if !focused { "out of focus" } else if hot { "hot" } else { "maximum" };
                let mode = if docked { "docked" } else { "handheld" };
                log!("clocks: {why}, {mode}, SoC {celsius:.0} °C: {now}");
                last = Some((hot, docked, focused));
            },
            Ok(_) => {},
            Err(e) => {
                let _ = clocks.set(clocks.found);
                guard.take();
                log!("clocks: back to the found ones, {e}");
                return;
            },
        }
        drop(guard);
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// At exit: the clocks found at the start (the system sets its own at the next mode change).
extern "C" fn put_back() {
    // try_lock: the process may end from inside `keep`.
    if let Ok(mut guard) = CLOCKS.try_lock() {
        if let Some(clocks) = guard.as_mut() {
            let _ = clocks.set(clocks.found);
        }
    }
}
