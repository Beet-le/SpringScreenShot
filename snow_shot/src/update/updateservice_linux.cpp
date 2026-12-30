#include "snow_shot/update/updateservice.h"

#include <QEvent>
#include <QJsonObject>

namespace snow_shot::update {
// Linux builds ship without the in-app updater. Keep the published contract
// linkable and report every operation as unsupported.
struct UpdateService::Impl {
    UpdateStatus status;
};

UpdateService::UpdateService(Options options, QObject* parent)
    : QObject(parent), m_impl(std::make_unique<Impl>()) {
    Q_UNUSED(options);
    setObjectName(QStringLiteral("snowShotUpdateService"));
}
UpdateService::~UpdateService() = default;
const UpdateStatus& UpdateService::status() const {
    return m_impl->status;
}
UpdateCapabilities UpdateService::capabilities() const {
    return {};
}
bool UpdateService::managedByStore() const {
    return false;
}
bool UpdateService::busy() const {
    return false;
}
bool UpdateService::canCheck() const {
    return false;
}
bool UpdateService::canCancel() const {
    return false;
}
bool UpdateService::installsOnQuit() const {
    return false;
}
bool UpdateService::handoffPending() const {
    return false;
}
void UpdateService::start() {}
void UpdateService::setMode(const QString&) {}
void UpdateService::setSystemProxy(bool) {}
void UpdateService::setProxyConfiguration(const QString&, const QString&) {}
void UpdateService::setProgressAppearance(const QJsonObject&) {}
void UpdateService::check(bool) {}
void UpdateService::download() {}
void UpdateService::cancel() {}
void UpdateService::requestRestart() {}
void UpdateService::beginApply() {}
void UpdateService::applyAtStartup() {
    emit operationFinished(QStringLiteral("apply"), QStringLiteral("unsupported"));
}
void UpdateService::setHandoffApproval(QObject* context, std::function<bool()> callback) {
    Q_UNUSED(context);
    Q_UNUSED(callback);
}
void UpdateService::setHandoffValidation(QObject* context, std::function<bool()> callback) {
    Q_UNUSED(context);
    Q_UNUSED(callback);
}
bool UpdateService::setRelaunchArguments(const QStringList& arguments) {
    Q_UNUSED(arguments);
    return false;
}
bool UpdateService::acceptsRelaunchArguments(const QStringList& arguments) const {
    return arguments.isEmpty();
}
void UpdateService::clearRelaunchArguments() {}
void UpdateService::reportBlocked(const QString&) {}
bool UpdateService::event(QEvent* event) {
    return QObject::event(event);
}
} // namespace snow_shot::update
