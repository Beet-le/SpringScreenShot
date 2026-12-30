// SPDX-License-Identifier: GPL-3.0-only
#include "snow_shot/platform/screenshotwindownames.h"

namespace snow_shot::platform {
// Export naming falls back to directory/filename tokens until the X11 window
// title query lands in the capture bridge.
storage::ScreenshotExportContext
screenshotWindowNamesForWindow(std::uintptr_t, storage::ScreenshotWindowNameFields) {
    return {};
}

storage::ScreenshotExportContext
screenshotWindowNamesAtPoint(const QPointF&, std::span<const std::uintptr_t>,
                             storage::ScreenshotWindowNameFields) {
    return {};
}
} // namespace snow_shot::platform
