#include "snow_shot/presentation/languagemanager.h"
#include "snow_shot/presentation/screenshotshortcuthints.h"
#include "snow_shot/storage/applicationstorage.h"
#include "snow_shot/storage/settingsadapters.h"
#include "snow_draw_qt/snow_canvas_runtime.h"
#include "snow_draw_qt/snow_canvas_widget.h"

#include "locale/locale.h"

#include <QApplication>
#include <QCoreApplication>
#include <QMouseEvent>
#include <QTemporaryDir>
#include <QToolButton>

#include <array>
#include <cstdlib>
#include <iostream>

namespace {
void require(bool condition, const char* message) {
    if (!condition) {
        std::cerr << message << '\n';
        std::exit(1);
    }
}

void requireShortcutHintLabels(const QString& drawFromCenter, const QString& duplicateRegion) {
    ScreenshotShortcutHintContext context;
    context.captureMode = ScreenshotCaptureMode::Editing;
    context.activeTool = ScreenshotActiveTool::RectangleEraser;
    const auto eraser = screenshotShortcutHintRows(context);
    require(eraser.size() == 2 && eraser.last().label == drawFromCenter,
            "the rectangle eraser hint follows the current language");

    context.captureMode = ScreenshotCaptureMode::MovingSelection;
    context.activeTool = ScreenshotActiveTool::Move;
    context.multiRegionEditing = true;
    const auto regions = screenshotShortcutHintRows(context);
    require(!regions.isEmpty() && regions.last().label == duplicateRegion,
            "the multi-region duplicate hint follows the current language");
}

void selectSequenceNumber(SnowCanvasWidget& canvas) {
    canvas.resize(240, 180);
    canvas.show();
    QApplication::processEvents();
    const QPointF badge(120, 70);
    for (const auto tool : {SnowCanvasTool::SerialNumber, SnowCanvasTool::Select}) {
        require(canvas.setCanvasTool(tool), "activate sequence number creation or selection");
        QMouseEvent press(QEvent::MouseButtonPress, badge, canvas.mapToGlobal(badge),
                          Qt::LeftButton, Qt::LeftButton, Qt::NoModifier);
        QMouseEvent release(QEvent::MouseButtonRelease, badge, canvas.mapToGlobal(badge),
                            Qt::LeftButton, Qt::NoButton, Qt::NoModifier);
        QApplication::sendEvent(&canvas, &press);
        QApplication::sendEvent(&canvas, &release);
    }
}

void requireSequenceNumberToolTips(const SnowCanvasWidget& canvas,
                                   const std::array<QString, 3>& expected) {
    QApplication::processEvents();
    const std::array names{QStringLiteral("snowSerialNumberToolbarDecreaseButton"),
                           QStringLiteral("snowSerialNumberToolbarIncreaseButton"),
                           QStringLiteral("snowSerialNumberToolbarCreateTextButton")};
    for (std::size_t i = 0; i < names.size(); ++i) {
        const auto* button = canvas.findChild<QToolButton*>(names[i]);
        require(button && button->isVisible(), "the selected sequence number shows all actions");
        require(button->toolTip() == expected[i], "sequence number tooltip follows the language");
        require(button->accessibleName() == expected[i],
                "sequence number accessible name matches its translated tooltip");
    }
}
} // namespace

int main(int argc, char** argv) {
    QApplication application(argc, argv);
    QCoreApplication::setOrganizationName(QStringLiteral("SnowShotTests"));
    QCoreApplication::setApplicationName(QStringLiteral("language_manager_tests"));

    QTemporaryDir storageDirectory;
    require(storageDirectory.isValid(), "temporary storage directory should be available");
    static_cast<void>(snow_shot::storage::ApplicationStorage::instance().initialize(
        {storageDirectory.path(), storageDirectory.path(), 8000}));
    snow_shot::storage::InterfaceSettings settings;
    settings.setLanguage(QStringLiteral("zh_CN"));

    auto& manager = snow_shot::presentation::LanguageManager::instance();
    manager.initialize();

    const auto catalogs = manager.availableLanguages();
    require(catalogs.size() == 1, "the single embedded catalog should be discovered");
    require(catalogs.at(0).localeName == QStringLiteral("zh_CN"),
            "Simplified Chinese should be the only bundled application catalog");
    require(catalogs.at(0).nativeName == QString::fromUtf8("简体中文"),
            "Simplified Chinese should expose its catalog native name");
    require(manager.languagePreference() == QStringLiteral("zh_CN"),
            "the saved preference should remain active after initialization");
    require(settings.language() == QStringLiteral("zh_CN"),
            "the canonical language preference should persist");
    require(manager.currentLocale().name() == QStringLiteral("zh_CN"),
            "the Simplified Chinese catalog should be active after initialization");
    require(adqt::locale::LocaleManager::instance().locale().name() == QStringLiteral("zh_CN"),
            "Ant Design Qt should follow Simplified Chinese");
    require(manager.isLanguageAvailable(QStringLiteral("system")),
            "Follow system should always be an available preference");

    SnowCanvasRuntime canvasRuntime;
    SnowCanvasWidget canvas{canvasRuntime};
    selectSequenceNumber(canvas);
    requireSequenceNumberToolTips(canvas, {QStringLiteral("减小序号"), QStringLiteral("增大序号"),
                                           QStringLiteral("创建文本")});
    requireShortcutHintLabels(QStringLiteral("从中心绘制"), QStringLiteral("复制最近添加的区域"));
    require(QCoreApplication::translate("MouseOperations", "Close window") ==
                    QStringLiteral("关闭窗口") &&
                QCoreApplication::translate("SettingsCatalog", "Close window") ==
                    QStringLiteral("关闭窗口") &&
                QCoreApplication::translate("MouseOperations", "Open window menu") ==
                    QStringLiteral("打开窗口菜单"),
            "pinned mouse and keyboard actions should use consistent window terminology");
    require(QCoreApplication::translate("SettingsCatalog", "Disable/enable global mouse") ==
                    QStringLiteral("禁用/启用全局鼠标") &&
                QCoreApplication::translate("SettingsCatalog", "Toggle cursor visibility") ==
                    QStringLiteral("切换鼠标指针显示") &&
                QCoreApplication::translate("SettingsCatalog", "Move cursor up") ==
                    QStringLiteral("向上移动光标"),
            "global mouse and pointer labels must preserve the directional action titles");
    require(QCoreApplication::translate("SettingsCatalog", "Image stitching") ==
                    QStringLiteral("图像拼接") &&
                QCoreApplication::translate("SettingsCatalog", "Stitch selected images") ==
                    QStringLiteral("拼接选中的图像") &&
                QCoreApplication::translate("SettingsCatalog", "Stitch images") ==
                    QStringLiteral("进行图像拼接"),
            "tray, global shortcut and context menu labels should retain their own scope");
    require(QCoreApplication::translate("SettingsCatalog",
                                        "Keep selection width and height consistent") ==
                QString::fromUtf8("保持选区宽高一致"),
            "Simplified Chinese should describe the square selection shortcut");
    require(QCoreApplication::translate("SettingsCatalog", "Mouse wheel opacity step") ==
                    QString::fromUtf8("鼠标滚轮不透明度步长") &&
                QCoreApplication::translate("SettingsCatalog", "Mouse wheel zoom step") ==
                    QString::fromUtf8("鼠标滚轮缩放步长"),
            "Simplified Chinese translates pinned wheel step labels");
    require(QCoreApplication::translate("CanvasStatusReadout", "Scale: %1%") ==
                    QString::fromUtf8("缩放：%1%") &&
                QCoreApplication::translate("CanvasStatusReadout", "Locked") ==
                    QString::fromUtf8("已锁定") &&
                QCoreApplication::translate("CanvasStatusReadout", "Rendering preview") ==
                    QString::fromUtf8("正在渲染预览"),
            "Simplified Chinese must load the shared canvas hint context");
    require(QCoreApplication::translate("SettingsCatalog", "Pin clipboard content to screen") ==
                    QStringLiteral("固定剪贴板内容到屏幕") &&
                QCoreApplication::translate("SettingsCatalog", "Pin selected files to screen") ==
                    QStringLiteral("固定所选文件到屏幕") &&
                QCoreApplication::translate("SettingsCatalog", "Pin selection to screen") ==
                    QStringLiteral("固定选区到屏幕"),
            "Simplified Chinese pin actions should start with the verb");
    require(QCoreApplication::translate("SettingsCatalog", "When pinning duplicate content") ==
                    QString::fromUtf8("将重复内容固定到屏幕时") &&
                QCoreApplication::translate("SettingsCatalog", "Shake window") ==
                    QString::fromUtf8("摇动窗口") &&
                QCoreApplication::translate("SettingsCatalog", "Repeat action") ==
                    QString::fromUtf8("重复执行"),
            "Simplified Chinese translates duplicate pin settings and option labels");
    require(QCoreApplication::translate("ScreenshotPinnedWindow", "Decrease 10%") ==
                    QString::fromUtf8("减少 10%") &&
                QCoreApplication::translate("SettingsCatalog", "Increase scale by 10%") ==
                    QString::fromUtf8("缩放比例增加 10%"),
            "Simplified Chinese must translate pinned image adjustment commands");
    require(manager.languagePreference() == QStringLiteral("zh_CN") &&
                manager.currentLocale().name() == QStringLiteral("zh_CN"),
            "the loaded locale should remain active");
    require(QCoreApplication::translate("ScreenshotPinnedWindow", "Window management") ==
                QString::fromUtf8("窗口管理"),
            "Simplified Chinese should translate the pinned window management menu");
    require(QCoreApplication::translate("PinnedWindowManagementPageWidget",
                                        "Pin to screen management") ==
                QString::fromUtf8("固定到屏幕管理"),
            "Simplified Chinese should use Pin to Screen terminology in management");
    require(QCoreApplication::translate("SettingsCatalog", "Pin to screen management") ==
                QString::fromUtf8("固定到屏幕管理"),
            "Simplified Chinese settings should use the same management title");
    require(QCoreApplication::translate("PinnedWindowManagementPageWidget", "No pinned windows") ==
                QString::fromUtf8("暂无固定到屏幕窗口"),
            "Simplified Chinese management should use the same window terminology");

    const QString preferenceBeforeFailure = manager.languagePreference();
    const QString settingBeforeFailure = settings.language();
    for (const auto* removed : {"zh_TW", "ru", "fr_FR"}) {
        require(!manager.setLanguage(QString::fromLatin1(removed)),
                "a locale without an embedded catalog should fail transactionally");
        require(manager.languagePreference() == preferenceBeforeFailure,
                "a failed language change should preserve the active preference");
        require(settings.language() == settingBeforeFailure,
                "a failed language change should preserve persisted settings");
    }
    require(manager.currentLocale().name() == QStringLiteral("zh_CN") &&
                adqt::locale::LocaleManager::instance().locale().name() ==
                    QStringLiteral("zh_CN"),
            "a failed language change should preserve the active locale");
    requireSequenceNumberToolTips(canvas, {QStringLiteral("减小序号"), QStringLiteral("增大序号"),
                                           QStringLiteral("创建文本")});
    require(QCoreApplication::translate("CanvasStatusReadout", "Locked") ==
                QString::fromUtf8("已锁定"),
            "failed language changes must keep the Simplified Chinese translator installed");

    require(manager.setLanguage(QStringLiteral("en_US")),
            "the source language should be selectable without a catalog");
    require(manager.languagePreference() == QStringLiteral("en_US") &&
                manager.currentLocale().name() == QStringLiteral("en_US") &&
                settings.language() == QStringLiteral("en_US"),
            "the source language preference should become active and persist");
    requireSequenceNumberToolTips(canvas, {QStringLiteral("Decrease sequence number"),
                                           QStringLiteral("Increase sequence number"),
                                           QStringLiteral("Create text")});
    requireShortcutHintLabels(QStringLiteral("Draw from center"),
                              QStringLiteral("Duplicate latest region"));
    require(QCoreApplication::translate("CanvasStatusReadout", "Locked") ==
                QStringLiteral("Locked"),
            "switching to the source language must remove previous translations");
    require(adqt::locale::LocaleManager::instance().locale().name() == QStringLiteral("en_US"),
            "Ant Design Qt should follow the source language");

    require(manager.setLanguage(QStringLiteral("zh_CN")),
            "Simplified Chinese should load again after the source language");
    require(QCoreApplication::translate("CanvasStatusReadout", "Locked") ==
                QString::fromUtf8("已锁定"),
            "switching back must restore the Simplified Chinese translator");

    require(manager.setLanguage(QStringLiteral("system")),
            "Follow system should resolve to a supported preference");
    require(manager.languagePreference() == QStringLiteral("system"),
            "Follow system should remain the stored preference");
    require(settings.language() == QStringLiteral("system"),
            "Follow system should persist as system");
    require(manager.currentLocale().name() == QStringLiteral("zh_CN") ||
                manager.currentLocale().name() == QStringLiteral("en_US"),
            "Follow system should resolve to the bundled catalog or the source language");

    snow_shot::storage::ApplicationStorage::instance().shutdown();
    return 0;
}