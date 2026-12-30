#ifndef SNOW_SHOT_PLATFORM_LINUX_WINDOWINPUTTRANSPARENT_H
#define SNOW_SHOT_PLATFORM_LINUX_WINDOWINPUTTRANSPARENT_H

#include <QtGlobal>

#if defined(Q_OS_LINUX)
#include <optional>

class QWidget;

namespace snow_shot::platform::linux {

// Clears or restores the X11 input shape so the whole window lets pointer input
// through to whatever is beneath it. Returns the previous transparency state, or
// nullopt when the window cannot be updated.
[[nodiscard]] std::optional<bool> setWindowInputTransparent(QWidget* window, bool transparent);

} // namespace snow_shot::platform::linux
#endif

#endif // SNOW_SHOT_PLATFORM_LINUX_WINDOWINPUTTRANSPARENT_H
