#pragma once

#include "snow_shot/shortcuts/shortcutresolver.h"
#include <QKeyEvent>

// The shared position table stores Windows set-1 scan codes. Qt's xcb platform
// reports X11 keycodes (evdev keycode + 8) as nativeScanCode, so synthetic
// events translate canonical positions into the scan code the host reports.
inline quint32 eventScanCode(quint32 code) {
#ifdef Q_OS_LINUX
    switch (code) {
    case 0xe045:
        return 77; // Num Lock
    case 0xe01c:
        return 104; // Keypad Enter
    case 0xe01d:
        return 105; // Right Ctrl
    case 0xe035:
        return 106; // Keypad /
    case 0xe037:
        return 107; // Print Screen
    case 0xe038:
        return 108; // Right Alt
    case 0xe047:
        return 110; // Home
    case 0xe048:
        return 111; // Up
    case 0xe049:
        return 112; // Page Up
    case 0xe04b:
        return 113; // Left
    case 0xe04d:
        return 114; // Right
    case 0xe04f:
        return 115; // End
    case 0xe050:
        return 116; // Down
    case 0xe051:
        return 117; // Page Down
    case 0xe052:
        return 118; // Insert
    case 0xe053:
        return 119; // Delete
    case 0x59:
        return 125; // Keypad =
    case 0x45:
        return 127; // Pause
    case 0xe05b:
        return 133; // Left Meta
    case 0xe05c:
        return 134; // Right Meta
    case 0xe05d:
        return 135; // Menu
    default:
        break;
    }
    if (code >= 0x64 && code <= 0x6e) {
        return 183 + (code - 0x64) + 8; // F13-F23
    }
    if (code == 0x76) {
        return 194 + 8; // F24
    }
    if (code > 0 && code <= 0x7f) {
        return code + 8;
    }
    return 0;
#else
    return code;
#endif
}

// Simulate hardware input explicitly. Production dispatch does not infer a
// physical position from a synthetic event's logical character.
class PhysicalKeyEvent : public QKeyEvent {
  public:
    using QKeyEvent::QKeyEvent;
    PhysicalKeyEvent(QEvent::Type type, int key, Qt::KeyboardModifiers modifiers,
                     const QString& text = {}, bool repeat = false, ushort count = 1)
        : QKeyEvent(type, key, modifiers, scanCode(key, modifiers), virtualKey(key, modifiers), 0,
                    text, repeat, count) {}

  private:
    static quint32 scanCode(int key, Qt::KeyboardModifiers modifiers) {
#if defined(Q_OS_WIN) || defined(Q_OS_LINUX)
        quint32 canonical = 0;
        switch (key) {
        case Qt::Key_Shift:
            canonical = 0x2a;
            break;
        case Qt::Key_Control:
            canonical = 0x1d;
            break;
        case Qt::Key_Meta:
            canonical = 0xe05b;
            break;
        case Qt::Key_Alt:
            canonical = 0x38;
            break;
        case Qt::Key_AltGr:
            canonical = 0xe038;
            break;
        case Qt::Key_Enter:
            canonical = 0xe01c;
            break;
        case Qt::Key_Backtab:
            canonical = 0x0f;
            break;
        default:
            break;
        }
        if (canonical == 0) {
            const auto text = QKeySequence(QKeyCombination(modifiers, static_cast<Qt::Key>(key)))
                                  .toString(QKeySequence::PortableText);
            canonical = snow_shot::shortcuts::effectiveIdentity(
                            {text}, snow_shot::shortcuts::ShortcutPolicy::Application)
                            .physicalKey.value_or(0);
        }
#ifdef Q_OS_LINUX
        return eventScanCode(canonical);
#else
        return canonical;
#endif
#else
        Q_UNUSED(key);
        Q_UNUSED(modifiers);
        return 1; // Distinguish macOS A (virtual key zero) from a character-only event.
#endif
    }

    static quint32 virtualKey(int key, Qt::KeyboardModifiers modifiers) {
#ifdef Q_OS_MACOS
        switch (key) {
        case Qt::Key_Shift:
            return 56;
        case Qt::Key_Control:
            return 55;
        case Qt::Key_Meta:
            return 59;
        case Qt::Key_Alt:
            return 58;
        default:
            break;
        }
        const auto binding = snow_shot::shortcuts::bindingFromPortableText(
            QKeySequence(QKeyCombination(modifiers, static_cast<Qt::Key>(key)))
                .toString(QKeySequence::PortableText));
        return snow_shot::shortcuts::macVirtualKeyForBinding(binding).value_or(128);
#else
        Q_UNUSED(key);
        Q_UNUSED(modifiers);
        return 0;
#endif
    }
};
