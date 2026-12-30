// SPDX-License-Identifier: GPL-3.0-or-later

#include "../../presentation/services/globalshortcutbackend_p.h"

#include <QCoreApplication>
#include <QHash>
#include <QKeySequence>
#include <QList>
#include <QSet>
#include <QSocketNotifier>

#include <X11/XKBlib.h>
#include <X11/XF86keysym.h>
#include <X11/Xlib.h>
#include <X11/keysym.h>

#include <array>
#include <memory>
#include <optional>
#include <utility>

// Xlib defines None as a macro, which would hide GlobalShortcutFailureReason::None.
#undef None

namespace snow_shot::presentation {
namespace {

constexpr unsigned int kIgnoredModifiers = LockMask | Mod2Mask;

struct NativeShortcut {
    KeyCode keyCode = 0;
    unsigned int modifiers = 0;
};

bool modifierOnlyKey(Qt::Key key) {
    return key == Qt::Key_Control || key == Qt::Key_Alt || key == Qt::Key_Shift ||
           key == Qt::Key_Meta || key == Qt::Key_AltGr || key == Qt::Key_Super_L ||
           key == Qt::Key_Super_R;
}

std::optional<KeySym> keysymForQtKey(Qt::Key key, bool keypad) {
    if (keypad) {
        if (key >= Qt::Key_0 && key <= Qt::Key_9) {
            return static_cast<KeySym>(XK_KP_0) + static_cast<KeySym>(key - Qt::Key_0);
        }
        switch (key) {
        case Qt::Key_Plus:
            return XK_KP_Add;
        case Qt::Key_Minus:
            return XK_KP_Subtract;
        case Qt::Key_Asterisk:
            return XK_KP_Multiply;
        case Qt::Key_Slash:
            return XK_KP_Divide;
        case Qt::Key_Period:
        case Qt::Key_Comma:
            return XK_KP_Decimal;
        case Qt::Key_Enter:
        case Qt::Key_Return:
            return XK_KP_Enter;
        case Qt::Key_Equal:
            return XK_KP_Equal;
        case Qt::Key_Space:
            return XK_KP_Space;
        case Qt::Key_Tab:
            return XK_KP_Tab;
        default:
            return std::nullopt;
        }
    }
    if (key >= Qt::Key_A && key <= Qt::Key_Z) {
        return static_cast<KeySym>(XK_a) + static_cast<KeySym>(key - Qt::Key_A);
    }
    if (key >= Qt::Key_0 && key <= Qt::Key_9) {
        return static_cast<KeySym>(XK_0) + static_cast<KeySym>(key - Qt::Key_0);
    }
    if (key >= Qt::Key_F1 && key <= Qt::Key_F24) {
        return static_cast<KeySym>(XK_F1) + static_cast<KeySym>(key - Qt::Key_F1);
    }
    switch (key) {
    case Qt::Key_Escape:
        return XK_Escape;
    case Qt::Key_Tab:
    case Qt::Key_Backtab:
        return XK_Tab;
    case Qt::Key_Backspace:
        return XK_BackSpace;
    case Qt::Key_Return:
    case Qt::Key_Enter:
        return XK_Return;
    case Qt::Key_Insert:
        return XK_Insert;
    case Qt::Key_Delete:
        return XK_Delete;
    case Qt::Key_Pause:
        return XK_Pause;
    case Qt::Key_Print:
        return XK_Print;
    case Qt::Key_SysReq:
        return XK_Sys_Req;
    case Qt::Key_Clear:
        return XK_Clear;
    case Qt::Key_Home:
        return XK_Home;
    case Qt::Key_End:
        return XK_End;
    case Qt::Key_Left:
        return XK_Left;
    case Qt::Key_Up:
        return XK_Up;
    case Qt::Key_Right:
        return XK_Right;
    case Qt::Key_Down:
        return XK_Down;
    case Qt::Key_PageUp:
        return XK_Prior;
    case Qt::Key_PageDown:
        return XK_Next;
    case Qt::Key_CapsLock:
        return XK_Caps_Lock;
    case Qt::Key_NumLock:
        return XK_Num_Lock;
    case Qt::Key_ScrollLock:
        return XK_Scroll_Lock;
    case Qt::Key_Menu:
        return XK_Menu;
    case Qt::Key_Help:
        return XK_Help;
    case Qt::Key_Cancel:
        return XK_Cancel;
    case Qt::Key_Select:
        return XK_Select;
    case Qt::Key_Execute:
        return XK_Execute;
    case Qt::Key_VolumeMute:
        return XF86XK_AudioMute;
    case Qt::Key_VolumeDown:
        return XF86XK_AudioLowerVolume;
    case Qt::Key_VolumeUp:
        return XF86XK_AudioRaiseVolume;
    case Qt::Key_MediaPlay:
    case Qt::Key_MediaTogglePlayPause:
        return XF86XK_AudioPlay;
    case Qt::Key_MediaStop:
        return XF86XK_AudioStop;
    case Qt::Key_MediaNext:
        return XF86XK_AudioNext;
    case Qt::Key_MediaPrevious:
        return XF86XK_AudioPrev;
    case Qt::Key_Back:
        return XF86XK_Back;
    case Qt::Key_Forward:
        return XF86XK_Forward;
    case Qt::Key_Refresh:
        return XF86XK_Refresh;
    case Qt::Key_Search:
        return XF86XK_Search;
    case Qt::Key_HomePage:
        return XF86XK_HomePage;
    case Qt::Key_Favorites:
        return XF86XK_Favorites;
    case Qt::Key_Stop:
        return XF86XK_Stop;
    case Qt::Key_LaunchMail:
        return XF86XK_Mail;
    case Qt::Key_LaunchMedia:
        return XF86XK_AudioMedia;
    case Qt::Key_Launch0:
        return XF86XK_Launch0;
    case Qt::Key_Launch1:
        return XF86XK_Launch1;
    default:
        break;
    }
    // Latin-1 printable keysyms share their numeric values with Qt::Key, which
    // also covers punctuation such as Qt::Key_Plus mapped onto the '=' key.
    const int value = static_cast<int>(key);
    if (value >= 0x20 && value <= 0xff) {
        return static_cast<KeySym>(value);
    }
    return std::nullopt;
}

unsigned int x11ModifiersFor(Qt::KeyboardModifiers modifiers) {
    unsigned int result = 0;
    if (modifiers.testFlag(Qt::ControlModifier)) {
        result |= static_cast<unsigned int>(ControlMask);
    }
    if (modifiers.testFlag(Qt::ShiftModifier)) {
        result |= static_cast<unsigned int>(ShiftMask);
    }
    if (modifiers.testFlag(Qt::AltModifier)) {
        result |= static_cast<unsigned int>(Mod1Mask);
    }
    if (modifiers.testFlag(Qt::MetaModifier)) {
        result |= static_cast<unsigned int>(Mod4Mask);
    }
    return result;
}

bool parseNativeShortcut(Display* display, const shortcuts::ShortcutBinding& binding,
                         bool resolveKeyCode, NativeShortcut* output) {
    if (output == nullptr) {
        return false;
    }
    const QKeySequence sequence =
        QKeySequence::fromString(binding.portableText, QKeySequence::PortableText);
    if (sequence.count() != 1) {
        return false;
    }
    const QKeyCombination combination = sequence[0];
    if (combination.key() == Qt::Key_unknown || modifierOnlyKey(combination.key())) {
        return false;
    }
    const Qt::KeyboardModifiers qtModifiers = combination.keyboardModifiers();
    if (qtModifiers.testFlag(Qt::GroupSwitchModifier)) {
        // AltGr composes text and cannot own a global hotkey.
        return false;
    }
    const bool keypad = qtModifiers.testFlag(Qt::KeypadModifier);
    const std::optional<KeySym> keysym = keysymForQtKey(combination.key(), keypad);
    if (!keysym.has_value()) {
        return false;
    }
    unsigned int modifiers = x11ModifiersFor(qtModifiers);
    if (combination.key() == Qt::Key_Backtab) {
        modifiers |= static_cast<unsigned int>(ShiftMask);
    }
    if (!resolveKeyCode || display == nullptr) {
        // Validation without an X server stays syntactic so the settings UI
        // can record chords before a display is reachable.
        *output = {0, modifiers};
        return true;
    }
    const KeyCode keyCode = XKeysymToKeycode(display, *keysym);
    if (keyCode == 0) {
        return false;
    }
    *output = {keyCode, modifiers};
    return true;
}

GlobalShortcutValidationResult validation(const shortcuts::ShortcutBinding& binding,
                                          bool supported) {
    GlobalShortcutValidationResult result;
    result.binding = binding;
    result.shortcut = binding.portableText;
    result.supported = supported;
    result.failureReason = supported ? GlobalShortcutFailureReason::None
                                     : GlobalShortcutFailureReason::InvalidShortcut;
    return result;
}

quint64 lookupKey(unsigned int keyCode, unsigned int modifiers) {
    return (static_cast<quint64>(modifiers) << 8U) | static_cast<quint64>(keyCode);
}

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

class ScopedX11ErrorTrap {
  public:
    explicit ScopedX11ErrorTrap(Display* display) : m_previous(g_activeX11ErrorTrap) {
        m_trap.display = display;
        g_activeX11ErrorTrap = &m_trap;
    }
    ~ScopedX11ErrorTrap() {
        g_activeX11ErrorTrap = m_previous;
    }
    ScopedX11ErrorTrap(const ScopedX11ErrorTrap&) = delete;
    ScopedX11ErrorTrap& operator=(const ScopedX11ErrorTrap&) = delete;

    [[nodiscard]] int errorCode() const {
        return m_trap.errorCode;
    }

  private:
    X11ErrorTrap m_trap;
    X11ErrorTrap* m_previous = nullptr;
};

class LinuxGlobalShortcutBackend final : public GlobalShortcutBackend {
  public:
    LinuxGlobalShortcutBackend() : m_display(XOpenDisplay(nullptr)) {
        if (m_display == nullptr) {
            return;
        }
        m_rootWindow = DefaultRootWindow(m_display);
        Bool supported = 0;
        XkbSetDetectableAutoRepeat(m_display, 1, &supported);
        ensureNotifier();
        XFlush(m_display);
    }

    ~LinuxGlobalShortcutBackend() override {
        if (m_display == nullptr) {
            return;
        }
        const QList<int> ids = m_registered.keys();
        for (const int id : ids) {
            unregisterShortcut(id);
        }
        XSync(m_display, 0);
        m_notifier.reset();
        XCloseDisplay(m_display);
    }

    void setActivationHandler(ActivationHandler handler) override {
        m_activationHandler = std::move(handler);
    }

    GlobalShortcutValidationResult
    validateShortcut(const shortcuts::ShortcutBinding& binding) const override {
        NativeShortcut native;
        return validation(binding, parseNativeShortcut(m_display, binding, false, &native));
    }

    GlobalShortcutBackendResult
    registerShortcut(int registrationId, const shortcuts::ShortcutBinding& binding) override {
        if (m_display == nullptr) {
            return {false, GlobalShortcutFailureReason::SystemError, 0};
        }
        NativeShortcut native;
        if (!parseNativeShortcut(m_display, binding, true, &native)) {
            return {false, GlobalShortcutFailureReason::InvalidShortcut, 0};
        }
        ensureNotifier();
        unregisterShortcut(registrationId);

        const std::array<unsigned int, 4> variants = grabModifiers(native.modifiers);
        installX11ErrorHandler();
        int errorCode = 0;
        {
            ScopedX11ErrorTrap trap(m_display);
            for (const unsigned int modifiers : variants) {
                XGrabKey(m_display, static_cast<int>(native.keyCode), modifiers, m_rootWindow, 0,
                         GrabModeAsync, GrabModeAsync);
            }
            XSync(m_display, 0);
            errorCode = trap.errorCode();
        }
        if (errorCode != 0) {
            for (const unsigned int modifiers : variants) {
                XUngrabKey(m_display, static_cast<int>(native.keyCode), modifiers, m_rootWindow);
            }
            XSync(m_display, 0);
            return {false,
                    errorCode == BadAccess ? GlobalShortcutFailureReason::AlreadyInUse
                                           : GlobalShortcutFailureReason::SystemError,
                    static_cast<qint64>(errorCode)};
        }
        m_registered.insert(registrationId, native);
        m_registrationByKey.insert(lookupKey(native.keyCode, native.modifiers), registrationId);
        return {true, GlobalShortcutFailureReason::None, 0};
    }

    void unregisterShortcut(int registrationId) override {
        const auto found = m_registered.find(registrationId);
        if (found == m_registered.end()) {
            return;
        }
        const NativeShortcut native = *found;
        m_registered.erase(found);
        m_registrationByKey.remove(lookupKey(native.keyCode, native.modifiers));
        m_pressedKeyCodes.remove(static_cast<unsigned int>(native.keyCode));
        if (m_display == nullptr) {
            return;
        }
        for (const unsigned int modifiers : grabModifiers(native.modifiers)) {
            XUngrabKey(m_display, static_cast<int>(native.keyCode), modifiers, m_rootWindow);
        }
        XFlush(m_display);
    }

    std::optional<GlobalShortcutInputState> inputState(int id) const override {
        if (m_display == nullptr || (id != 0 && !m_registered.contains(id))) {
            return std::nullopt;
        }
        char keys[32] = {};
        XQueryKeymap(m_display, keys);
        const auto down = [&keys](KeyCode keyCode) {
            const unsigned int code = static_cast<unsigned int>(keyCode);
            return code != 0 &&
                   (static_cast<unsigned char>(keys[code / 8U]) & (1U << (code % 8U))) != 0;
        };
        const auto keysymDown = [this, &down](KeySym keysym) {
            return down(XKeysymToKeycode(m_display, keysym));
        };
        const KeyCode escapeCode = XKeysymToKeycode(m_display, static_cast<KeySym>(XK_Escape));
        GlobalShortcutInputState state;
        state.escapeDown = down(escapeCode);
        if (id == 0) {
            return state;
        }
        const NativeShortcut native = m_registered.value(id);
        state.escapeIsShortcutKey = native.keyCode == escapeCode;
        state.anyShortcutKeyDown = down(native.keyCode) ||
                                   ((native.modifiers & ControlMask) != 0 &&
                                    (keysymDown(XK_Control_L) || keysymDown(XK_Control_R))) ||
                                   ((native.modifiers & ShiftMask) != 0 &&
                                    (keysymDown(XK_Shift_L) || keysymDown(XK_Shift_R))) ||
                                   ((native.modifiers & Mod1Mask) != 0 &&
                                    (keysymDown(XK_Alt_L) || keysymDown(XK_Alt_R))) ||
                                   ((native.modifiers & Mod4Mask) != 0 &&
                                    (keysymDown(XK_Super_L) || keysymDown(XK_Super_R)));
        return state;
    }

  private:
    static std::array<unsigned int, 4> grabModifiers(unsigned int modifiers) {
        const auto lock = static_cast<unsigned int>(LockMask);
        const auto numLock = static_cast<unsigned int>(Mod2Mask);
        return {modifiers, modifiers | lock, modifiers | numLock, modifiers | lock | numLock};
    }

    void ensureNotifier() {
        if (m_display == nullptr || m_notifier != nullptr ||
            QCoreApplication::instance() == nullptr) {
            return;
        }
        const int fd = ConnectionNumber(m_display);
        if (fd < 0) {
            return;
        }
        m_notifier =
            std::make_unique<QSocketNotifier>(static_cast<qintptr>(fd), QSocketNotifier::Read);
        QObject::connect(m_notifier.get(), &QSocketNotifier::activated, m_notifier.get(),
                         [this] { processEvents(); });
    }

    void processEvents() {
        if (m_display == nullptr) {
            return;
        }
        while (XPending(m_display) > 0) {
            XEvent event{};
            XNextEvent(m_display, &event);
            if (event.type == KeyPress) {
                const XKeyEvent& key = event.xkey;
                const quint64 keyId = lookupKey(key.keycode, key.state & ~kIgnoredModifiers);
                const auto found = m_registrationByKey.constFind(keyId);
                if (found == m_registrationByKey.cend()) {
                    continue;
                }
                const auto pressedKey = static_cast<unsigned int>(key.keycode);
                if (m_pressedKeyCodes.contains(pressedKey)) {
                    continue;
                }
                m_pressedKeyCodes.insert(pressedKey);
                if (m_activationHandler) {
                    m_activationHandler(*found);
                }
            } else if (event.type == KeyRelease) {
                m_pressedKeyCodes.remove(static_cast<unsigned int>(event.xkey.keycode));
            }
        }
    }

    Display* m_display = nullptr;
    Window m_rootWindow = 0;
    std::unique_ptr<QSocketNotifier> m_notifier;
    ActivationHandler m_activationHandler;
    QHash<int, NativeShortcut> m_registered;
    QHash<quint64, int> m_registrationByKey;
    QSet<unsigned int> m_pressedKeyCodes;
};

} // namespace

std::unique_ptr<GlobalShortcutBackend> createLinuxGlobalShortcutBackend() {
    return std::make_unique<LinuxGlobalShortcutBackend>();
}

} // namespace snow_shot::presentation
