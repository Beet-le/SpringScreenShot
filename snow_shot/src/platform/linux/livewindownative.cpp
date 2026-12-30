#include "../../presentation/pinned/livewindownative_p.h"

namespace snow_shot::presentation {

std::optional<LiveWindowTarget> liveWindowTargetAtPoint(const QPoint& nativeDesktopPoint,
                                                        const QVector<quintptr>& excluded) {
    Q_UNUSED(nativeDesktopPoint);
    Q_UNUSED(excluded);
    // Per-window live capture has no X11 backend yet; live window targeting stays unavailable
    // and the screenshot flow reports that no capturable window was found.
    return std::nullopt;
}

namespace live_window_detail {

std::unique_ptr<NativeWindowCapture> createNativeWindowCapture(const LiveWindowTarget& target) {
    Q_UNUSED(target);
    return nullptr;
}

std::unique_ptr<NativeWindowMonitor> createNativeWindowMonitor(const LiveWindowTarget& target) {
    Q_UNUSED(target);
    return nullptr;
}

std::unique_ptr<NativeWindowPresentation>
createNativeWindowPresentation(const LiveWindowTarget& target) {
    Q_UNUSED(target);
    return nullptr;
}

} // namespace live_window_detail
} // namespace snow_shot::presentation
