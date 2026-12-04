/// At the reporter's measured ceiling of about 1.8 KB per frame, 128 MiB
/// covers about 70k plain frames, including Java's deepest reported 59k case.
#[cfg(not(target_os = "horizon"))]
pub const GUEST_STACK_BYTES: usize = 128 * 1024 * 1024;
/// The Nintendo Switch (Horizon OS, YOUlauncher's port in `switch/`): libnx takes a thread's
/// whole stack from the heap at once, and no mod runs there, so 128 MiB per thread would only
/// eat the game's memory. 6 MiB still holds about 3.4k plain frames.
#[cfg(target_os = "horizon")]
pub const GUEST_STACK_BYTES: usize = 6 * 1024 * 1024;
/// Room for Rust host frames below the guest and synchronous host imports above it.
#[cfg(not(target_os = "horizon"))]
pub const HOST_HEADROOM: usize = 8 * 1024 * 1024;
/// Room for Rust host frames on the Switch (see `GUEST_STACK_BYTES`).
#[cfg(target_os = "horizon")]
pub const HOST_HEADROOM: usize = 1024 * 1024;
