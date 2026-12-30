#include "snow_shot/platform/windowcaptureexclusion.h"

namespace snow_shot::platform {

bool disableWindowTransitionsForCapture(QWidget* window) {
    Q_UNUSED(window);
    // X11 has no per-window transition suppression; callers fall back to hiding the
    // surface through window opacity.
    return false;
}

bool setWindowExcludedFromCapture(QWidget* window, bool excluded) {
    Q_UNUSED(window);
    Q_UNUSED(excluded);
    // X11 capture has no per-window exclusion; supportsWindowCaptureExclusion() stays false.
    return false;
}

std::optional<std::uint32_t> captureWindowId(QWidget* window) {
    Q_UNUSED(window);
    // X11 window IDs are session XIDs rather than macOS CGWindowIDs and are not portable.
    return std::nullopt;
}

} // namespace snow_shot::platform
