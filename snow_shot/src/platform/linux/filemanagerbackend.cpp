#include "../filemanagerbackend_p.h"

#include <QDesktopServices>
#include <QFileInfo>
#include <QUrl>

namespace snow_shot::platform::detail {

bool isSystemFileManager(const QString& directory) {
    const QFileInfo info(directory);
    return info.exists() && info.isDir();
}

bool selectInSystemFileManager(const QString& path) {
    const QFileInfo info(path);
    const QString directory = info.isDir() ? info.absoluteFilePath() : info.absolutePath();
    if (directory.isEmpty())
        return false;
    // XDG file managers cannot be asked to select a file reliably; open the
    // containing directory through the desktop portal/xdg-open instead.
    return QDesktopServices::openUrl(QUrl::fromLocalFile(directory));
}

} // namespace snow_shot::platform::detail
