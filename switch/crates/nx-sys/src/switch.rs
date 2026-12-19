use core::ffi::{c_char, c_int, c_long, c_uint, c_void};

pub type Result = u32;

// --- services/applet.h ---------------------------------------------------------------------

/// `AppletOperationMode`
pub const AppletOperationMode_Handheld: u32 = 0;
pub const AppletOperationMode_Console: u32 = 1;

/// `AppletFocusState`: in focus, or behind the HOME menu / an overlay.
pub const AppletFocusState_InFocus: u32 = 1;
pub const AppletFocusState_OutOfFocus: u32 = 2;
pub const AppletFocusState_Background: u32 = 3;

/// `AppletType` (`__nx_applet_type`): which memory pool the process runs in.
pub const AppletType_Application: i32 = 0;
pub const AppletType_SystemApplication: i32 = 1;

/// `ApmCpuBoostMode` (services/apm.h), the two `appletSetCpuBoostMode` takes: the clocks of the
/// performance mode, or the loading screens' (CPU 1785 MHz, GPU at its minimum).
pub const CpuBoostMode_Normal: u32 = 0;
pub const CpuBoostMode_FastLoad: u32 = 1;

// --- services/hid.h ------------------------------------------------------------------------

pub const HidNpadIdType_No1: u32 = 0;
pub const HidNpadIdType_Handheld: u32 = 0x20;
/// FullKey | Handheld | JoyDual | JoyLeft | JoyRight
pub const HidNpadStyleSet_NpadStandard: u32 = 0x1f;

pub const HidNpadButton_A: u64 = 1 << 0;
pub const HidNpadButton_B: u64 = 1 << 1;
pub const HidNpadButton_X: u64 = 1 << 2;
pub const HidNpadButton_Y: u64 = 1 << 3;
pub const HidNpadButton_StickL: u64 = 1 << 4;
pub const HidNpadButton_StickR: u64 = 1 << 5;
pub const HidNpadButton_L: u64 = 1 << 6;
pub const HidNpadButton_R: u64 = 1 << 7;
pub const HidNpadButton_ZL: u64 = 1 << 8;
pub const HidNpadButton_ZR: u64 = 1 << 9;
pub const HidNpadButton_Plus: u64 = 1 << 10;
pub const HidNpadButton_Minus: u64 = 1 << 11;
pub const HidNpadButton_Left: u64 = 1 << 12;
pub const HidNpadButton_Up: u64 = 1 << 13;
pub const HidNpadButton_Right: u64 = 1 << 14;
pub const HidNpadButton_Down: u64 = 1 << 15;
/// The left stick pushed past libnx's threshold, as buttons.
pub const HidNpadButton_StickLLeft: u64 = 1 << 16;
pub const HidNpadButton_StickLUp: u64 = 1 << 17;
pub const HidNpadButton_StickLRight: u64 = 1 << 18;
pub const HidNpadButton_StickLDown: u64 = 1 << 19;

/// Stick axes run from -JOYSTICK_MAX to JOYSTICK_MAX.
pub const JOYSTICK_MAX: i32 = 0x7fff;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct HidAnalogStickState {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct HidTouchState {
    pub delta_time: u64,
    pub attributes: u32,
    pub finger_id: u32,
    pub x: u32,
    pub y: u32,
    pub diameter_x: u32,
    pub diameter_y: u32,
    pub rotation_angle: u32,
    pub reserved: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct HidTouchScreenState {
    pub sampling_number: u64,
    pub count: i32,
    pub reserved: u32,
    pub touches: [HidTouchState; 16],
}

/// `HidKeyboardState`: `keys` is a bitfield indexed by USB HID usage id (`HidKeyboardKey`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct HidKeyboardState {
    pub sampling_number: u64,
    pub modifiers: u64,
    pub keys: [u64; 4],
}

impl HidKeyboardState {
    pub fn is_down(&self, usage: u8) -> bool {
        self.keys[(usage / 64) as usize] & (1u64 << (usage % 64)) != 0
    }
}

pub const HidKeyboardModifier_Control: u64 = 1 << 0;
pub const HidKeyboardModifier_Shift: u64 = 1 << 1;
pub const HidKeyboardModifier_LeftAlt: u64 = 1 << 2;
pub const HidKeyboardModifier_RightAlt: u64 = 1 << 3;
pub const HidKeyboardModifier_Gui: u64 = 1 << 4;
pub const HidKeyboardModifier_CapsLock: u64 = 1 << 8;

/// `HidMouseState`: `x`/`y` in the 1280x720 screen, deltas in the same units.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct HidMouseState {
    pub sampling_number: u64,
    pub x: i32,
    pub y: i32,
    pub delta_x: i32,
    pub delta_y: i32,
    pub wheel_delta_x: i32,
    pub wheel_delta_y: i32,
    pub buttons: u32,
    pub attributes: u32,
}

pub const HidMouseButton_Left: u32 = 1 << 0;
pub const HidMouseButton_Right: u32 = 1 << 1;
pub const HidMouseButton_Middle: u32 = 1 << 2;
pub const HidMouseButton_Forward: u32 = 1 << 3;
pub const HidMouseButton_Back: u32 = 1 << 4;
/// `HidMouseAttribute_IsConnected`
pub const HidMouseAttribute_IsConnected: u32 = 1 << 1;

// --- runtime/pad.h -------------------------------------------------------------------------

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PadState {
    pub id_mask: u8,
    pub active_id_mask: u8,
    pub read_handheld: bool,
    pub active_handheld: bool,
    pub style_set: u32,
    pub attributes: u32,
    pub buttons_cur: u64,
    pub buttons_old: u64,
    pub sticks: [HidAnalogStickState; 2],
    pub gc_triggers: [u32; 2],
}

impl PadState {
    /// `padInitializeDefault`: player 1 plus the handheld Joy-Con.
    pub fn new_default() -> Self {
        let mut pad = Self::default();
        let mask = (1u64 << HidNpadIdType_No1) | (1u64 << HidNpadIdType_Handheld);
        unsafe { padInitializeWithMask(&mut pad, mask) };
        pad
    }

    pub fn update(&mut self) {
        unsafe { padUpdate(self) };
    }

    /// `padGetButtons`
    pub fn buttons(&self) -> u64 {
        self.buttons_cur
    }

    /// `padGetButtonsDown`: pressed since the last update.
    pub fn buttons_down(&self) -> u64 {
        !self.buttons_old & self.buttons_cur
    }

    /// `padGetButtonsUp`
    pub fn buttons_up(&self) -> u64 {
        self.buttons_old & !self.buttons_cur
    }

    /// `padGetStickPos`: 0 = left stick, 1 = right stick.
    pub fn stick(&self, i: usize) -> HidAnalogStickState {
        self.sticks[i]
    }

    /// `padIsHandheld`
    pub fn is_handheld(&self) -> bool {
        self.active_handheld
    }

    /// `padIsConnected`, the Joy-Con on the console included.
    pub fn is_connected(&self) -> bool {
        self.active_id_mask != 0 || self.active_handheld
    }
}

// --- display/native_window.h ---------------------------------------------------------------

/// Opaque: only passed back to libnx and EGL.
#[repr(C)]
pub struct NWindow {
    _private: [u8; 0],
}

unsafe extern "C" {
    pub fn appletMainLoop() -> bool;
    pub fn appletGetOperationMode() -> u32;
    pub fn appletGetFocusState() -> u32;
    /// `ApmCpuBoostMode`: [`CpuBoostMode_Normal`] or [`CpuBoostMode_FastLoad`]. An application
    /// only (applet.h).
    pub fn appletSetCpuBoostMode(mode: u32) -> Result;
    /// While true, the system does not dim the screen or sleep for lack of input (applet.h:
    /// what a video player sets).
    pub fn appletSetMediaPlaybackState(state: bool) -> Result;
    pub static __nx_applet_type: i32;
    fn appletInitialize() -> Result;
    fn appletExit();
    /// libnx (applet.c): 1 makes appletExit end the whole application, as an NSO's does, instead
    /// of leaving it to the loader (an NRO's default, 0).
    static mut __nx_applet_exit_mode: u32;
    fn svcExitProcess() -> !;

    pub fn padConfigureInput(max_players: u32, style_set: u32);
    pub fn padInitializeWithMask(pad: *mut PadState, mask: u64);
    pub fn padUpdate(pad: *mut PadState);

    pub fn hidInitializeTouchScreen();
    pub fn hidGetTouchScreenStates(states: *mut HidTouchScreenState, count: usize) -> usize;
    pub fn hidInitializeKeyboard();
    pub fn hidGetKeyboardStates(states: *mut HidKeyboardState, count: usize) -> usize;
    pub fn hidInitializeMouse();
    pub fn hidGetMouseStates(states: *mut HidMouseState, count: usize) -> usize;

    pub fn nwindowGetDefault() -> *mut NWindow;
    pub fn nwindowSetDimensions(nw: *mut NWindow, width: u32, height: u32) -> Result;
    pub fn nwindowGetDimensions(nw: *mut NWindow, width: *mut u32, height: *mut u32) -> Result;

    pub fn randomGet(buf: *mut c_void, len: usize);
    fn setsysInitialize() -> Result;
    fn setsysExit();
    fn setsysGetSerialNumber(out: *mut [u8; 0x18]) -> Result;
    fn setInitialize() -> Result;
    fn setExit();
    fn setGetSystemLanguage(language_code: *mut u64) -> Result;
    fn setMakeLanguage(language_code: u64, language: *mut i32) -> Result;
    pub fn svcOutputDebugString(s: *const c_char, size: u64) -> Result;
    pub fn svcGetInfo(out: *mut u64, id0: u32, handle: u32, id1: u64) -> Result;
    /// newlib's heap statistics (`<malloc.h>`).
    pub fn mallinfo() -> Mallinfo;
    /// src/tcache.c: the region of Rust's small blocks (taken from newlib whole) and the bytes of it
    /// handed out so far.
    pub fn nx_heap_stats(region: *mut usize, carved: *mut usize);
    /// src/gpu_guard.c: the most push entries (of 512) and buffers (of 1024) a GPU submission held
    /// when the guard looked, the early submissions, the rescues, and the counts that did not look
    /// like the library's (the guard then stands aside).
    pub fn nx_gpu_push_stats(out: *mut u32);
    /// src/gpu_guard.c, 16 values: the failed GPU submissions (nvGpuChannelKickoff), those a later
    /// try sent, those dropped, the first and the last answer, the command entries left out and the
    /// last answer for them, then the first failure's report: the channel's error notification
    /// (info32, info16, status), its error info (type, info[0..3]), and which of the two were read
    /// (bit 0, bit 1).
    pub fn nx_gpu_kick_stats(out: *mut u32);
    /// src/stdio.c: stdout and stderr, which never fail, go to `console` (an open file; -1 for
    /// nowhere) from now on.
    pub fn nx_stdio_init(console: c_int);
    /// src/stdio.c: they go to the PC (nxlink's socket) instead, while it takes them; then back to
    /// the file.
    pub fn nx_stdio_to_pc(socket: c_int);
    /// src/stdio.c: the bytes to the PC only; 1 if it took them, 0 without a PC or once it stopped.
    pub fn nx_stdio_pc_write(ptr: *const c_char, len: usize) -> c_int;
    /// src/keyboard.c: the software keyboard; 0 and the text in `out` once confirmed.
    fn nx_keyboard(header: *const c_char, guide: *const c_char, initial: *const c_char, max_len: u32, out: *mut c_char, out_size: usize) -> Result;

    pub fn romfsMountSelf(name: *const c_char) -> Result;
    /// `socketInitialize(NULL)`: the default configuration (`socketInitializeDefault`).
    pub fn socketInitialize(config: *const SocketInitConfig) -> Result;
    pub fn socketGetDefaultInitConfig() -> *const SocketInitConfig;
    pub fn nxlinkConnectToHost(redir_stdout: bool, redir_stderr: bool) -> c_int;
}

/// `SocketInitConfig` (runtime/devices/socket.h).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SocketInitConfig {
    pub tcp_tx_buf_size: u32,
    pub tcp_rx_buf_size: u32,
    pub tcp_tx_buf_max_size: u32,
    pub tcp_rx_buf_max_size: u32,
    pub udp_tx_buf_size: u32,
    pub udp_rx_buf_size: u32,
    pub sb_efficiency: u32,
    /// Sessions to the BSD service: a blocking socket call (accept, a read waiting for data) holds
    /// one until it returns, and the other calls wait for a free one. 3 by default.
    pub num_bsd_sessions: u32,
    pub bsd_service_type: u32,
}

pub const CUR_PROCESS_HANDLE: u32 = 0xFFFF_8001;
pub const INFO_TYPE_TOTAL_MEMORY_SIZE: u32 = 6;

/// `struct mallinfo` of devkitA64's newlib (`<malloc.h>`).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Mallinfo {
    /// Bytes the heap took from the system (`sbrk`).
    pub arena: usize,
    pub ordblks: usize,
    pub smblks: usize,
    pub hblks: usize,
    pub hblkhd: usize,
    pub usmblks: usize,
    pub fsmblks: usize,
    /// Bytes allocated.
    pub uordblks: usize,
    pub fordblks: usize,
    pub keepcost: usize,
}

/// The memory the process may use (the application pool, minus what libnx keeps), in bytes.
pub fn total_memory() -> u64 {
    let mut out = 0;
    let rc = unsafe { svcGetInfo(&mut out, INFO_TYPE_TOTAL_MEMORY_SIZE, CUR_PROCESS_HANDLE, 0) };
    if rc == 0 { out } else { 0 }
}

/// Ends the application the way libnx ends an NSO (applet.c, `_appletCleanup` and
/// `_appletExitProcess`): the first `appletExit` only marks the exit, keeping the services; the
/// second, after `appletInitialize` took the reference back, tells the system the application
/// exits (ISelfController Exit, or ExitProcessAndReturn for a library applet), and the system ends
/// the process. `svcExitProcess` alone told the system nothing: on the console it showed "the
/// software was closed because an error occurred" (build38, 09/12/2026). No return to hbloader
/// either, while the game's threads still run in the homebrew's memory.
pub fn exit_application() -> ! {
    // SAFETY: libnx's own exit sequence, from the one thread that ends the process; the system
    // ends it once told. Called with the applet service still open (main has not returned).
    unsafe {
        __nx_applet_exit_mode = 1;
        appletExit();
        appletInitialize();
        appletExit();
    }
    // The system ends the process within moments of the Exit command; if the command failed,
    // the process ends here.
    std::thread::sleep(std::time::Duration::from_secs(5));
    unsafe { svcExitProcess() }
}

/// The console's software keyboard over the screen until the player confirms (the text, trimmed)
/// or cancels (None, as for an empty text). `max_len` characters at most; 0 for no limit of ours.
pub fn keyboard(header: &str, guide: &str, initial: &str, max_len: u32) -> Option<String> {
    let text = |s: &str| std::ffi::CString::new(s.replace('\0', "")).unwrap_or_default();
    let (header, guide, initial) = (text(header), text(guide), text(initial));
    let mut out = vec![0u8; 1024];
    // SAFETY: NUL-ended strings, and `out` with its size; libnx writes at most that, NUL-ended.
    let rc = unsafe { nx_keyboard(header.as_ptr(), guide.as_ptr(), initial.as_ptr(), max_len, out.as_mut_ptr().cast(), out.len()) };
    let end = out.iter().position(|&b| b == 0).unwrap_or(out.len());
    let typed = String::from_utf8_lossy(&out[..end]).trim().to_owned();
    (rc == 0 && !typed.is_empty()).then_some(typed)
}

/// Writes to the kernel debug log (Ryujinx's log, or a debugger on a real Switch).
pub fn debug_log(msg: &str) {
    unsafe { svcOutputDebugString(msg.as_ptr().cast(), msg.len() as u64) };
}

// --- EGL (switch-mesa) ---------------------------------------------------------------------

/// The console's serial number (set:sys, read on the console itself), or None.
pub fn serial_number() -> Option<String> {
    let mut number = [0u8; 0x18];
    let rc = unsafe {
        if setsysInitialize() != 0 {
            return None;
        }
        let rc = setsysGetSerialNumber(&mut number);
        setsysExit();
        rc
    };
    let end = number.iter().position(|b| *b == 0).unwrap_or(number.len());
    (rc == 0 && end > 0).then(|| String::from_utf8_lossy(&number[..end]).into_owned())
}

/// The console's language (System Settings), as Minecraft's language code (`fr_fr`, `en_us`...):
/// libnx's `SetLanguage` in its order.
pub fn system_language() -> Option<&'static str> {
    let mut language = -1i32;
    let rc = unsafe {
        if setInitialize() != 0 {
            return None;
        }
        let mut code = 0u64;
        let mut rc = setGetSystemLanguage(&mut code);
        if rc == 0 {
            rc = setMakeLanguage(code, &mut language);
        }
        setExit();
        rc
    };
    if rc != 0 {
        return None;
    }
    const MINECRAFT: [&str; 18] = [
        "ja_jp", "en_us", "fr_fr", "de_de", "it_it", "es_es", "zh_cn", "ko_kr", "nl_nl", "pt_pt", "ru_ru", "zh_tw", "en_gb",
        "fr_ca", "es_mx", "zh_cn", "zh_tw", "pt_br",
    ];
    usize::try_from(language).ok().and_then(|i| MINECRAFT.get(i).copied())
}

/// The screen handed from YOUlauncher's launcher to the game: the launcher draws its loading
/// screen until the game is about to make its window (winit's Switch `Window::new` asks for the
/// screen), then lets go of its own EGL surface and says so. Without a launcher drawing, the game
/// does not wait.
pub mod handover {
    use std::sync::{Condvar, Mutex};
    use std::time::Duration;

    /// Where the screen is between the launcher and the game.
    struct State {
        /// A launcher draws on the screen.
        held: bool,
        /// The game wants the screen.
        wanted: bool,
        /// The game starts its own GPU work: the launcher must stop drawing.
        quiet_wanted: bool,
        /// The launcher draws no more (its last frame stays on screen).
        quiet: bool,
    }

    static STATE: Mutex<State> = Mutex::new(State { held: false, wanted: false, quiet_wanted: false, quiet: false });
    static CHANGED: Condvar = Condvar::new();

    fn state() -> std::sync::MutexGuard<'static, State> {
        STATE.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The launcher draws its loading screen from now on.
    pub fn begin() {
        *state() = State { held: true, wanted: false, quiet_wanted: false, quiet: false };
    }

    /// The game asks for the screen.
    pub fn wanted() -> bool {
        state().wanted
    }

    /// The launcher has let go of the screen.
    pub fn released() {
        *state() = State { held: false, wanted: false, quiet_wanted: false, quiet: false };
        CHANGED.notify_all();
    }

    /// Whether a launcher draws on the screen (until the game asks for it).
    pub fn held() -> bool {
        state().held
    }

    /// The game is about to use the GPU (its window, before its device): the launcher must stop
    /// drawing first. Two OpenGL contexts submitting at once crash libdrm_nouveau's
    /// pushbuf_submit on the console (build 60, in the launcher's eglSwapBuffers while the game
    /// built its pipelines). Waits (10 s at most) for the launcher to finish its frame.
    pub fn quiet() {
        let mut s = state();
        if !s.held {
            return;
        }
        s.quiet_wanted = true;
        let _ = CHANGED.wait_timeout_while(s, Duration::from_secs(10), |s| s.held && !s.quiet);
    }

    /// The launcher: whether the game asked it to stop drawing.
    pub fn quiet_wanted() -> bool {
        state().quiet_wanted
    }

    /// The launcher: it draws no more, between two frames.
    pub fn quieted() {
        let mut s = state();
        if !s.quiet {
            s.quiet = true;
            CHANGED.notify_all();
        }
    }

    /// The game's window: waits for the launcher to let go of the screen (10 s at most).
    pub fn request() {
        let mut s = state();
        if !s.held {
            return;
        }
        s.wanted = true;
        let _ = CHANGED.wait_timeout_while(s, Duration::from_secs(10), |s| s.held);
    }
}

pub mod egl {
    use core::ffi::{c_char, c_void};

    pub type EGLDisplay = *mut c_void;
    pub type EGLConfig = *mut c_void;
    pub type EGLSurface = *mut c_void;
    pub type EGLContext = *mut c_void;
    pub type EGLint = i32;
    pub type EGLBoolean = u32;
    pub type EGLenum = u32;

    pub const EGL_DEFAULT_DISPLAY: *mut c_void = core::ptr::null_mut();
    pub const EGL_NO_CONTEXT: EGLContext = core::ptr::null_mut();
    pub const EGL_NO_SURFACE: EGLSurface = core::ptr::null_mut();
    pub const EGL_FALSE: EGLBoolean = 0;
    pub const EGL_TRUE: EGLBoolean = 1;
    pub const EGL_NONE: EGLint = 0x3038;
    pub const EGL_RED_SIZE: EGLint = 0x3024;
    pub const EGL_GREEN_SIZE: EGLint = 0x3023;
    pub const EGL_BLUE_SIZE: EGLint = 0x3022;
    pub const EGL_ALPHA_SIZE: EGLint = 0x3021;
    pub const EGL_DEPTH_SIZE: EGLint = 0x3025;
    pub const EGL_STENCIL_SIZE: EGLint = 0x3026;
    pub const EGL_SURFACE_TYPE: EGLint = 0x3033;
    pub const EGL_WINDOW_BIT: EGLint = 0x0004;
    pub const EGL_RENDERABLE_TYPE: EGLint = 0x3040;
    pub const EGL_OPENGL_ES3_BIT: EGLint = 0x0040;
    pub const EGL_OPENGL_ES_API: EGLenum = 0x30A0;
    pub const EGL_CONTEXT_MAJOR_VERSION: EGLint = 0x3098;
    pub const EGL_CONTEXT_MINOR_VERSION: EGLint = 0x30FB;
    pub const EGL_WIDTH: EGLint = 0x3057;
    pub const EGL_HEIGHT: EGLint = 0x3056;

    unsafe extern "C" {
        pub fn eglGetDisplay(display_id: *mut c_void) -> EGLDisplay;
        pub fn eglInitialize(dpy: EGLDisplay, major: *mut EGLint, minor: *mut EGLint) -> EGLBoolean;
        pub fn eglBindAPI(api: EGLenum) -> EGLBoolean;
        pub fn eglChooseConfig(
            dpy: EGLDisplay,
            attrib_list: *const EGLint,
            configs: *mut EGLConfig,
            config_size: EGLint,
            num_config: *mut EGLint,
        ) -> EGLBoolean;
        pub fn eglCreateWindowSurface(
            dpy: EGLDisplay,
            config: EGLConfig,
            win: *mut c_void,
            attrib_list: *const EGLint,
        ) -> EGLSurface;
        pub fn eglCreateContext(
            dpy: EGLDisplay,
            config: EGLConfig,
            share_context: EGLContext,
            attrib_list: *const EGLint,
        ) -> EGLContext;
        pub fn eglMakeCurrent(dpy: EGLDisplay, draw: EGLSurface, read: EGLSurface, ctx: EGLContext) -> EGLBoolean;
        pub fn eglSwapBuffers(dpy: EGLDisplay, surface: EGLSurface) -> EGLBoolean;
        pub fn eglSwapInterval(dpy: EGLDisplay, interval: EGLint) -> EGLBoolean;
        pub fn eglQuerySurface(dpy: EGLDisplay, surface: EGLSurface, attribute: EGLint, value: *mut EGLint) -> EGLBoolean;
        pub fn eglGetProcAddress(procname: *const c_char) -> *const c_void;
        pub fn eglGetError() -> EGLint;
        pub fn eglDestroyContext(dpy: EGLDisplay, ctx: EGLContext) -> EGLBoolean;
        pub fn eglDestroySurface(dpy: EGLDisplay, surface: EGLSurface) -> EGLBoolean;
        pub fn eglTerminate(dpy: EGLDisplay) -> EGLBoolean;
        pub fn eglReleaseThread() -> EGLBoolean;
    }
}

// --- C functions std calls that devkitA64 newlib and libnx do not provide ------------------
//
// std's Horizon support was written for the 3DS, where the `shim-3ds` crate provides these.
// build.rs lists them in `SHIMS`; the app's link passes `-u <name>` for each, so the linker keeps
// them even though only std (linked after this crate) calls them.

/// `getrandom(2)`: libnx's CSPRNG (`csrngGetRandomBytes` through `randomGet`). Never blocks.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getrandom(buf: *mut c_void, buflen: usize, _flags: c_uint) -> isize {
    unsafe { randomGet(buf, buflen) };
    buflen as isize
}

/// The random source of getrandom 0.3 and 0.4 (same symbol and error layout in both).
#[unsafe(no_mangle)]
unsafe extern "Rust" fn __getrandom_v03_custom(dest: *mut u8, len: usize) -> core::result::Result<(), getrandom03::Error> {
    unsafe { randomGet(dest.cast(), len) };
    Ok(())
}

fn getrandom02_fill(dest: &mut [u8]) -> core::result::Result<(), getrandom02::Error> {
    unsafe { randomGet(dest.as_mut_ptr().cast(), dest.len()) };
    Ok(())
}
getrandom02::register_custom_getrandom!(getrandom02_fill);

/// `fchmodat(2)` relative to the current directory only, which is what std uses
/// (`set_permissions` without following links). The SD card's FAT has no links to follow.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fchmodat(dirfd: c_int, path: *const c_char, mode: libc::mode_t, _flags: c_int) -> c_int {
    if dirfd != libc::AT_FDCWD {
        unsafe { *libc::__errno() = libc::ENOSYS };
        return -1;
    }
    unsafe { libc::chmod(path, mode) }
}

// --- pthread keys without devkitPro's limit -------------------------------------------------
//
// Without native TLS (the target has none: libnx keeps the thread pointer where LLVM cannot
// read it), std gives each `thread_local!` its own pthread key, and libsysbase has only a few
// dozen: the game has more and std aborted ("out of TLS keys"). The link wraps the four key
// functions (`-Wl,--wrap=`, app build script) onto these: one real key per thread holds a table
// of every other key's value.

const MAX_KEYS: usize = 4096;
static NEXT_KEY: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(1);
static DESTRUCTORS: [core::sync::atomic::AtomicUsize; MAX_KEYS] =
    [const { core::sync::atomic::AtomicUsize::new(0) }; MAX_KEYS];
/// 0: no base key yet, 1: being made, n >= 2: key n - 2. Not a OnceLock: a contended OnceLock
/// parks the thread, which reads `thread::current`, a thread-local, through these very keys.
static BASE: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

type Values = Vec<*mut c_void>;

unsafe extern "C" {
    fn __real_pthread_key_create(key: *mut libc::pthread_key_t, dtor: Option<unsafe extern "C" fn(*mut c_void)>) -> c_int;
    fn __real_pthread_getspecific(key: libc::pthread_key_t) -> *mut c_void;
    fn __real_pthread_setspecific(key: libc::pthread_key_t, value: *const c_void) -> c_int;
    /// src/tcache.c: empties the calling thread's malloc cache.
    fn nx_tcache_thread_exit();
}

fn base_key() -> libc::pthread_key_t {
    use core::sync::atomic::Ordering;
    loop {
        match BASE.load(Ordering::Acquire) {
            0 => {
                if BASE.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire).is_ok() {
                    let mut key = 0;
                    let rc = unsafe { __real_pthread_key_create(&mut key, Some(run_destructors)) };
                    if rc != 0 {
                        debug_log("no pthread key left for the key table
");
                        unsafe { libc::abort() };
                    }
                    BASE.store(key as usize + 2, Ordering::Release);
                    return key;
                }
            },
            1 => core::hint::spin_loop(),
            n => return (n - 2) as libc::pthread_key_t,
        }
    }
}

fn values() -> *mut Values {
    unsafe { __real_pthread_getspecific(base_key()) as *mut Values }
}

/// At thread exit: POSIX's rounds of destructors over the thread's values.
unsafe extern "C" fn run_destructors(table: *mut c_void) {
    let table = table as *mut Values;
    // Keep the table reachable while destructors run: they may read or set other keys.
    unsafe { __real_pthread_setspecific(base_key(), table as *const c_void) };
    for _ in 0..4 {
        let mut ran = false;
        let len = unsafe { (&*table).len() };
        for key in 1..len {
            // A destructor may grow the table: index it afresh each time.
            let value = unsafe { (&*table)[key] };
            let dtor = DESTRUCTORS[key].load(core::sync::atomic::Ordering::Acquire);
            if value.is_null() || dtor == 0 {
                continue;
            }
            unsafe { (&mut *table)[key] = core::ptr::null_mut() };
            let dtor: unsafe extern "C" fn(*mut c_void) = unsafe { core::mem::transmute(dtor) };
            unsafe { dtor(value) };
            ran = true;
        }
        if !ran {
            break;
        }
    }
    unsafe {
        __real_pthread_setspecific(base_key(), core::ptr::null());
        drop(Box::from_raw(table));
        // Last: the thread's malloc cache (src/tcache.c), after every free above.
        nx_tcache_thread_exit();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap_pthread_key_create(
    key: *mut libc::pthread_key_t,
    dtor: Option<unsafe extern "C" fn(*mut c_void)>,
) -> c_int {
    base_key();
    let id = NEXT_KEY.fetch_add(1, core::sync::atomic::Ordering::AcqRel);
    if id >= MAX_KEYS {
        return libc::EAGAIN;
    }
    DESTRUCTORS[id].store(dtor.map_or(0, |f| f as usize), core::sync::atomic::Ordering::Release);
    unsafe { *key = id as libc::pthread_key_t };
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap_pthread_key_delete(key: libc::pthread_key_t) -> c_int {
    match DESTRUCTORS.get(key as usize) {
        Some(slot) => {
            slot.store(0, core::sync::atomic::Ordering::Release);
            0
        },
        None => libc::EINVAL,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap_pthread_getspecific(key: libc::pthread_key_t) -> *mut c_void {
    let table = values();
    if table.is_null() {
        return core::ptr::null_mut();
    }
    unsafe { (&*table).get(key as usize).copied().unwrap_or(core::ptr::null_mut()) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap_pthread_setspecific(key: libc::pthread_key_t, value: *const c_void) -> c_int {
    let key = key as usize;
    if key == 0 || key >= MAX_KEYS {
        return libc::EINVAL;
    }
    let mut table = values();
    if table.is_null() {
        if value.is_null() {
            return 0;
        }
        table = Box::into_raw(Box::new(Values::new()));
        unsafe { __real_pthread_setspecific(base_key(), table as *const c_void) };
    }
    let table = unsafe { &mut *table };
    if table.len() <= key {
        table.resize(key + 1, core::ptr::null_mut());
    }
    table[key] = value as *mut c_void;
    0
}

// --- pthread mutexes that spin before sleeping -----------------------------------------------
//
// std's Mutex is a pthread mutex here, and libsysbase's goes to libnx's mutexLock, which asks the
// kernel (svcArbitrateLock) at the first contention. Most of the engine's locks are held for a
// few instructions: retrying a little first spares the two kernel calls and the thread switch.

const MUTEX_SPINS: u32 = 16;

unsafe extern "C" {
    fn __real_pthread_mutex_lock(mutex: *mut libc::pthread_mutex_t) -> c_int;
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap_pthread_mutex_lock(mutex: *mut libc::pthread_mutex_t) -> c_int {
    for _ in 0..MUTEX_SPINS {
        if unsafe { libc::pthread_mutex_trylock(mutex) } == 0 {
            return 0;
        }
        core::hint::spin_loop();
    }
    unsafe { __real_pthread_mutex_lock(mutex) }
}

// newlib's own locks (malloc's, stdio's) are libnx recursive mutexes, asked of the kernel at the
// first contention too: on the console, loading threads waited in svcArbitrateLock under
// _malloc_r and _free_r for 46 to 81 % of their samples. A malloc holds that lock for a few
// hundred nanoseconds; a kernel wait and wake costs more.

const LIBC_LOCK_SPINS: u32 = 64;

unsafe extern "C" {
    fn __real___libc_lock_acquire_recursive(lock: *mut c_void);
    /// 0 once the lock is held (libsysbase, libnx's `rmutexTryLock`).
    fn __libc_lock_try_acquire_recursive(lock: *mut c_void) -> c_int;
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap___libc_lock_acquire_recursive(lock: *mut c_void) {
    for _ in 0..LIBC_LOCK_SPINS {
        if unsafe { __libc_lock_try_acquire_recursive(lock) } == 0 {
            return;
        }
        core::hint::spin_loop();
    }
    unsafe { __real___libc_lock_acquire_recursive(lock) }
}

// --- rename(2) that replaces its target -----------------------------------------------------
//
// POSIX `rename` replaces an existing target; libnx's (the FS service's RenameFile) fails with
// EEXIST. The game saves by writing a temporary file and renaming it over the old one (worlds,
// options, caches): every save after the first failed. The link wraps `rename` (`-Wl,--wrap=`)
// onto this: on EEXIST it removes the target, then renames. Not atomic: if the game stops
// between the two, the new contents are still in the temporary file.

unsafe extern "C" {
    fn __real_rename(old: *const c_char, new: *const c_char) -> c_int;
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap_rename(old: *const c_char, new: *const c_char) -> c_int {
    unsafe {
        if __real_rename(old, new) == 0 {
            return 0;
        }
        if *libc::__errno() != libc::EEXIST {
            return -1;
        }
        // The SD card's FAT ignores case: "a" and "A" are the same file, which must not be
        // removed. Its files have no inode numbers to compare.
        let (from_name, to_name) = (core::ffi::CStr::from_ptr(old), core::ffi::CStr::from_ptr(new));
        if from_name.to_bytes().eq_ignore_ascii_case(to_name.to_bytes()) {
            return if from_name == to_name { 0 } else { -1 };
        }
        let mut from: libc::stat = core::mem::zeroed();
        let mut to: libc::stat = core::mem::zeroed();
        if libc::stat(old, &mut from) != 0 || libc::stat(new, &mut to) != 0 {
            return -1;
        }
        let is_dir = |s: &libc::stat| s.st_mode & libc::S_IFMT == libc::S_IFDIR;
        let removed = match (is_dir(&from), is_dir(&to)) {
            (false, false) => libc::unlink(new),
            // As POSIX: only an empty folder is replaced (rmdir fails otherwise).
            (true, true) => libc::rmdir(new),
            (true, false) => {
                *libc::__errno() = libc::ENOTDIR;
                return -1;
            }
            (false, true) => {
                *libc::__errno() = libc::EISDIR;
                return -1;
            }
        };
        if removed != 0 {
            return -1;
        }
        __real_rename(old, new)
    }
}

/// Serialises [`pread`] and [`pwrite`], which move the shared file offset and put it back.
static POSITIONED: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// `pread(2)`: newlib has none. Seek, read, seek back, one positioned call at a time.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pread(fd: c_int, buf: *mut c_void, count: usize, offset: libc::off_t) -> isize {
    let _guard = POSITIONED.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let before = libc::lseek(fd, 0, libc::SEEK_CUR);
        if before < 0 || libc::lseek(fd, offset, libc::SEEK_SET) < 0 {
            return -1;
        }
        let read = libc::read(fd, buf, count);
        let errno = *libc::__errno();
        libc::lseek(fd, before, libc::SEEK_SET);
        *libc::__errno() = errno;
        read
    }
}

/// `pwrite(2)`, as [`pread`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pwrite(fd: c_int, buf: *const c_void, count: usize, offset: libc::off_t) -> isize {
    let _guard = POSITIONED.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let before = libc::lseek(fd, 0, libc::SEEK_CUR);
        if before < 0 || libc::lseek(fd, offset, libc::SEEK_SET) < 0 {
            return -1;
        }
        let written = libc::write(fd, buf, count);
        let errno = *libc::__errno();
        libc::lseek(fd, before, libc::SEEK_SET);
        *libc::__errno() = errno;
        written
    }
}

// --- services/clkrst.h, services/ts.h: clocks and temperature ------------------------------
//
// clkrst (8.0.0+) sets a module's clock as the system's own performance configurations do; ts
// reads the temperature sensor (TMP451, whose remote diode is on the SoC).

/// libnx's `Service` (sf/service.h): the whole of `ClkrstSession` and of `TsSession`.
#[repr(C)]
#[derive(Default)]
pub struct ServiceSession {
    session: u32,
    own_handle: u32,
    object_id: u32,
    pointer_buffer_size: u16,
}

/// `PcvModuleId` (services/pcv.h).
pub const PcvModuleId_CpuBus: u32 = 0x4000_0001;
pub const PcvModuleId_GPU: u32 = 0x4000_0002;
pub const PcvModuleId_EMC: u32 = 0x4000_0039;
/// `TsDeviceCode_LocationExternal` (services/ts.h): the SoC.
pub const TsDeviceCode_LocationExternal: u32 = 0x4100_0002;

unsafe extern "C" {
    pub fn clkrstInitialize() -> Result;
    /// `unk`: 3 in the system's own modules.
    pub fn clkrstOpenSession(session: *mut ServiceSession, module_id: u32, unk: u32) -> Result;
    pub fn clkrstSetClockRate(session: *mut ServiceSession, hz: u32) -> Result;
    pub fn clkrstGetClockRate(session: *mut ServiceSession, hz: *mut u32) -> Result;
    pub fn tsInitialize() -> Result;
    /// 8.0.0+.
    pub fn tsOpenSession(session: *mut ServiceSession, device_code: u32) -> Result;
    /// 10.0.0+: degrees Celsius.
    pub fn tsSessionGetTemperature(session: *mut ServiceSession, temperature: *mut f32) -> Result;
}

// --- a preferred core for each thread ---------------------------------------------------------
//
// libnx's pthread_create (newlib.o, `__syscall_thread_create`) starts each thread with
// `threadCreate(.., 0x3B, -2)`, on the process's default core, then allows it every core of the
// process with no preferred one (`svcSetThreadCoreMask(handle, -1, process mask)`): the kernel
// moves it to another core when that core has nothing to run. Each thread started through
// `__wrap_pthread_create` takes a preferred core in turn instead. On the console (7 December 2026,
// one run before and one after): the world's generation data loaded in 370 s instead of 629, the
// resources in 413 s instead of 560; the world's frame rate stayed at 0.6 per second.

unsafe extern "C" {
    fn svcSetThreadCoreMask(handle: u32, preferred_core: i32, affinity_mask: u32) -> Result;
    fn svcGetCurrentProcessorNumber() -> u32;
}

/// The core the calling thread runs on.
pub fn current_core() -> u32 {
    unsafe { svcGetCurrentProcessorNumber() }
}

const CUR_THREAD_HANDLE: u32 = 0xFFFF_8000;
const INFO_TYPE_CORE_MASK: u32 = 0;

/// The cores the game's threads may run on: the process's, without core 3 (the system's).
pub fn game_cores() -> u32 {
    static MASK: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *MASK.get_or_init(|| {
        let mut mask = 0;
        let rc = unsafe { svcGetInfo(&mut mask, INFO_TYPE_CORE_MASK, CUR_PROCESS_HANDLE, 0) };
        let mask = if rc == 0 { mask as u32 } else { 0 };
        if mask & 0b111 != 0 { mask & 0b111 } else { mask }
    })
}

// From the second core: the main thread stays on the first (the process's default).
static NEXT_CORE: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(1);
static SPREAD_FAILURES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
static SPREAD_RESULT: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

/// The threads that could not leave the default core, and the last refusal's result code.
pub fn spread_failures() -> (u32, Result) {
    use core::sync::atomic::Ordering::Relaxed;
    (SPREAD_FAILURES.load(Relaxed), SPREAD_RESULT.load(Relaxed))
}

fn spread_over_cores() {
    use core::sync::atomic::Ordering::Relaxed;
    let mask = game_cores();
    let cores = mask.count_ones();
    if cores < 2 {
        return;
    }
    // The n-th set bit of the mask, n taken in turn.
    let mut n = NEXT_CORE.fetch_add(1, Relaxed) % cores;
    let mut preferred = 0;
    for core in 0..32 {
        if mask & (1 << core) != 0 {
            if n == 0 {
                preferred = core;
                break;
            }
            n -= 1;
        }
    }
    let rc = unsafe { svcSetThreadCoreMask(CUR_THREAD_HANDLE, preferred as i32, mask) };
    if rc != 0 {
        SPREAD_FAILURES.fetch_add(1, Relaxed);
        SPREAD_RESULT.store(rc, Relaxed);
    }
}

// --- detached threads, joined once they end ----------------------------------------------------
//
// libsysbase's pthread_detach does nothing on libnx: a thread's kernel handle and stack stay until
// someone joins it. std detaches every thread whose JoinHandle is dropped, and the game starts
// short-lived ones all the time (the sound's device probe every second, loaders, saves). On the
// console, 84 s after the sound opened, starting a thread failed with ENOMEM ("could not look at
// the audio devices: Not enough space", every second after that). The link wraps pthread_create,
// pthread_join and pthread_detach onto these: each thread notes when its function has returned,
// and a reaper thread joins the detached ones that have. Idea from Lciarallo/horizon-nx (GPL-3.0).

type ThreadStart = extern "C" fn(*mut c_void) -> *mut c_void;

unsafe extern "C" {
    fn __real_pthread_create(
        thread: *mut libc::pthread_t,
        attr: *const libc::pthread_attr_t,
        start: ThreadStart,
        arg: *mut c_void,
    ) -> c_int;
    fn __real_pthread_join(thread: libc::pthread_t, value: *mut *mut c_void) -> c_int;
}

/// What a thread runs, and the flag it raises when that returned.
struct Start {
    start: ThreadStart,
    arg: *mut c_void,
    done: std::sync::Arc<core::sync::atomic::AtomicBool>,
}

struct Tracked {
    thread: libc::pthread_t,
    done: std::sync::Arc<core::sync::atomic::AtomicBool>,
    detached: bool,
}

/// The threads started and neither joined nor reaped yet.
static THREADS: std::sync::Mutex<Vec<Tracked>> = std::sync::Mutex::new(Vec::new());

fn threads() -> std::sync::MutexGuard<'static, Vec<Tracked>> {
    THREADS.lock().unwrap_or_else(|e| e.into_inner())
}

extern "C" fn tracked_start(start: *mut c_void) -> *mut c_void {
    // SAFETY: the Box `__wrap_pthread_create` handed to this thread alone.
    let start = unsafe { Box::from_raw(start.cast::<Start>()) };
    spread_over_cores();
    let value = (start.start)(start.arg);
    start.done.store(true, core::sync::atomic::Ordering::Release);
    value
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap_pthread_create(
    thread: *mut libc::pthread_t,
    attr: *const libc::pthread_attr_t,
    start: ThreadStart,
    arg: *mut c_void,
) -> c_int {
    let done = std::sync::Arc::new(core::sync::atomic::AtomicBool::new(false));
    let boxed = Box::into_raw(Box::new(Start { start, arg, done: done.clone() }));
    // A refused start (ENOMEM, EAGAIN): the process's threads or their stacks ran out, often to
    // threads that have returned and wait for the reaper's next round (loading a server's big
    // resource pack starts many at once). Those are joined at once and the start tried again, for
    // up to two seconds, before the error goes back: std's `thread::spawn` panics on it, and the
    // game ended on "failed to spawn thread: Not enough space" (build 52, 12/12/2026).
    let mut rc = 0;
    for attempt in 0..40 {
        rc = unsafe { __real_pthread_create(thread, attr, tracked_start, boxed.cast()) };
        if rc == 0 {
            break;
        }
        let reaped = reap_finished();
        if attempt == 0 {
            eprintln!(
                "threads: a start refused (error {rc}), {} still open, {reaped} finished ones joined; trying again",
                threads().len()
            );
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    if rc != 0 {
        eprintln!("threads: a start still refused after 2 s (error {rc}), {} open", threads().len());
        drop(unsafe { Box::from_raw(boxed) });
        return rc;
    }
    threads().push(Tracked { thread: unsafe { *thread }, done, detached: false });
    0
}

/// Joins the detached threads whose function has returned (their handles and stacks freed), and
/// says how many.
fn reap_finished() -> usize {
    let mut finished = Vec::new();
    threads().retain(|t| {
        let reap = t.detached && t.done.load(core::sync::atomic::Ordering::Acquire);
        if reap {
            finished.push(t.thread);
        }
        !reap
    });
    for &thread in &finished {
        unsafe { __real_pthread_join(thread, core::ptr::null_mut()) };
    }
    finished.len()
}

/// The thread leaves the list once joined, not before: the homebrew's first thread joins the game's
/// main thread as soon as it starts it, and `sample` never saw that one (build35, 08/12/2026).
/// Until then its handle stays open; `sample` skips it once its function has returned.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap_pthread_join(thread: libc::pthread_t, value: *mut *mut c_void) -> c_int {
    let rc = unsafe { __real_pthread_join(thread, value) };
    threads().retain(|t| t.thread != thread);
    rc
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap_pthread_detach(thread: libc::pthread_t) -> c_int {
    if let Some(t) = threads().iter_mut().find(|t| t.thread == thread) {
        t.detached = true;
    }
    start_reaper();
    0
}

/// Joins, twice a second, the detached threads whose function has returned. Started by the first
/// detach; its own JoinHandle, dropped, comes back through `__wrap_pthread_detach`.
fn start_reaper() {
    use core::sync::atomic::{AtomicBool, Ordering};
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = std::thread::Builder::new().name("thread reaper".into()).stack_size(64 << 10).spawn(|| {
        loop {
            std::thread::sleep(std::time::Duration::from_millis(500));
            reap_finished();
        }
    });
    if spawned.is_err() {
        STARTED.store(false, Ordering::Release);
    }
}

// --- where the threads are: samples of their program counter ---------------------------------
//
// The engine's profiler times named spans; which functions a slow span spends its time in needs
// samples of each thread's program counter, which the PC takes with signals, and the console has
// none. `sample` pauses each thread started through `__wrap_pthread_create` in turn
// (svcSetThreadActivity), reads its registers (svcGetThreadContext3: a paused thread of this
// process) and lets it go, `rate` times a second. Only the threads that ran since the round before
// (their CPU time, svcGetInfo ThreadTickCount): the others wait in the kernel. The THREADS lock is
// held through a round, so no thread of it is joined (its handle closed) meanwhile, and nothing is
// allocated while a thread is paused: it may hold the heap's lock.
//
// The engine is built without frame pointers (x29 is an ordinary register in its code): besides
// the program counter and the link register, a sample keeps the words of the thread's stack that
// point just after a call instruction (BL, BLR) in the code, which are mostly the return addresses
// of the calls under way, sometimes stale ones of calls already returned.

#[repr(C, align(16))]
struct ThreadContext {
    gprs: [u64; 29],
    fp: u64,
    lr: u64,
    sp: u64,
    pc: u64,
    psr: u32,
    fpu: [u128; 32],
    fpcr: u32,
    fpsr: u32,
    tpidr: u64,
}

// libnx's svc.h: 0x320 bytes.
const _: () = assert!(core::mem::size_of::<ThreadContext>() == 0x320);

unsafe extern "C" {
    fn svcSetThreadActivity(handle: u32, paused: u32) -> Result;
    fn svcGetThreadContext3(context: *mut ThreadContext, handle: u32) -> Result;
    fn svcGetThreadPriority(priority: *mut u32, handle: u32) -> Result;
    fn svcSetThreadPriority(handle: u32, priority: u32) -> Result;
    fn svcQueryMemory(info: *mut MemoryInfo, page_info: *mut u32, address: u64) -> Result;
}

/// libnx's `MemoryInfo` (svc.h).
#[repr(C)]
#[derive(Default)]
struct MemoryInfo {
    address: u64,
    size: u64,
    kind: u32,
    attributes: u32,
    permissions: u32,
    ipc_count: u32,
    device_count: u32,
    padding: u32,
}

/// The homebrew's code where it is loaded: the mapping that holds this function. (switch.ld's
/// `__start__` is an absolute symbol, 0, that the loader does not move.)
fn code_range() -> core::ops::Range<usize> {
    let mut info = MemoryInfo::default();
    let mut page = 0;
    let rc = unsafe { svcQueryMemory(&mut info, &mut page, code_range as usize as u64) };
    if rc != 0 {
        return 0..0;
    }
    info.address as usize..(info.address + info.size) as usize
}

/// `InfoType_ThreadTickCount` (svc.h, 13.0.0+; before it, 0xF0000002, which newer kernels refuse with
/// 0xF001).
const INFO_TYPE_THREAD_TICK_COUNT: u32 = 25;
/// The words of a stack looked at for return addresses, and the most kept.
const STACK_WORDS: usize = 4096;
const MAX_RETURNS: usize = 48;
/// Above the threads the engine favours (horizon-threads `favour_current`: 0x2C), so that the
/// rounds keep their pace on busy cores.
const SAMPLER_PRIORITY: u32 = 0x2A;

/// The system ticks (19.2 MHz) a thread has run, on every core; the result code of a refusal.
fn thread_ticks(handle: u32) -> core::result::Result<u64, Result> {
    let mut ticks = 0;
    match unsafe { svcGetInfo(&mut ticks, INFO_TYPE_THREAD_TICK_COUNT, handle, u64::MAX) } {
        0 => Ok(ticks),
        rc => Err(rc),
    }
}

/// libnx's `Thread` at the start of the `struct __pthread_t` a `pthread_t` points to: its kernel
/// handle, and its stack where the thread sees it (the mirror) with its size.
struct LibnxThread {
    handle: u32,
    stack: core::ops::Range<usize>,
}

fn libnx_thread(thread: libc::pthread_t) -> LibnxThread {
    let at = thread as usize;
    let (handle, mirror, size) = unsafe {
        (*(at as *const u32), *((at + 16) as *const usize), *((at + 24) as *const usize))
    };
    let stack = if size > 0 && size < 1 << 30 { mirror..mirror.saturating_add(size) } else { 0..0 };
    LibnxThread { handle, stack }
}

/// One thread of a sampling run.
struct Sampled {
    thread: libc::pthread_t,
    handle: u32,
    last_ticks: u64,
    ticks: u64,
    samples: u32,
    /// The last refusal: what (1 CPU time, 2 pause, 3 registers) and its result code.
    failed: Option<(u32, Result)>,
}

/// Samples the threads for `seconds`, `rate` rounds a second. The answer, little-endian u32 words
/// (switch/tools/samples.py reads it): `NXS1`, the load address (low, high), the code's length,
/// the rate, the rounds; then a record per sample, `1, thread, pc, lr, n` and `n` return
/// addresses; then one per thread, `2, thread, CPU ticks (low, high), samples`, and one per
/// thread that could not be sampled, `3, thread, handle, why, result` (why: 1 its CPU time, 2 the
/// pause, 3 its registers; the last refusal). Addresses are offsets in the code (`u32::MAX`:
/// outside it). A thread whose CPU time cannot be read is sampled every round.
pub fn sample(seconds: f32, rate: u32) -> Vec<u32> {
    use core::sync::atomic::Ordering;
    let code = code_range();
    let base = code.start;
    let offset = |address: u64| -> u32 {
        let address = address as usize;
        if code.contains(&address) { (address - base) as u32 } else { u32::MAX }
    };
    // A word of the stack that points just after a BL or BLR in the code.
    let returns_to = |word: usize| -> bool {
        word > code.start && word < code.end && word % 4 == 0 && {
            let before = unsafe { *((word - 4) as *const u32) };
            before & 0xFC00_0000 == 0x9400_0000 || before & 0xFFFF_FC1F == 0xD63F_0000
        }
    };

    let mut priority = 0;
    let old_priority = (unsafe { svcGetThreadPriority(&mut priority, CUR_THREAD_HANDLE) } == 0).then_some(priority);
    let _ = unsafe { svcSetThreadPriority(CUR_THREAD_HANDLE, SAMPLER_PRIORITY) };

    let rate = rate.clamp(1, 1000);
    let period = std::time::Duration::from_secs_f64(1.0 / f64::from(rate));
    let end = std::time::Instant::now() + std::time::Duration::from_secs_f32(seconds.clamp(0.1, 50.0));
    let me = unsafe { libc::pthread_self() };
    let mut out = vec![0x3153_584E, base as u32, (base as u64 >> 32) as u32, (code.end - code.start) as u32, rate, 0];
    let mut seen: Vec<Sampled> = Vec::new();
    let mut ran = Vec::new();
    let mut rounds = 0u32;
    let mut next = std::time::Instant::now();
    while std::time::Instant::now() < end {
        {
            let threads = threads();
            // Nothing paused yet: what grows here may allocate.
            ran.clear();
            for t in threads.iter() {
                if t.thread == me || t.done.load(Ordering::Acquire) {
                    continue;
                }
                let lt = libnx_thread(t.thread);
                let ticks = thread_ticks(lt.handle);
                let index = match seen.iter().position(|s| s.thread == t.thread) {
                    Some(i) => i,
                    None => {
                        let last_ticks = ticks.map_or(0, |t| t.saturating_sub(1));
                        seen.push(Sampled { thread: t.thread, handle: lt.handle, last_ticks, ticks: 0, samples: 0, failed: None });
                        seen.len() - 1
                    },
                };
                let s = &mut seen[index];
                match ticks {
                    Ok(ticks) if ticks > s.last_ticks => {
                        s.ticks += ticks - s.last_ticks;
                        s.last_ticks = ticks;
                        ran.push((index, lt));
                    },
                    Ok(_) => {},
                    Err(rc) => {
                        s.failed = Some((1, rc));
                        ran.push((index, lt));
                    },
                }
            }
            out.reserve(ran.len() * (5 + MAX_RETURNS));
            for (index, lt) in &ran {
                let rc = unsafe { svcSetThreadActivity(lt.handle, 1) };
                if rc != 0 {
                    seen[*index].failed = Some((2, rc));
                    continue;
                }
                let mut context: ThreadContext = unsafe { core::mem::zeroed() };
                let rc = unsafe { svcGetThreadContext3(&mut context, lt.handle) };
                let got = rc == 0;
                if !got {
                    seen[*index].failed = Some((3, rc));
                }
                if got {
                    let header = out.len();
                    out.extend_from_slice(&[1, *index as u32, offset(context.pc), offset(context.lr), 0]);
                    let sp = context.sp as usize;
                    if lt.stack.contains(&sp) && sp % 8 == 0 {
                        let words = ((lt.stack.end - sp) / 8).min(STACK_WORDS);
                        let mut found = 0u32;
                        for i in 0..words {
                            let word = unsafe { *((sp + i * 8) as *const usize) };
                            if returns_to(word) {
                                out.push((word - base) as u32);
                                found += 1;
                                if found as usize == MAX_RETURNS {
                                    break;
                                }
                            }
                        }
                        out[header + 4] = found;
                    }
                }
                let _ = unsafe { svcSetThreadActivity(lt.handle, 0) };
                if got {
                    seen[*index].samples += 1;
                }
            }
        }
        rounds += 1;
        next += period;
        let now = std::time::Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else {
            next = now;
        }
    }
    out[5] = rounds;
    for (index, s) in seen.iter().enumerate() {
        out.extend_from_slice(&[2, index as u32, s.ticks as u32, (s.ticks >> 32) as u32, s.samples]);
        if let Some((why, rc)) = s.failed {
            out.extend_from_slice(&[3, index as u32, s.handle, why, rc]);
        }
    }
    if let Some(priority) = old_priority {
        let _ = unsafe { svcSetThreadPriority(CUR_THREAD_HANDLE, priority) };
    }
    out
}

/// `sysconf(3)`: the page size, and the three CPU cores an application may use (cores 0 to 2;
/// core 3 belongs to the system).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sysconf(name: c_int) -> c_long {
    match name {
        libc::_SC_PAGESIZE => 0x1000,
        libc::_SC_NPROCESSORS_CONF | libc::_SC_NPROCESSORS_ONLN => 3,
        _ => {
            unsafe { *libc::__errno() = libc::EINVAL };
            -1
        }
    }
}
