#include "snow_shot/platform/windows/autostartregistration.h"

#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QSaveFile>
#include <QStandardPaths>

namespace snow_shot::platform::windows {
namespace {
constexpr auto kAutostartFileName = "snow-shot.desktop";

QString autostartDirectory() {
    return QDir(QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation))
        .filePath(QStringLiteral("autostart"));
}

QString desktopEntryPath() {
    return QDir(autostartDirectory()).filePath(QLatin1String(kAutostartFileName));
}

QString expectedExecLine() {
    const QString executable = QDir::toNativeSeparators(QCoreApplication::applicationFilePath());
    return QStringLiteral("Exec=\"%1\" --autostart").arg(executable);
}

QString desktopEntryContents() {
    QString entry;
    entry += QStringLiteral("[Desktop Entry]\n");
    entry += QStringLiteral("Type=Application\n");
    entry += QStringLiteral("Name=Snow Shot\n");
    entry += expectedExecLine() + QLatin1Char('\n');
    entry += QStringLiteral("Terminal=false\n");
    entry += QStringLiteral("X-GNOME-Autostart-enabled=true\n");
    return entry;
}

bool writeEntry(const QByteArray& contents, QString* error) {
    if (!QDir().mkpath(autostartDirectory())) {
        if (error)
            *error = QCoreApplication::translate("AutoStartRegistration",
                                                 "Unable to create the autostart directory");
        return false;
    }
    QSaveFile file(desktopEntryPath());
    if (!file.open(QIODevice::WriteOnly)) {
        if (error)
            *error = file.errorString();
        return false;
    }
    if (file.write(contents) != contents.size() || !file.commit()) {
        if (error)
            *error = file.errorString();
        return false;
    }
    return true;
}
} // namespace

bool AutoStartRegistration::isSupported() {
    return !QCoreApplication::applicationFilePath().isEmpty();
}

QString AutoStartRegistration::hint() {
    return {};
}

QString AutoStartRegistration::expectedCommand() {
    return QDir::toNativeSeparators(QCoreApplication::applicationFilePath());
}

AutoStartRegistrationSnapshot AutoStartRegistration::snapshot() {
    AutoStartRegistrationSnapshot result;
    if (!isSupported()) {
        result.state = AutoStartState::Unavailable;
        return result;
    }
    result.valid = true;
    QFile file(desktopEntryPath());
    result.exists = file.exists();
    if (result.exists && file.open(QIODevice::ReadOnly))
        result.nativeData = file.readAll();
    result.state = result.exists ? AutoStartState::Enabled : AutoStartState::Disabled;
    return result;
}

bool AutoStartRegistration::matchesExpectedCommand() {
    QFile file(desktopEntryPath());
    if (!file.open(QIODevice::ReadOnly))
        return false;
    const QString contents = QString::fromUtf8(file.readAll());
    return contents.contains(expectedExecLine());
}

bool AutoStartRegistration::setEnabled(bool enabled, QString* error) {
    if (enabled)
        return writeEntry(desktopEntryContents().toUtf8(), error);
    const QString path = desktopEntryPath();
    if (!QFile::exists(path))
        return true;
    if (!QFile::remove(path)) {
        if (error)
            *error = QCoreApplication::translate("AutoStartRegistration",
                                                 "Unable to remove the autostart entry");
        return false;
    }
    return true;
}

bool AutoStartRegistration::restore(const AutoStartRegistrationSnapshot& snapshot, QString* error) {
    if (!snapshot.exists)
        return setEnabled(false, error);
    if (!snapshot.valid || snapshot.nativeData.isEmpty())
        return setEnabled(true, error);
    return writeEntry(snapshot.nativeData, error);
}
} // namespace snow_shot::platform::windows
