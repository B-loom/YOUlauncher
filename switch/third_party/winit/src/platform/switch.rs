//! Nintendo Switch (YOUlauncher).

/// Takes the screen from YOUlauncher's launcher, which shows its loading screen until then: call
/// it right before the window's first surface is configured.
pub fn claim_screen() {
    crate::platform_impl::claim_screen();
}
