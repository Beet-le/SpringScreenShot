// SPDX-License-Identifier: GPL-3.0-or-later
#include "windowshortcutinput_p.h"

#include <QCoreApplication>
#include <QEvent>
#include <QKeyEvent>
#include <QWindow>
#include <algorithm>
#include <iterator>
#include <utility>

namespace snow_shot::platform::linux {
WindowShortcutInput::WindowShortcutInput(std::function<void(quint32)> released)
    : m_released(std::move(released)) {
    if (auto* app = QCoreApplication::instance()) {
        app->installNativeEventFilter(this);
        app->installEventFilter(this);
    }
}

bool WindowShortcutInput::nativeEventFilter(const QByteArray&, void*, qintptr*) {
    // X11 key events arrive through Qt's platform plugin; no native filter is needed.
    return false;
}

bool WindowShortcutInput::Press::matches(const QKeyEvent& event) const {
    return scan == static_cast<quint32>(event.nativeScanCode()) &&
           virtualKey == static_cast<quint32>(event.nativeVirtualKey()) &&
           timestamp == static_cast<quint32>(event.timestamp());
}

bool WindowShortcutInput::eventFilter(QObject* watched, QEvent* event) {
    const auto type = event->type();
    if (type == QEvent::ApplicationDeactivate) {
        m_current.reset();
        m_pending.clear();
    }
    if ((type != QEvent::KeyPress && type != QEvent::KeyRelease) ||
        !qobject_cast<QWindow*>(watched))
        return false;

    const auto& key = *static_cast<const QKeyEvent*>(event);
    const auto scan = static_cast<quint32>(key.nativeScanCode());
    const auto vk = static_cast<quint32>(key.nativeVirtualKey());
    if (type == QEvent::KeyRelease) {
        if (!key.isAutoRepeat())
            m_released(scan);
        return false;
    }
    m_current.reset();
    const auto it = std::ranges::find_if(
        m_pending, [&](const Press& pending) { return pending.matches(key); });
    if (it != m_pending.end()) {
        m_current = *it;
        m_pending.erase(m_pending.begin(), std::next(it));
        return false;
    }
    if (scan != 0 && vk != 0) {
        if (m_pending.size() >= 256)
            m_pending.removeFirst();
        m_pending.append(
            {scan, vk, static_cast<quint32>(key.timestamp()), key.isAutoRepeat()});
        m_current = m_pending.constLast();
    }
    return false;
}

std::optional<bool> WindowShortcutInput::pressRepeat(const QKeyEvent& event) const {
    if (event.type() != QEvent::KeyRelease && m_current && m_current->matches(event))
        return m_current->repeat;
    return std::nullopt;
}

} // namespace snow_shot::platform::linux
