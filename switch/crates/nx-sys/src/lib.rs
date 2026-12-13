//! libnx bindings for YOUlauncher Horizon on the Nintendo Switch.
//!
//! Hand-written, only what the port uses, checked against libnx 4.12's headers. libnx's inline
//! functions (`padInitializeDefault`, `padGetButtons`...) are rewritten in Rust here. On any
//! other target this crate is empty, so the workspace still checks on the PC.

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

#[cfg(all(target_os = "horizon", target_arch = "aarch64"))]
mod switch;
#[cfg(all(target_os = "horizon", target_arch = "aarch64"))]
pub use switch::*;
