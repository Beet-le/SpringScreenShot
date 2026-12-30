// SPDX-License-Identifier: GPL-3.0-or-later

#include "snow_shot/platform/linux/windowinputtransparent.h"

#include <QGuiApplication>
#include <QSet>
#include <QString>
#include <QWidget>

#include <X11/Xlib.h>
#include <X11/extensions/shape.h>

#include <optional>

namespace snow_shot::platform::linux {
namespace {

struct X11ErrorTrap {
    Display* display = nullptr;
    int errorCode = 0;
};

X11ErrorTrap* g_activeX11ErrorTrap = nullptr;
XErrorHandler g_previousX11ErrorHandler = nullptr;
bool g_x11ErrorHandlerInstalled = false;

int snowX11ErrorHandler(Display* display, XErrorEvent* event) {
    if (g_activeX11ErrorTrap != nullptr && event != nullptr &&
        event->display == g_activeX11ErrorTrap->display) {
        if (g_activeX11ErrorTrap->errorCode == 0) {
            g_activeX11ErrorTrap->errorCode = static_cast<int>(event->error_code);
        }
        return 0;
    }
    if (g_previousX11ErrorHandler != nullptr) {
        return g_previousX11ErrorHandler(display, event);
    }
    return 0;
}

void installX11ErrorHandler() {
    if (g_x11ErrorHandlerInstalled) {
        return;
    }
    g_previousX11ErrorHandler = XSetErrorHandler(snowX11ErrorHandler);
    g_x11ErrorHandlerInstalled = true;
}

// X11 cannot cheaply report whether the current input shape is the default or an
// explicit empty region, so remember the windows this process cleared.
QSet<WId>& transparentWindows() {
    static QSet<WId> windows;
    return windows;
}

} // namespace

std::optional<bool> setWindowInputTransparent(QWidget* window, bool transparent) {
    if (window == nullptr || window->internalWinId() == 0 ||
        QGuiApplication::platformName() != QStringLiteral("xcb")) {
        return std::nullopt;
    }
    Display* display = XOpenDisplay(nullptr);
    if (display == nullptr) {
        return std::nullopt;
    }
    const WId windowId = window->internalWinId();
    int eventBase = 0;
    int errorBase = 0;
    bool succeeded = false;
    if (XShapeQueryExtension(display, &eventBase, &errorBase) != 0) {
        installX11ErrorHandler();
        X11ErrorTrap trap{display, 0};
        X11ErrorTrap* previousTrap = g_activeX11ErrorTrap;
        g_activeX11ErrorTrap = &trap;
        if (transparent) {
            // An empty input rectangle set makes the server skip this window during
            // pointer hit testing while the window keeps painting normally.
            XShapeCombineRectangles(display, static_cast<Window>(windowId), ShapeInput, 0, 0,
                                    nullptr, 0, ShapeSet, Unsorted);
        } else {
            XShapeCombineMask(display, static_cast<Window>(windowId), ShapeInput, 0, 0, None,
                              ShapeSet);
        }
        XSync(display, False);
        g_activeX11ErrorTrap = previousTrap;
        succeeded = trap.errorCode == 0;
    }
    XCloseDisplay(display);
    if (!succeeded) {
        return std::nullopt;
    }
    const bool previous = transparentWindows().contains(windowId);
    if (transparent) {
        transparentWindows().insert(windowId);
    } else {
        transparentWindows().remove(windowId);
    }
    return previous;
}

} // namespace snow_shot::platform::linux
