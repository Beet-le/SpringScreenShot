// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once

#include <QAbstractNativeEventFilter>
#include <QList>
#include <QObject>
#include <functional>
#include <optional>

class QKeyEvent;

namespace snow_shot::platform::linux {
// Tracks physical key presses observed at the QWindow boundary so repeated
// presses and releases missed during modal loops match the Windows contract.
class WindowShortcutInput final : public QObject, public QAbstractNativeEventFilter {
  public:
    explicit WindowShortcutInput(std::function<void(quint32)> released);
    [[nodiscard]] std::optional<bool> pressRepeat(const QKeyEvent& event) const;

  private:
    bool nativeEventFilter(const QByteArray& type, void* message, qintptr*) override;
    bool eventFilter(QObject* watched, QEvent* event) override;

    struct Press {
        quint32 scan;
        quint32 virtualKey;
        quint32 timestamp;
        bool repeat;
        [[nodiscard]] bool matches(const QKeyEvent& event) const;
    };
    std::function<void(quint32)> m_released;
    QList<Press> m_pending;
    std::optional<Press> m_current;
};
} // namespace snow_shot::platform::linux
