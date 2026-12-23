// SPDX-License-Identifier: GPL-3.0-or-later
// Test entry point, compiled in place of main.cpp only for the isolated fixture.
#include "screenshot_controller_test_access.h"
#include "../src/codex/codexcomposer.h"
#include "../src/codex/shotsettings.h"
#include "snow_shot/presentation/components/contentcardwidget.h"
#include "snow_shot/presentation/globalshortcutmanager.h"
#include "snow_shot/presentation/mainwindow.h"
#include "snow_shot/presentation/settings/settingsbackend.h"
#include "snow_shot/presentation/settings/settingsregistry.h"
#include "snow_shot/presentation/settings/settingsruntimesession.h"
#include <QCheckBox>
#include <QPushButton>
#include "snow_shot/presentation/languagemanager.h"
#include "snow_shot/presentation/screenshotoverlayinputhandler.h"
#include "snow_shot/presentation/screenshotoverlaywindow.h"
#include "snow_shot/presentation/screenshotselectionparams.h"
#include "snow_shot/presentation/screenshottoolbarwindow.h"
#include "snow_shot/presentation/styles/thememanager.h"
#include "snow_shot/storage/applicationstorage.h"
#include "snow_shot/storage/configurationstore.h"
#include "widgets/platform_compatibility.h"
#include <QAbstractButton>
#include <QApplication>
#include <QBuffer>
#include <QClipboard>
#include <QDir>
#include <QElapsedTimer>
#include <QFile>
#include <QJsonDocument>
#include <QJsonObject>
#include <QKeyEvent>
#include <QLineEdit>
#include <QListWidget>
#include <QPainter>
#include <QPlainTextEdit>
#include <QPointer>
#include <QSettings>
#include <QStandardPaths>
#include <QTemporaryDir>
#include <QThread>
#include <QThreadPool>
#include <QTranslator>
#include <cstdio>
#include <cstdlib>

namespace {
using namespace Qt::StringLiterals;
void require(bool condition, const char* what) {
    if (!condition) {
        std::fprintf(stderr, "FAIL %s\n", what);
        std::exit(1);
    }
}
void waitFor(const std::function<bool()>& condition, const char* what) {
    QElapsedTimer time;
    time.start();
    while (!condition() && time.elapsed() < 10000) {
        QApplication::processEvents(QEventLoop::AllEvents, 25);
        QThread::msleep(4);
    }
    QApplication::processEvents();
    require(condition(), what);
}
void write(const QString& fileName, const QByteArray& content) {
    QFile f(fileName);
    require(f.open(QIODevice::WriteOnly) && f.write(content) == content.size(),
            "write test fixture");
}

CodexShotComposer* visibleComposer() {
    for (QWidget* window : QApplication::topLevelWidgets())
        if (auto* c = qobject_cast<CodexShotComposer*>(window); c && c->isVisible())
            return c;
    return nullptr;
}

void checkEditor(const QString& home) {
    ScreenshotController controller;
    QImage source(1440, 900, QImage::Format_RGBA8888);
    source.fill(QColor(225, 232, 243));
    QPainter painter(&source);
    painter.setRenderHint(QPainter::Antialiasing);
    painter.setBrush(Qt::white);
    painter.setPen(Qt::NoPen);
    painter.drawRoundedRect(QRectF(284, 100, 872, 290), 18, 18);
    painter.setBrush(QColor(51, 124, 232));
    painter.drawEllipse(QPoint(720, 245), 72, 72);
    painter.end();
    ScreenshotSelectionParams selection;
    selection.selection = QRect(284, 100, 872, 290);
    ScreenshotControllerTestAccess::prepareSelection(controller, source, selection, true);
    auto* overlay = ScreenshotControllerTestAccess::presentSelection(controller);
    require(overlay != nullptr, "original overlay");
    QString error;
    ScreenshotControllerTestAccess::overlayInput(controller).confirmSelection();
    waitFor([] { return visibleComposer() != nullptr; }, "composer follows a real selection");
    auto* editor = visibleComposer();
    const QPointer<ScreenshotToolbarWindow> toolbar =
        ScreenshotControllerTestAccess::toolbar(controller);
    require(toolbar && toolbar->isVisible(), "original toolbar is visible");
    auto* prompt = editor->findChild<QPlainTextEdit*>(u"codexPrompt"_s);
    auto* send = editor->findChild<QAbstractButton*>(u"codexSend"_s);
    auto* project = editor->findChild<QAbstractButton*>(u"codexProject"_s);
    auto* history = editor->findChild<QAbstractButton*>(u"codexThread"_s);
    auto* list = editor->findChild<QListWidget*>(u"codexOptions"_s);
    require(prompt && send && project && history && list, "editor controls");
    waitFor([project] { return project->isEnabled(); }, "projects ready");
    require(editor->editing(), "text input receives focus on first selection");
    controller.releaseIdleResources();
    require(visibleComposer() == editor && toolbar && toolbar->isVisible(),
            "an active selection cannot be trimmed");
    QJsonObject changed;
    const QByteArray payload =
        R"({"version":1,"operations":[{"type":"rectangle","bounds":[508,157,112,126],"style":{"stroke":[255,0,0,255],"stroke_width":8}}]})";
    require(controller.mcpApplyAnnotations(payload, &changed, &error), "add red rectangle");
    controller.mcpUndoCanvasEdit();
    controller.mcpRedoCanvasEdit();
    auto* search = editor->findChild<QLineEdit*>(u"codexSearch"_s);
    QKeyEvent choose(QEvent::KeyPress, Qt::Key_Return, Qt::NoModifier);
    prompt->setPlainText(qEnvironmentVariable("SHOT_SAMPLE_PROMPT", u"Check the marked area"_s));
    const auto none = CodexShotComposer::tr("No project");
    require(project->text() == none && send->isEnabled() && history->isEnabled(),
            "a new user can send or resume without choosing a project");
    QApplication::processEvents();
    const auto dir = qEnvironmentVariable("SHOT_RENDER_DIR");
    const auto render = [&](const QString& file) {
        if (dir.isEmpty())
            return;
        QApplication::processEvents();
        QDir().mkpath(dir);
        QImage output(1440, 900, QImage::Format_ARGB32_Premultiplied);
        output.fill(Qt::white);
        QPainter pp(&output);
        for (auto* w : QList<QWidget*>{overlay, toolbar, editor})
            pp.drawPixmap(w->mapToGlobal(QPoint()), w->grab());
        pp.end();
        require(output.save(dir + u'/' + file), "render native capture");
    };
    render(u"capture-general.png"_s);
    project->click();
    require(list->count() == 3 && list->item(0)->text() == none, "first option is no project");
    render(u"capture-projects.png"_s);
    search->setText(u"test-workspace"_s);
    QApplication::sendEvent(search, &choose);
    require(project->text() != none && send->isEnabled(), "project chat is still available");
    render(u"capture.png"_s);
    auto* target = editor->findChild<QAbstractButton*>(u"shotTool"_s);
    auto* sourceButton = editor->findChild<QAbstractButton*>(u"shotSource"_s);
    require(target && target->isVisible() && target->text() == u"Codex" && sourceButton &&
                sourceButton->text().contains(u"Messages"),
            "tool selector and source are shown");
    target->click();
    waitFor([&] { return list->hasFocus(); }, "keyboard focus on the tool choices");
    require(list->count() == 2 && search->isHidden(), "two installed tools without a search field");
    render(u"capture-tools.png"_s);
    QKeyEvent escape(QEvent::KeyPress, Qt::Key_Escape, Qt::NoModifier);
    QApplication::sendEvent(list, &escape);
    sourceButton->click();
    require(list->count() == 3, "auto, hidden and explicit source");
    render(u"capture-sources.png"_s);
    QApplication::sendEvent(search, &escape);
    const auto newLabel = history->text();
    history->click();
    waitFor([&] { return list->count() == 3 && search->hasFocus(); }, "old chats in editor");
    render(u"capture-chats.png"_s);
    list->setCurrentRow(1);
    QApplication::sendEvent(search, &choose);
    require(history->text() != newLabel && send->isEnabled(), "choose existing in editor");
    render(u"capture-existing.png"_s);
    history->click();
    waitFor([&] { return list->count() == 3 && search->hasFocus(); }, "refresh choices");
    list->setCurrentRow(0);
    QApplication::sendEvent(search, &choose);
    require(history->text() == newLabel && send->isEnabled(), "return to new conversation");
    QApplication::clipboard()->setText(u"fixture clipboard"_s);
    QKeyEvent enter(QEvent::KeyPress, Qt::Key_Return, Qt::NoModifier);
    QApplication::sendEvent(prompt, &enter);
    waitFor([&] { return !visibleComposer() && (!toolbar || !toolbar->isVisible()); },
            "close on receipt");
    require(QApplication::clipboard()->text() == u"fixture clipboard", "clipboard untouched");
    QFile actualText(home + u"/actual.txt"_s);
    require(actualText.open(QIODevice::ReadOnly) &&
                actualText.readAll().contains("Messages (com.apple.MobileSMS)"),
            "selection and source reach the local receiver");
    QImage sent(home + u"/actual.png"_s);
    require(!sent.isNull(), "local sink received PNG");
    const auto bounds = sent.rect();
    require(bounds.size() == selection.selection.size(), "exact selection geometry");
    require(sent.pixelColor(bounds.center()).blue() > 190 &&
                sent.pixelColor(bounds.center()).red() < 80,
            "selected image present");
    int red = 0;
    for (int y = 0; y < sent.height(); ++y)
        for (int x = 0; x < sent.width(); ++x) {
            const auto c = sent.pixelColor(x, y);
            if (c.red() > 225 && c.green() < 70 && c.blue() < 70)
                ++red;
        }
    require(red > 600, "annotation pixels present after undo and redo");
    if (!dir.isEmpty())
        require(sent.save(dir + u"/selection.png"_s), "save fixture export");
    ScreenshotControllerTestAccess::prepareSelection(controller, source, selection, true);
    ScreenshotControllerTestAccess::presentSelection(controller);
    ScreenshotControllerTestAccess::overlayInput(controller).confirmSelection();
    waitFor([&] { return visibleComposer() && editor->editing() && history->isEnabled(); },
            "fresh capture with the remembered project");
    require(project->text() != none && prompt->toPlainText().isEmpty() &&
                history->text() == newLabel,
            "fresh capture clears content and conversation");
    require(sourceButton->text().contains(u"Messages"),
            "reusing the editor must reload the current screenshot's source");
    prompt->setPlainText(u"Check outside the project"_s);
    history->click();
    waitFor([&] { return list->count() == 3 && search->hasFocus(); }, "old project chat");
    list->setCurrentRow(1);
    QApplication::sendEvent(search, &choose);
    project->click();
    list->setCurrentRow(0);
    QApplication::sendEvent(search, &choose);
    require(project->text() == none && history->text() == newLabel && send->isEnabled(),
            "leaving a project resets the selected chat and keeps the prompt");
    QApplication::sendEvent(prompt, &enter);
    waitFor([] { return !visibleComposer(); }, "Enter sends a new unassigned chat");
    QFile created(home + u"/created.json"_s);
    require(created.open(QIODevice::ReadOnly) &&
                QJsonDocument::fromJson(created.readAll()).object().value(u"projectId").isNull(),
            "projectless selection reaches the server as null");
    const auto anotherCapture = [&] {
        ScreenshotControllerTestAccess::prepareSelection(controller, source, selection, true);
        ScreenshotControllerTestAccess::presentSelection(controller);
        ScreenshotControllerTestAccess::overlayInput(controller).confirmSelection();
        waitFor([&] { return visibleComposer() && editor->editing() && history->isEnabled(); },
                "another capture");
        require(project->text() == none && history->text() == newLabel &&
                    prompt->toPlainText().isEmpty(),
                "remember only the unassigned destination");
    };
    anotherCapture();
    prompt->setPlainText(u"Continue the general chat"_s);
    history->click();
    waitFor([&] { return list->count() == 2 && search->hasFocus(); }, "only general history");
    list->setCurrentRow(1);
    QApplication::sendEvent(search, &choose);
    require(history->text() == u"General chat", "choose an unassigned chat");
    send->click();
    waitFor([] { return !visibleComposer(); }, "arrow resumes a general chat");
    QFile delivered(home + u"/deliveries"_s);
    require(delivered.open(QIODevice::ReadOnly), "read delivery log");
    const auto lines = delivered.readAll().trimmed().split('\n');
    require(lines.size() == 3 && lines.last() == "22345678-1111-4222-8222-000000000000",
            "resume exactly once in the selected unassigned chat");
    anotherCapture();
    QKeyEvent cancel(QEvent::KeyPress, Qt::Key_Escape, Qt::NoModifier);
    QApplication::sendEvent(prompt, &cancel);
    waitFor([] { return !visibleComposer(); }, "Escape closes capture");
    require(QApplication::clipboard()->text() == u"fixture clipboard", "cancel leaves clipboard");
    const QPointer<CodexShotComposer> previousEditor(editor);
    const QPointer<ScreenshotToolbarWindow> previousToolbar =
        ScreenshotControllerTestAccess::toolbar(controller);
    QThreadPool::globalInstance()->waitForDone();
    QApplication::processEvents();
    controller.releaseIdleResources();
    controller.releaseIdleResources();
    QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
    require(!previousEditor && !previousToolbar, "retire hidden editor and toolbar when idle");
    ScreenshotControllerTestAccess::prepareSelection(controller, source, selection, true);
    require(ScreenshotControllerTestAccess::presentSelection(controller),
            "an overlay can be created again after idle release");
    ScreenshotControllerTestAccess::overlayInput(controller).confirmSelection();
    waitFor([] { return visibleComposer() && visibleComposer()->editing(); },
            "fresh editor accepts input after idle release");
    auto* renewed = visibleComposer()->findChild<QPlainTextEdit*>(u"codexPrompt"_s);
    require(renewed && renewed->toPlainText().isEmpty(), "new editor does not retain a draft");
    auto* renewedSource = visibleComposer()->findChild<QAbstractButton*>(u"shotSource"_s);
    require(renewedSource && renewedSource->text().contains(u"Messages"),
            "recreated editor receives a fresh source");
    QApplication::sendEvent(renewed, &cancel);
    waitFor([] { return !visibleComposer(); }, "cancel after idle release");
    std::printf(
        "PASS native selection, toolbar, focus, export %d x %d, %d red pixels, send and close\n",
        sent.width(), sent.height(), red);
}
void checkHome() {
    using namespace snow_shot::codex;
    namespace settings = snow_shot::presentation::settings;
    const auto& registry = settings::builtInSettingsRegistry();
    require(registry.validationErrors().isEmpty() &&
                registry.defaultLocation().pageId == u"ai-tools",
            "default destination and registry");
    const auto& catalog = registry.catalog();
    require(!catalog.page(u"account"_s) && !catalog.pageForRoute(u"/settings/account"_s) &&
                !registry.fieldForConfigurationKey(u"api_configuration/server_url"_s) &&
                !registry.fieldForConfigurationKey(u"updates/mode"_s) &&
                !registry.fieldForConfigurationKey(u"network/proxy"_s) &&
                !registry.fieldForConfigurationKey(u"mcp/enabled"_s),
            "no account, updater, service endpoint or proxy controls in navigation or search");
    for (const auto& page : registry.pages()) {
        require(!page.title.translated().contains(u"Snow Shot", Qt::CaseInsensitive),
                "page branding");
        for (const auto& section : page.sections) {
            for (const auto& item : section.items) {
                require(
                    item.id != u"storage.cloud-settings-sync" &&
                        !item.title.translated().contains(u"Snow Shot", Qt::CaseInsensitive) &&
                        !item.description.translated().contains(u"Snow Shot", Qt::CaseInsensitive),
                    "no account or legacy service in indexed settings");
            }
        }
    }
    const QString dir = qEnvironmentVariable("SHOT_RENDER_DIR");
    auto render = [&](QWidget& w, const QString& file) {
        for (int i = 0; i < 6; ++i)
            QApplication::processEvents();
        if (!dir.isEmpty()) {
            QDir().mkpath(dir);
            require(w.grab().save(dir + u'/' + file), "save settings render");
        }
    };
    QList<Installation> tools = {{Tool::Codex, {}, {}}, {Tool::Antigravity, {}, {}}};
    {
        ShotSettingsPage page(u"⌥⌘1"_s, false, nullptr, [&] { return tools; });
        page.resize(675, 560);
        page.show();
        auto* codex = page.findChild<QAbstractButton*>(u"shotDefaultCodex"_s);
        auto* ag = page.findChild<QAbstractButton*>(u"shotDefaultAntigravity"_s);
        auto* share = page.findChild<QCheckBox*>(u"shotShareSource"_s);
        auto* scan = page.findChild<QPushButton*>(u"shotRescan"_s);
        require(codex && ag && share && scan && share->isChecked() && codex->isChecked(),
                "installed tools and defaults");
        page.setShortcut(u"⌥⌘4"_s);
        require(page.findChild<QPushButton*>(u"shotCapture"_s)->text().contains(u"⌥⌘4"),
                "updated capture shortcut");
        ag->click();
        share->click();
        require(ag->isChecked() && !codex->isChecked() && !shareSource() &&
                    preferredTool() == Tool::Antigravity,
                "preferences saved");
        tools.removeLast();
        scan->click();
        require(!ag->isEnabled() && codex->isChecked() && preferredTool() == Tool::Antigravity,
                "missing app cannot be selected and user's preference survives");
        render(page, u"one-tool.png"_s);
        tools.clear();
        scan->click();
        require(!ag->isChecked() && !codex->isEnabled() && !codex->isChecked(), "neither tool");
        render(page, u"no-tools.png"_s);
    }
    {
        ShotSettingsPage page({}, false, nullptr, [] {
            return QList<Installation>{{Tool::Codex, {}, {}}, {Tool::Antigravity, {}, {}}};
        });
        auto* ag = page.findChild<QAbstractButton*>(u"shotDefaultAntigravity"_s);
        require(ag->isChecked() && !page.findChild<QCheckBox*>()->isChecked(),
                "preferences restored");
        setShareSource(true);
        setPreferredTool(Tool::Codex);
    }
    snow_shot::presentation::GlobalShortcutManager shortcuts;
    settings::BuiltInSettingsBackend backend(shortcuts);
    settings::SettingsRuntimeSession session(registry, backend);
    MainWindow window(registry, session);
    window.setAttribute(Qt::WA_DeleteOnClose, false);
    window.resize(960, 670);
    window.show();
    auto* home = window.findChild<ShotSettingsPage*>(u"shotDelivery"_s);
    require(home && home->isVisible(), "AI settings are the initial page");
    render(window, u"settings.png"_s);
    window.resize(820, 568);
    render(window, u"compact.png"_s);
    window.resize(960, 670);
    auto* capture = home->findChild<QPushButton*>(u"shotCapture"_s);
    int count = 0;
    QObject::connect(&window, &MainWindow::screenshotRequested, [&] { ++count; });
    capture->click();
    require(count == 1, "header capture action");
    home->findChild<QPushButton*>(u"shotShortcutSettings"_s)->click();
    auto* card = window.findChild<ContentCardWidget*>();
    require(card && card->currentLocation().pageId == u"global-hotkeys", "shortcut action");
    render(window, u"shortcuts.png"_s);
    card->setCurrentRoute(u"/settings/general"_s);
    render(window, u"general.png"_s);
    card->setCurrentRoute(u"/settings/screenshots"_s);
    render(window, u"capture-settings.png"_s);
    card->setCurrentRoute(u"/settings/desktop-tools"_s);
    require(!registry.fieldForConfigurationKey(u"tray/icon"_s) &&
                !registry.fieldForConfigurationKey(u"tray/dark_icon"_s) &&
                registry.fieldForConfigurationKey(u"tray/use_system_icon_color"_s),
            "the menu bar uses the app mark with native appearance");
    render(window, u"desktop.png"_s);
    card->setCurrentRoute(u"/settings/general-appearance"_s);
    render(window, u"appearance.png"_s);
    card->setCurrentRoute(u"/settings/connections-services"_s);
    render(window, u"models.png"_s);
    card->setCurrentRoute(u"/settings/ai-tools"_s);
    auto* agentPage = window.findChild<ShotSettingsPage*>(u"shotDelivery"_s);
    require(agentPage, "AI page restored");
    agentPage->findChild<QPushButton*>(u"shotPermissions"_s)->click();
    require(card->currentLocation().pageId == u"app-permissions", "permissions shortcut");
    render(window, u"permissions.png"_s);
    card->setCurrentRoute(u"/about"_s);
    render(window, u"about.png"_s);
    card->setCurrentRoute(u"/settings/ai-tools"_s);
    require(window.findChild<ShotSettingsPage*>(u"shotDelivery"_s), "home navigation");
    window.hide();
    std::puts("PASS launch surface, branding, discovery, persistence and screenshot preferences");
}

} // namespace

int main(int argc, char** argv) {
    QStandardPaths::setTestModeEnabled(true);
    QTemporaryDir root;
    require(root.isValid(), "temporary fixture home");
    const auto home = root.path();
    qputenv("CODEX_HOME", QFile::encodeName(home));
    QDir dir(home);
    require(dir.mkdir(u"test-workspace"_s) && dir.mkdir(u"other"_s) && dir.mkdir(u"bin"_s),
            "project roots");
    write(dir.filePath(u"mode"_s), "capture");
    const auto screens = dir.filePath(u"screen.json"_s);
    write(
        screens,
        R"({"screens":[{"name":"Studio","x":0,"y":0,"width":1440,"height":900,"logicalDpi":96,"logicalBaseDpi":96,"dpr":1.0}]})");
    qputenv("QT_QPA_PLATFORM", "offscreen:configfile=" + QFile::encodeName(screens));
    QCoreApplication::setOrganizationName(u"CodexShotTests"_s);
    QCoreApplication::setApplicationName(u"CaptureFixture"_s);
    QSettings::setDefaultFormat(QSettings::IniFormat);
    QSettings::setPath(QSettings::IniFormat, QSettings::UserScope, home);
    QApplication app(argc, argv);
    app.setQuitOnLastWindowClosed(false);
    adqt::widgets::initializePlatformCompatibility(app);
    auto& storage = snow_shot::storage::ApplicationStorage::instance();
    require(storage.initialize({dir.filePath(u"bin"_s), home, 60000}).success, "storage");
    storage.configuration().setValues({{u"mcp/enabled"_s, false},
                                       {u"tray/enabled"_s, false},
                                       {u"screenshot_ui/shortcut_hint_opacity"_s, 0}});
    snow_shot::presentation::LanguageManager::instance().initialize();
    snow_shot::presentation::styles::ThemeManager::instance().initialize(app);
    QTranslator tr;
    if (tr.load(u":/i18n/snow_shot_zh_CN.qm"_s))
        QCoreApplication::installTranslator(&tr);
    QCoreApplication::setApplicationVersion(QStringLiteral(SNOW_DIAGNOSTICS_VERSION));
    checkHome();
    checkEditor(home);
    QThreadPool::globalInstance()->waitForDone();
    storage.shutdown();
    return 0;
}
