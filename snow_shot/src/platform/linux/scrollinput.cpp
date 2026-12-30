#include "snow_shot/platform/windows/scrollinput.h"

#include <QPoint>
#include <QRect>

#include <cstdint>

// XTest wheel injection lives in snow-capture-c so the Rust X11 backend owns
// the connection handling.
extern "C" int32_t snow_capture_send_wheel_scroll(int32_t x, int32_t y, int32_t vertical_steps,
                                                  int32_t horizontal_steps);

namespace snow_shot::platform::windows {
namespace {
constexpr int kWheelDeltaPerStep = 120;
} // namespace

ScrollInputResult sendScrollingWheelStep(const QRect& physicalSelection,
                                         const QPoint& wheelDelta) {
    if (physicalSelection.isEmpty() || wheelDelta.isNull()) {
        return {ScrollInputResult::Status::InvalidRequest, 0};
    }
    const int verticalSteps = wheelDelta.y() / kWheelDeltaPerStep;
    const int horizontalSteps = wheelDelta.x() / kWheelDeltaPerStep;
    if (verticalSteps == 0 && horizontalSteps == 0) {
        return {ScrollInputResult::Status::InvalidRequest, 0};
    }
    const QPoint center = physicalSelection.center();
    const int32_t result = snow_capture_send_wheel_scroll(center.x(), center.y(), verticalSteps,
                                                          horizontalSteps);
    if (result == 0) {
        return {ScrollInputResult::Status::Posted, 0};
    }
    return {ScrollInputResult::Status::PostFailed, static_cast<quint32>(result)};
}

} // namespace snow_shot::platform::windows
