#include "snow_shot/presentation/capture/screenshotcapturepolicy.h"

#include "snow_capture.h"

#include <QtGlobal>

#include <cstdio>
#include <cstdlib>
#include <initializer_list>

namespace {
using snow_shot::presentation::capture::ScreenshotApiMode;
void require(bool condition, const char* message) {
    if (!condition) {
        std::fprintf(stderr, "%s\n", message);
        std::exit(1);
    }
}

void screenshotSettingsResolveThroughOnePolicy() {
    using namespace snow_shot::presentation::capture;
#ifdef Q_OS_LINUX
    for (const auto* value : {"auto", "dxgi", "wgc", "gdi", "unknown", "",
                              static_cast<const char*>(nullptr)}) {
        require(nativeBackendForNormalScreenshot(screenshotApiModeFromValue(value)) ==
                    SNOW_CAPTURE_BACKEND_AUTO,
                "Linux must let the native X11 session choose its capture backend");
    }
#else
    for (const auto* value : {"auto", "unknown", "", static_cast<const char*>(nullptr)}) {
        require(nativeBackendForNormalScreenshot(screenshotApiModeFromValue(value)) ==
                    SNOW_CAPTURE_SCREENSHOT_BACKEND_DISPLAY_AUTO,
                "Auto and invalid settings must request the native desktop screenshot policy");
    }
    for (const auto mode :
         {ScreenshotApiMode::Dxgi, ScreenshotApiMode::Wgc, ScreenshotApiMode::Gdi}) {
        const auto expected = mode == ScreenshotApiMode::Dxgi  ? SNOW_CAPTURE_BACKEND_DXGI
                              : mode == ScreenshotApiMode::Wgc ? SNOW_CAPTURE_BACKEND_WGC
                                                               : SNOW_CAPTURE_BACKEND_GDI;
        const char* value = mode == ScreenshotApiMode::Dxgi  ? "dxgi"
                            : mode == ScreenshotApiMode::Wgc ? "wgc"
                                                             : "gdi";
        require(screenshotApiModeFromValue(value) == mode &&
                    nativeBackendForNormalScreenshot(mode) == expected,
                "explicit screenshot API settings must override Auto");
    }
#endif
}
} // namespace

int main() {
    screenshotSettingsResolveThroughOnePolicy();
    return 0;
}
