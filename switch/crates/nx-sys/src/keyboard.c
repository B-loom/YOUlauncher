// The console's software keyboard (libnx's swkbd library applet), for the launcher's text: a
// server's name and address, the offline player name. It covers the screen until the player
// confirms or cancels; the launcher waits meanwhile.

#include <switch.h>
#include <string.h>

// Shows the keyboard: `header` above the field, `guide` greyed in it while empty, `initial`
// already typed, at most `max_len` characters (0: the applet's own limit). 0 once confirmed, with
// the text in `out` (UTF-8, NUL-ended); else libnx's result (cancelled, or the applet did not
// start), `out` empty.
Result nx_keyboard(const char *header, const char *guide, const char *initial, u32 max_len, char *out, size_t out_size) {
    if (out_size == 0) return MAKERESULT(Module_Libnx, LibnxError_BadInput);
    memset(out, 0, out_size);
    SwkbdConfig kbd;
    Result rc = swkbdCreate(&kbd, 0);
    if (R_FAILED(rc)) return rc;
    swkbdConfigMakePresetDefault(&kbd);
    if (header && *header) swkbdConfigSetHeaderText(&kbd, header);
    if (guide && *guide) swkbdConfigSetGuideText(&kbd, guide);
    if (initial && *initial) swkbdConfigSetInitialText(&kbd, initial);
    if (max_len) swkbdConfigSetStringLenMax(&kbd, max_len);
    rc = swkbdShow(&kbd, out, out_size);
    swkbdClose(&kbd);
    if (R_FAILED(rc)) memset(out, 0, out_size);
    return rc;
}
