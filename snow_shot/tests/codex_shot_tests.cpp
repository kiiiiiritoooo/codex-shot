// SPDX-License-Identifier: GPL-3.0-or-later
#include "antigravity.h"
#include "codexclient.h"
#include "codexcomposer.h"

#include <QAbstractButton>
#include <QApplication>
#include <QBuffer>
#include <QDir>
#include <QElapsedTimer>
#include <QFile>
#include <QInputMethodEvent>
#include <QJsonDocument>
#include <QJsonObject>
#include <QKeyEvent>
#include <QLabel>
#include <QLineEdit>
#include <QListWidget>
#include <QPainter>
#include <QPlainTextEdit>
#include <QSettings>
#include <QTemporaryDir>
#include <QThread>
#include <QThreadPool>
#include <QTranslator>
#include <algorithm>
#include <cstdio>
#include <cstdlib>
#include <sqlite3.h>

namespace {
using namespace Qt::StringLiterals;
using namespace snow_shot::codex;
void require(bool condition, const char* message) {
    if (!condition) {
        std::fprintf(stderr, "FAIL %s\n", message);
        std::exit(1);
    }
}
void waitUntil(std::function<bool()> predicate, const char* message) {
    QElapsedTimer timer;
    timer.start();
    while (!predicate() && timer.elapsed() < 15000) {
        QApplication::processEvents(QEventLoop::AllEvents, 40);
        QThread::msleep(4);
    }
    require(predicate(), message);
}
void writeFile(const QString& name, const QByteArray& content) {
    QFile file(name);
    require(file.open(QIODevice::WriteOnly | QIODevice::Truncate) &&
                file.write(content) == content.size(),
            "write fixture");
}
QByteArray sample() {
    QImage image(360, 200, QImage::Format_RGB32);
    image.fill(Qt::white);
    QPainter painter(&image);
    painter.setPen(Qt::NoPen);
    painter.setBrush(QColor(120, 76, 224));
    painter.drawRect(120, 40, 120, 120);
    painter.end();
    QByteArray png;
    QBuffer buffer(&png);
    buffer.open(QIODevice::WriteOnly);
    require(image.save(&buffer, "PNG"), "encode sample PNG");
    return png;
}
QString tid(int suffix) {
    return u"12345678-1111-4222-8222-00000000000"_s + QString::number(suffix);
}
void insertSetting(sqlite3* db, const char* key, const QJsonObject& obj) {
    sqlite3_stmt* s = nullptr;
    require(sqlite3_prepare_v2(db, "insert into settings values ('global',?,?)", -1, &s, nullptr) ==
                SQLITE_OK,
            "prepare");
    const auto json = QJsonDocument(obj).toJson(QJsonDocument::Compact);
    sqlite3_bind_text(s, 1, key, -1, SQLITE_STATIC);
    sqlite3_bind_text(s, 2, json.constData(), -1, SQLITE_STATIC);
    require(sqlite3_step(s) == SQLITE_DONE, "insert");
    sqlite3_finalize(s);
}
void fixture(const QString& home) {
    require(QDir(home).mkdir(u"test-workspace"_s) && QDir(home).mkdir(u"other"_s),
            "create fixture roots");
    sqlite3* db = nullptr;
    const auto file = QFile::encodeName(home + u"/.codex-global-state.sqlite"_s);
    require(sqlite3_open(file.constData(), &db) == SQLITE_OK, "fixture database");
    require(sqlite3_exec(db, "create table settings(scope,key,value)", nullptr, nullptr, nullptr) ==
                SQLITE_OK,
            "fixture table");
    insertSetting(db, "app-server-project-id-by-legacy-project-id-by-host",
                  {{u"local:"_s + home, QJsonObject{{u"old-a"_s, u"a"_s}, {u"old-b"_s, u"b"_s}}}});
    const auto owner = [](const QString& project) {
        return QJsonObject{{u"projectKind"_s, u"local"_s}, {u"projectId"_s, project}};
    };
    insertSetting(
        db, "thread-project-assignments",
        {{tid(2), owner(u"old-a"_s)}, {tid(3), owner(u"old-b"_s)}, {tid(5), owner(u"old-a"_s)}});
    require(sqlite3_exec(db, R"(insert into settings values ('global','projectless-thread-ids',
                 '["32345678-1111-4222-8222-000000000000"]'))",
                         nullptr, nullptr, nullptr) == SQLITE_OK,
            "explicitly unassigned legacy thread");
    sqlite3_close(db);
}
int deliveries(const QString& home) {
    QFile file(home + u"/deliveries"_s);
    return file.open(QIODevice::ReadOnly) ? static_cast<int>(file.readAll().count('\n')) : 0;
}
void mode(const QString& home, const QByteArray& name) {
    writeFile(home + u"/mode"_s, name);
}
Client mock(const QString& home, bool wake = true) {
    return Client(QString::fromUtf8(CODEX_MOCK), home, [wake](const QString&) { return wake; });
}
void testLocalProjectIndex() {
    QTemporaryDir root;
    require(root.isValid(), "temporary project index");
    const auto home = root.path();
    fixture(home);
    mode(home, "project-index");
    const auto marker = home + u"/server-started"_s;
    const auto path = home + u"/state_5.sqlite"_s;
    sqlite3* db = nullptr;
    require(sqlite3_open(QFile::encodeName(path).constData(), &db) == SQLITE_OK, "open test index");
    const auto execute = [db](const char* sql) {
        require(sqlite3_exec(db, sql, nullptr, nullptr, nullptr) == SQLITE_OK, "update test index");
    };
    execute(R"(
        CREATE TABLE projects(id TEXT PRIMARY KEY, name TEXT, position INTEGER);
        CREATE TABLE project_roots(project_id TEXT, position INTEGER, path TEXT);
        INSERT INTO projects VALUES ('a','  Local  ',2),('b','',0),('c','Skip',1);
        INSERT INTO project_roots VALUES ('a',1,'/tmp/second'),('b',0,'/tmp/first'),
            ('a',0,'/tmp/a/../primary'),('c',0,'relative');
    )");
    const auto client = mock(home);
    const auto projects = client.projects();
    const Project local{u"a"_s, u"Local"_s, {u"/tmp/primary"_s, u"/tmp/second"_s}};
    const Project first{u"b"_s, u"first"_s, {u"/tmp/first"_s}};
    require(!QFile::exists(marker), "a regular screenshot should not launch a Codex process");
    require(projects.ok() && projects.value == QList<Project>{Project::noProject(), first, local},
            "local project order, normalized paths and fallback names match project/list");
    execute("DELETE FROM project_roots WHERE project_id='b'");
    require(client.projects().value == QList<Project>{Project::noProject(), local} &&
                !QFile::exists(marker),
            "the next screenshot reflects changes without a server or stale cache");
    require(client.conversations(local).error == Error::ProjectChanged && QFile::exists(marker),
            "conversation lookup validates local choices against the live server");
    require(QFile::remove(marker), "reset server marker");
    Dispatch dispatch;
    require(client.send({local, {}, u"Test"_s, sample()}, dispatch).error ==
                    Error::ProjectChanged &&
                QFile::exists(marker) && deliveries(home) == 0,
            "a stale entry must not allow creation or delivery");
    require(QFile::remove(marker), "reset server marker");
    const auto refreshed = client.projects(Client::ProjectLookup::Refresh);
    require(refreshed.ok() && refreshed.value.size() == 3 && !refreshed.value.contains(local) &&
                QFile::exists(marker),
            "retry after project changes bypasses the stale local database");
    require(QFile::remove(marker), "reset server marker");
    const auto newer = home + u"/state_6.sqlite"_s;
    writeFile(newer, {});
    require(client.projects().value == refreshed.value && QFile::exists(marker),
            "do not use an old index after a Codex schema upgrade");
    require(QFile::remove(newer) && QFile::remove(marker), "reset schema probe");
    execute("DELETE FROM projects");
    require(client.projects().value == QList<Project>{Project::noProject()} &&
                !QFile::exists(marker),
            "empty local index supports unassigned chats without a worker");
    execute("DROP TABLE projects");
    sqlite3_close(db);
    require(client.projects().value.size() == 3 && QFile::exists(marker),
            "unsupported index falls back to the normal protocol");
}
void testClient(const QString& home) {
    mode(home, "ok");
    const auto client = mock(home);
    const auto projects = client.projects();
    require(projects.ok() && projects.value.size() == 3 && projects.value.first().roots.isEmpty() &&
                !projects.value.first().id.isEmpty() && projects.value[1].id == u"a" &&
                projects.value.last().id == u"b",
            "no project precedes the paged project list");
    const auto project = projects.value[1];
    const auto threads = client.conversations(project);
    require(threads.ok() && threads.value.size() == 3 && threads.value[0].id == tid(5) &&
                threads.value[1].id == tid(2) && threads.value[2].id == tid(1),
            "legacy assignment, worktrees, conflicts and deduplication");
    mode(home, "thread-pages");
    const auto paged = client.conversations(project);
    require(paged.ok() && paged.value.size() == 3 && paged.value[0].id == tid(5) &&
                paged.value[1].id == tid(2) && paged.value[2].id == tid(1),
            "paged results keep their sort order and deduplicate across pages and filters");
    mode(home, "thread-cycle");
    const auto invalid = client.conversations(project);
    require(invalid.error == Error::Rejected && invalid.value.isEmpty(),
            "reject a broken thread cursor without publishing partial chat history");
    mode(home, "ok");
    const auto png = sample();
    const Submission fresh{project, {}, u"Check the button"_s, png};
    Submission existing{project, threads.value[1], u"Continue"_s, png};
    const auto send = [&](const Submission& job, Error expected, bool wake = true) {
        Dispatch dispatch;
        const auto r = mock(home, wake).send(job, dispatch);
        require(r.error == expected, "send result");
        return r.value;
    };
    require(send(fresh, Error::None).threadId == tid(9), "new threads are durable before enqueue");
    require(send(existing, Error::None).threadId == tid(2), "existing conversation kept its id");
    auto bad = existing;
    bad.conversation.id = tid(3);
    send(bad, Error::ConversationChanged);
    bad.conversation.id = tid(4);
    send(bad, Error::ConversationChanged);
    bad.conversation.id = u"bad"_s;
    send(bad, Error::ConversationChanged);
    bad = existing;
    bad.prompt = u" \n "_s;
    send(bad, Error::InvalidInput);
    bad = existing;
    bad.png = "invalid";
    send(bad, Error::InvalidInput);
    bad = existing;
    bad.png.resize(20 * 1024 * 1024 + 1);
    send(bad, Error::TooLarge);
    Dispatch cancelled;
    require(cancelled.cancel() && client.send(fresh, cancelled).error == Error::Cancelled,
            "cancel before send");
    mode(home, "moved");
    send(existing, Error::ProjectChanged);
    mode(home, "archived");
    send(existing, Error::ConversationChanged);
    mode(home, "bad-owner");
    send(fresh, Error::ConversationChanged);
    require(deliveries(home) == 2, "invalid destinations never receive a screenshot");
    mode(home, "no-projects");
    const auto empty = client.projects();
    require(empty.ok() && empty.value == QList<Project>{projects.value.first()},
            "an empty Codex account can still chat without a project");
    mode(home, "cycle");
    require(client.projects().error == Error::Rejected, "cursor cycle");
    mode(home, "rejected");
    send(existing, Error::Rejected);
    mode(home, "wrong-id");
    send(existing, Error::ReceiptUnknown);
    mode(home, "missing-image");
    send(existing, Error::ReceiptUnknown);
    mode(home, "wrong-text");
    send(existing, Error::ReceiptUnknown);
    mode(home, "wrong-png");
    send(existing, Error::ReceiptUnknown);
    mode(home, "expanded");
    send(existing, Error::None);
    mode(home, "disconnect");
    send(existing, Error::ReceiptUnknown);
    mode(home, "ok");
    require(send(existing, Error::WakeFailed, false).queued, "failed wake keeps queue receipt");
    require(deliveries(home) == 10, "no automatic retries");
    auto large = existing;
    large.prompt = u"Brace } and \"url\":\"data:image/png;base64,\".\nΩ 😀"_s;
    large.png.append(QByteArray(512 * 1024 + 1, static_cast<char>(0xff)));
    mode(home, "split-receipt");
    send(large, Error::None);
    QFile receivedText(home + u"/actual.txt"_s);
    QFile receivedImage(home + u"/actual.png"_s);
    require(receivedText.open(QIODevice::ReadOnly) && receivedImage.open(QIODevice::ReadOnly) &&
                receivedText.readAll() == large.prompt.toUtf8() &&
                receivedImage.readAll() == large.png,
            "multiline text, escaped delimiters and a large binary message survive partial reads");
    mode(home, "damaged-png");
    send(large, Error::ReceiptUnknown);
    require(deliveries(home) == 12, "never retry a receipt with a same-size corrupted payload");
    mode(home, "ok");
    require(Client(QString(), home, {}).projects().error == Error::MissingCodex, "Codex missing");
    std::puts("PASS project and thread routing, two-process handoff, receipts, failure recovery");
}

void testProjectless(const QString& home) {
    mode(home, "ok");
    const auto client = mock(home);
    const auto none = Project::noProject();
    const auto before = deliveries(home);
    const auto history = client.conversations(none);
    require(history.ok() && history.value.size() == 2 && history.value[0].title == u"Moved out" &&
                history.value[1].title == u"General chat" &&
                QFile::exists(home + u"/listed-unassigned"_s),
            "only unassigned, current, top-level chats are returned, even for old project data");
    const auto png = sample();
    const auto send = [&](const Conversation& chat, Error expected) {
        Dispatch dispatch;
        const auto result = client.send({none, chat, u"General question"_s, png}, dispatch);
        require(result.error == expected && result.value.queued == (expected == Error::None),
                "verify destination before sending outside a project");
        return result.value.threadId;
    };
    require(send(history.value.last(), Error::None) == history.value.last().id,
            "continue unassigned chat");
    mode(home, "reassigned");
    send(history.value.last(), Error::ConversationChanged);
    mode(home, "ok");
    send({tid(2), {}, home + u"/test-workspace"_s}, Error::ConversationChanged);
    mode(home, "no-projects");
    require(send({}, Error::None) == tid(9), "new conversation on an account with no projects");
    const auto createdFolder = [&] {
        QFile file(home + u"/created.json"_s);
        require(file.open(QIODevice::ReadOnly), "saved outside project");
        return QJsonDocument::fromJson(file.readAll()).object().value(u"cwd").toString();
    };
    const auto first = createdFolder();
    mode(home, "ok");
    send({}, Error::None);
    require(first != createdFolder() && QFileInfo(first).isDir() &&
                QFileInfo(createdFolder()).isDir(),
            "new chats do not share their working folder");
    for (const auto* scenario : {"wrong-project", "wrong-saved", "wrong-cwd"}) {
        mode(home, scenario);
        send({}, Error::ConversationChanged);
    }
    mode(home, "bad-root");
    send({}, Error::WorkspaceUnavailable);
    require(deliveries(home) == before + 3, "no delivery to changed or invalid destinations");
    mode(home, "ok");
    std::puts(
        "PASS no project, empty account, private working folders, continuation and reassignment");
}

void testPlacement() {
    for (int x : {-1920, 0, 1536})
        for (int y : {-1080, 0, 740})
            for (int dy : {0, 120, 520, 870, 1000})
                for (int w : {360, 600, 768, 1920})
                    for (bool above : {false, true})
                        for (int h : {52, 110, 398}) {
                            const QRect screen(x, y, w, 1080);
                            const QRect toolbar(x + w - 620, y + dy, 620, 72);
                            const auto rect = CodexShotComposer::placement(
                                {620, h}, screen, toolbar, {x + 5, y + 20, 200, 150}, above);
                            require(screen.contains(rect), "panel stays on display");
                            require(!toolbar.adjusted(0, 8, 0, -8).intersects(rect),
                                    "visible panel avoids toolbar");
                        }
    std::puts("PASS 1080 placement cases");
}

template <class T> T* child(QWidget& widget, const char* name) {
    T* item = widget.findChild<T*>(QString::fromUtf8(name));
    require(item != nullptr, "find UI control");
    return item;
}
void press(QWidget* widget, int key, Qt::KeyboardModifiers mod = Qt::NoModifier) {
    QKeyEvent event(QEvent::KeyPress, key, mod);
    QApplication::sendEvent(widget, &event);
}
void render(QWidget& widget, const QString& name) {
    const auto dir = qEnvironmentVariable("SHOT_RENDER_DIR");
    if (dir.isEmpty())
        return;
    QDir().mkpath(dir);
    QApplication::processEvents();
    require(widget.grab().save(QDir(dir).filePath(name + u".png"_s)), "save UI render");
}
void testComposer(const QString& home) {
    const QRect screen(0, 0, 1440, 900), toolbar(300, 400, 670, 72), selection(300, 100, 670, 290);
    const auto png = sample();
    int exports = 0, accepted = 0;
    QString thread;
    const int before = deliveries(home);
    CodexShotComposer c(
        [&](auto done) {
            ++exports;
            done(png);
        },
        mock(home));
    QObject::connect(&c, &CodexShotComposer::delivered, [&](const QString& id, const QString&) {
        thread = id;
        ++accepted;
    });
    auto* prompt = child<QPlainTextEdit>(c, "codexPrompt");
    auto* project = child<QAbstractButton>(c, "codexProject");
    auto* history = child<QAbstractButton>(c, "codexThread");
    auto* send = child<QAbstractButton>(c, "codexSend");
    auto* search = child<QLineEdit>(c, "codexSearch");
    auto* list = child<QListWidget>(c, "codexOptions");
    c.present(selection, toolbar, screen, false);
    waitUntil([&] { return project->isEnabled(); }, "projects loaded");
    require(!send->isEnabled() && history->isEnabled() &&
                project->text() == CodexShotComposer::tr("No project"),
            "new users start outside a project and can select a conversation");
    project->click();
    require(list->count() == 3 && list->item(0)->text() == project->text(),
            "no project and same name projects remain selectable");
    render(c, u"projects"_s);
    search->setText(u"test-workspace"_s);
    require(list->count() == 1, "project path search");
    press(search, Qt::Key_Return);
    require(project->text() == u"Demo" && history->isEnabled(), "project chosen");
    prompt->setPlainText(u"Fix the toolbar"_s);
    prompt->moveCursor(QTextCursor::End);
    press(prompt, Qt::Key_Return, Qt::ShiftModifier);
    require(prompt->toPlainText().endsWith(u'\n') && exports == 0, "Shift+Enter inserts newline");
    QInputMethodEvent composing(u"pin"_s, {});
    QApplication::sendEvent(prompt, &composing);
    press(prompt, Qt::Key_Return);
    QInputMethodEvent committed;
    committed.setCommitString(u"input"_s);
    QApplication::sendEvent(prompt, &committed);
    press(prompt, Qt::Key_Return);
    require(exports == 0, "input method confirmation is not a send");
    render(c, u"compose"_s);
    history->click();
    waitUntil([&] { return list->count() == 4; }, "conversation list");
    require(list->item(1)->data(Qt::AccessibleDescriptionRole).toString().contains(u"/other") &&
                !list->item(2)
                     ->data(Qt::AccessibleDescriptionRole)
                     .toString()
                     .contains(u"/test-workspace"),
            "show only distinct worktree paths in chat list");
    render(c, u"threads"_s);
    search->setText(u"legacy"_s);
    press(search, Qt::Key_Return);
    require(history->text() == u"Legacy chat", "old chat selected");
    project->click();
    search->setText(u"other"_s);
    press(search, Qt::Key_Return);
    require(history->text() != u"Legacy chat", "changing project resets conversation");
    project->click();
    search->setText(u"test-workspace"_s);
    press(search, Qt::Key_Return);
    history->click();
    waitUntil([&] { return list->count() == 4; }, "conversation reload");
    search->setText(u"legacy"_s);
    press(search, Qt::Key_Return);
    send->click();
    send->click();
    press(prompt, Qt::Key_Return);
    waitUntil([&] { return accepted == 1; }, "button delivery");
    require(thread == tid(2) && exports == 1 && deliveries(home) == before + 1,
            "send once to selected existing chat");
    c.endCapture();
    c.present(selection, toolbar, screen, false);
    waitUntil([&] { return history->isEnabled(); }, "last successful project");
    require(prompt->toPlainText().isEmpty() && history->text() != u"Legacy chat",
            "new capture has no old content");
    prompt->setPlainText(u"Investigate this layout"_s);
    press(prompt, Qt::Key_Return);
    waitUntil([&] { return accepted == 2; }, "Enter delivery");
    require(thread == tid(9) && exports == 2 && deliveries(home) == before + 2,
            "Enter starts fresh thread");
    c.endCapture();
    mode(home, "wrong-id");
    c.present(selection, toolbar, screen, false);
    waitUntil([&] { return history->isEnabled(); }, "project ready after fresh send");
    prompt->setPlainText(u"Keep this draft"_s);
    send->click();
    waitUntil([&] { return child<QAbstractButton>(c, "codexRecovery")->isVisible(); },
              "show uncertain status");
    require(!send->isEnabled() && prompt->toPlainText() == u"Keep this draft",
            "retain text and prevent duplicate");
    render(c, u"uncertain"_s);
    c.endCapture();
    mode(home, "ok");
    std::puts("PASS keyboard, input method, search, project switch, new/continue, no duplicate, "
              "draft retention");
}

void testOptionalProjectPicker(const QString& home) {
    const auto key = projectKey(Tool::Codex);
    const auto old = QSettings().value(key);
    QSettings().setValue(key, u"p17"_s);
    mode(home, "many");
    CodexShotComposer c([](auto done) { done(sample()); }, mock(home));
    auto* project = child<QAbstractButton>(c, "codexProject");
    auto* prompt = child<QPlainTextEdit>(c, "codexPrompt");
    auto* send = child<QAbstractButton>(c, "codexSend");
    auto* list = child<QListWidget>(c, "codexOptions");
    auto* search = child<QLineEdit>(c, "codexSearch");
    const auto present = [&] {
        c.present({200, 40, 670, 214}, {200, 264, 670, 72}, {0, 0, 1440, 900}, false);
        waitUntil([&] { return project->isEnabled(); }, "optional project picker loaded");
    };
    present();
    require(project->text() == u"Project 17", "preserve a valid previous project");
    project->click();
    QApplication::processEvents();
    const auto label = CodexShotComposer::tr("No project");
    require(list->count() == 19 && list->item(0)->text() == label && list->currentRow() == 1 &&
                list->item(1)->text() == project->text() &&
                list->viewport()->rect().contains(list->visualItemRect(list->item(0))),
            "no project and the remembered project are both visible without scrolling");
    render(c, u"many-projects"_s);
    press(search, Qt::Key_Up);
    press(search, Qt::Key_Return);
    require(project->text() == label, "one arrow selects no project");
    c.endCapture();
    require(QSettings().value(key) == u"p17"_s, "cancel does not update the previous choice");
    mode(home, "no-projects");
    present();
    require(project->text() == label, "a stale project falls back to no project");
    prompt->setPlainText(u"Help me with the screenshot"_s);
    require(send->isEnabled(), "empty account can send without opening the picker");
    QString recipient;
    QObject::connect(&c, &CodexShotComposer::delivered,
                     [&](const QString&, const QString& name) { recipient = name; });
    press(prompt, Qt::Key_Return);
    waitUntil([&] { return !recipient.isEmpty(); }, "no-project Enter delivery");
    require(recipient == toolName(Tool::Codex) && QSettings().value(key) == Project::noProject().id,
            "successful general chat remembers the destination and names the tool in the receipt");
    c.endCapture();
    mode(home, "ok");
    present();
    require(project->text() == label, "no project survives the return of real projects");
    c.endCapture();
    QSettings().setValue(key, old);
    std::puts(
        "PASS optional project picker, disappearing project and empty account Enter delivery");
}

void testLaunchers() {
    const auto app = u"/Applications/Test.app"_s;
    const auto vpn = u"/Users/Test User/Applications/Tool VPN.app"_s;
    require(launchArguments(Tool::Codex, app, vpn) == QStringList{u"-g"_s, vpn} &&
                launchArguments(Tool::Antigravity, app, vpn) ==
                    QStringList{u"-g"_s, vpn, u"--args"_s, u"--background"_s},
            "launcher takes precedence and receives no user data");
    require(launchArguments(Tool::Codex, app, {}).isEmpty() &&
                launchArguments(Tool::Antigravity, app, {}) == QStringList{u"-g"_s, app},
            "no launcher required for a standard install");
    require(!prepareDesktop(Tool::Codex, u"/missing-app"_s) &&
                !prepareDesktop(Tool::Antigravity, u"/missing-app"_s),
            "refuse unknown app bundles");
}

void testAntigravityIndex() {
    QTemporaryDir root;
    const auto home = root.path();
    QDir dir(home);
    require(root.isValid() && dir.mkpath(u"config/projects"_s) && dir.mkpath(u"antigravity"_s),
            "temporary Antigravity home");
    const auto projectsDir = home + u"/config/projects/"_s;
    writeFile(
        projectsDir + u"alpha.json"_s,
        R"({"id":"alpha","name":"One","projectResources":[{"uri":"file:///tmp/one%20two"}]})");
    writeFile(projectsDir + u"nested.json"_s, R"({"id":"nested","name":"Sidecar","sidecar":{}})");
    writeFile(projectsDir + u"gone.json"_s, R"({"id":"gone","name":"Gone","archived":true})");
    writeFile(projectsDir + u"renamed.json"_s, R"({"id":"other","name":"Wrong"})");
    const auto all = antigravity::projects(home);
    const Project project{u"alpha"_s, u"One"_s, {u"/tmp/one two"_s}};
    require(all.ok() && all.value.size() == 2 && all.value[1] == project &&
                antigravity::projectLabel(all.value.first()) == u"No Project",
            "desktop projects and no-project option");
    const Submission fresh{project, {}, u"Test"_s, sample()};
    require(antigravity::validate(home, fresh) == Error::None &&
                antigravity::conversations(home, project).value.isEmpty(),
            "fresh profile can start a chat");
    sqlite3* db = nullptr;
    const auto dbPath = QFile::encodeName(home + u"/antigravity/conversation_summaries.db"_s);
    require(sqlite3_open(dbPath.constData(), &db) == SQLITE_OK, "temporary summary index");
    const auto exec = [&](const char* sql) {
        require(sqlite3_exec(db, sql, nullptr, nullptr, nullptr) == SQLITE_OK,
                "populate synthetic history");
    };
    exec(R"SQL(
    PRAGMA journal_mode=WAL;
    CREATE TABLE conversation_summaries(
        conversation_id TEXT, title TEXT, last_modified_time TEXT DEFAULT '2026-12-22T10:00:00',
        project_id TEXT DEFAULT 'alpha', parent_conversation_id TEXT, nesting_depth INTEGER,
        not_fully_idle INTEGER,killed INTEGER,status TEXT DEFAULT 'CASCADE_RUN_STATUS_IDLE',
        app_data_dir TEXT DEFAULT 'antigravity');
    INSERT INTO conversation_summaries(conversation_id,title) VALUES
        ('12345678-1111-4222-8222-000000000001','One chat'),
        ('12345678-1111-4222-8222-000000000002','Archived'),('bad-id','Invalid');
    INSERT INTO conversation_summaries(conversation_id,title,app_data_dir) VALUES
        ('12345678-1111-4222-8222-000000000003','CLI','antigravity-cli');
    INSERT INTO conversation_summaries(conversation_id,title,not_fully_idle) VALUES
        ('12345678-1111-4222-8222-000000000004','Busy',1);
    INSERT INTO conversation_summaries(conversation_id,title,parent_conversation_id) VALUES
        ('12345678-1111-4222-8222-000000000005','Child','12345678-1111-4222-8222-000000000001');
    INSERT INTO conversation_summaries(conversation_id,title,project_id) VALUES
        ('12345678-1111-4222-8222-000000000006','Elsewhere','other'),
        ('12345678-1111-4222-8222-000000000007','General chat','outside-of-project');
    )SQL");
    const auto general = antigravity::conversations(home, Project::noProject());
    require(general.ok() && general.value.size() == 1 && general.value[0].id == tid(7) &&
                antigravity::validate(home, {Project::noProject(), general.value[0], u"OK"_s,
                                             sample()}) == Error::None,
            "Antigravity keeps its own general chat identifier");
    require(antigravity::conversations(home, project).value.size() == 2, "lazy archive index");
    exec(R"SQL(
    CREATE VIRTUAL TABLE conversations_fts USING fts5(conversation_id UNINDEXED,archived UNINDEXED,title);
    INSERT INTO conversations_fts VALUES ('12345678-1111-4222-8222-000000000002',1,'Archived');
    )SQL");
    const auto chats = antigravity::conversations(home, project);
    require(chats.ok() && chats.value.size() == 1 && chats.value.first().id == tid(1) &&
                chats.value.first().title == u"One chat" && chats.value.first().updated > 0,
            "only idle, top-level, non-archived chats in the selected desktop project");
    auto job = fresh;
    job.conversation = chats.value.first();
    require(antigravity::validate(home, job) == Error::None, "existing desktop conversation");
    exec("PRAGMA wal_checkpoint(TRUNCATE)");
    require(sqlite3_close(db) == SQLITE_OK, "checkpoint summary WAL");
    const auto walFile = QFile::decodeName(dbPath) + u"-wal"_s;
    const auto shmFile = QFile::decodeName(dbPath) + u"-shm"_s;
    // System SQLite can leave an empty WAL after closing. Recreate the desktop
    // client's fully idle state in the synthetic temporary fixture only.
    for (const auto& path : {walFile, shmFile})
        if (QFileInfo::exists(path))
            require(QFile::remove(path), "retire synthetic WAL sidecars");
    require(antigravity::validate(home, job) == Error::None, "read a checkpointed WAL database");
    require(!QFileInfo::exists(walFile) && !QFileInfo::exists(shmFile),
            "idle history lookup must not create database sidecars");
    require(sqlite3_open(dbPath.constData(), &db) == SQLITE_OK, "reopen desktop summary");
    exec("UPDATE conversation_summaries SET killed=1 WHERE title='One chat'");
    require(QFileInfo::exists(walFile) &&
                antigravity::validate(home, job) == Error::ConversationChanged,
            "active WAL is never bypassed");
    sqlite3_close(db);
    require(antigravity::validate(home, job) == Error::ConversationChanged,
            "stale conversation fails closed");
    writeFile(projectsDir + u"beta.json"_s, R"({"id":"beta","name":"One"})");
    require(antigravity::validate(home, fresh) == Error::ProjectChanged,
            "ambiguous desktop project fails closed");
    std::puts("PASS Antigravity local project/history filtering and stale targets");
}

void testSourceAndTools(const QString& home) {
    const SourceApp chat{u"Chat"_s, u"example.chat"_s};
    const SourceApp mail{u"Mail"_s, u"example.mail"_s};
    const QRect left(-820, 100, 400, 200), right(-300, 100, 260, 200);
    const SourceSnapshot source{
        {{left, chat}, {{-410, 100, 95, 200}, chat}, {{-1000, 0, 1000, 700}, mail}}, mail};
    require(source.under(left) == chat && source.under(right) == mail &&
                source.under({-820, 100, 790, 200}) == chat &&
                source.under({300, 100, 90, 90}).name.isEmpty() && source.under({}).name.isEmpty(),
            "visible area accounts for overlap, adjacent panes and secondary monitors");
    require(source.choices() == QList<SourceApp>{mail, chat} &&
                SourceSnapshot{{}, chat}.under(left) == chat,
            "source deduplication and fallback");
    require(withSource(u"  "_s, chat) == u"  " && withSource(u"question"_s, {}) == u"question" &&
                withSource(u"question"_s, {u"Cha\u202et\nTwo"_s, u"one\ttwo"_s})
                    .endsWith(u"Chat Two (one two)"),
            "source is optional and always a single line");
    const auto draft = u"Find this file"_s;
    const auto sent = withSource(draft, chat);
    require(sent.startsWith(draft + u"\n\n"_s) && sent.endsWith(u"Chat (example.chat)"),
            "append only application name and bundle identifier");
    const Installation codex{Tool::Codex, {}, {}}, ag{Tool::Antigravity, {}, {}};
    QList<Installation> installed{codex, ag};
    require(preferredTool() == Tool::Codex && shareSource() &&
                chooseTool({ag}, Tool::Codex) == Tool::Antigravity &&
                chooseTool({codex}, Tool::Antigravity) == Tool::Codex &&
                projectKey(Tool::Codex) != projectKey(Tool::Antigravity),
            "defaults and single-app fallback");
    const auto prior = deliveries(home);
    const auto previous = QSettings().value(projectKey(Tool::Codex));
    QSettings().remove(projectKey(Tool::Codex));
    setPreferredTool(Tool::Antigravity);
    mode(home, "capture");
    CodexShotComposer c([](auto done) { done(sample()); }, mock(home), [&] { return installed; });
    auto* prompt = child<QPlainTextEdit>(c, "codexPrompt");
    auto* tool = child<QAbstractButton>(c, "shotTool");
    auto* owner = child<QAbstractButton>(c, "shotSource");
    auto* project = child<QAbstractButton>(c, "codexProject");
    auto* history = child<QAbstractButton>(c, "codexThread");
    auto* send = child<QAbstractButton>(c, "codexSend");
    auto* search = child<QLineEdit>(c, "codexSearch");
    auto* options = child<QListWidget>(c, "codexOptions");
    const auto show = [&](const QRect& selection) {
        c.present(selection, {-810, 312, 725, 64}, {-1000, 0, 1000, 850}, false, source);
    };
    const auto choose = [&](int index) {
        require(options->count() > index, "valid row");
        options->setCurrentRow(index);
        press(search, Qt::Key_Return);
    };
    show(left);
    waitUntil([&] { return history->isEnabled(); }, "initial Antigravity selection");
    require(tool->isVisible() && c.target() == Tool::Antigravity &&
                owner->text().contains(chat.name),
            "preferred app with detected source");
    const auto newConversation = history->text();
    prompt->setPlainText(draft);
    render(c, u"dual"_s);
    const auto editorSize = c.size();
    const QRect moved{-998, 452, 725, 64}, screen{-1000, 0, 1000, 850};
    c.present(left, moved, screen, true);
    require(c.geometry() == CodexShotComposer::placement(editorSize, screen, moved, left, true) &&
                owner->text().contains(chat.name) && prompt->toPlainText() == draft,
            "a toolbar-only move preserves the editor, source and draft");
    c.present(right, {-780, 312, 725, 64}, {-1000, 0, 1000, 850}, false);
    require(owner->text().contains(mail.name), "source follows adjusted selection");
    owner->click();
    require(options->count() == 4, "automatic, hidden and two visible apps");
    choose(3);
    show(right);
    require(owner->text().contains(chat.name), "manual source survives adjustment");
    history->click();
    waitUntil([&] { return options->count() >= 2; }, "history loaded");
    choose(1);
    require(newConversation != history->text(), "old conversation selected");
    tool->click();
    require(options->currentRow() == 1 && search->isHidden(), "show the current tool");
    press(options, Qt::Key_Up);
    press(options, Qt::Key_Return);
    waitUntil([&] { return project->isEnabled(); }, "Codex projects reloaded");
    require(c.target() == Tool::Codex && preferredTool() == Tool::Antigravity &&
                history->isEnabled() && history->text() == newConversation && send->isEnabled() &&
                project->text() == CodexShotComposer::tr("No project") &&
                prompt->toPlainText() == draft && owner->text().contains(chat.name),
            "switch clears destination, keeps draft and source, leaves default alone");
    project->click();
    choose(1);
    owner->click();
    choose(1);
    require(!owner->text().contains(chat.name) && shareSource(), "one-shot opt-out");
    int accepted = 0;
    QObject::connect(&c, &CodexShotComposer::delivered, [&] { ++accepted; });
    send->click();
    waitUntil([&] { return accepted == 1; }, "send to local test receiver");
    QFile actual(home + u"/actual.txt"_s);
    require(actual.open(QIODevice::ReadOnly) && actual.readAll() == draft.toUtf8() &&
                deliveries(home) == prior + 1,
            "hidden source never leaves composer");
    c.endCapture();
    show(left);
    require(c.target() == Tool::Antigravity && owner->text().contains(chat.name),
            "new capture restores default and auto detection");
    c.endCapture();
    c.present(left, {-810, 312, 725, 64}, {-1000, 0, 1000, 850}, false, {{}, mail});
    require(owner->text().contains(mail.name) && !owner->text().contains(chat.name),
            "identical selection on the next screenshot uses its own source snapshot");
    c.endCapture();
    setShareSource(false);
    installed = {codex};
    show(left);
    waitUntil([&] { return history->isEnabled(); }, "single installed tool ready");
    require(!tool->isVisible() && c.target() == Tool::Codex && !owner->text().contains(chat.name),
            "single tool omits switch, privacy preference survives");
    owner->click();
    choose(0);
    require(owner->text().contains(chat.name) && !shareSource(), "one-shot source opt-in");
    c.endCapture();
    installed.clear();
    show(left);
    prompt->setPlainText(draft);
    require(!send->isEnabled() && !project->isVisible() && !tool->isVisible(),
            "no app never sends");
    render(c, u"missing"_s);
    installed = {ag, codex};
    child<QAbstractButton>(c, "codexRecovery")->click();
    waitUntil([&] { return history->isEnabled(); }, "rescan after install");
    require(tool->isVisible() && c.target() == Tool::Antigravity &&
                prompt->toPlainText() == draft && deliveries(home) == prior + 1,
            "recovery never auto-sends");
    c.endCapture();
    setShareSource(true);
    setPreferredTool(Tool::Codex);
    QSettings().setValue(projectKey(Tool::Codex), previous);
    mode(home, "ok");
    std::puts("PASS source area, privacy, provider defaults, switching and device changes");
}

void testCaptureLifetime(const QString& home) {
    const auto initial = deliveries(home);
    std::function<void(QByteArray)> pending;
    CodexShotComposer c([&pending](auto callback) { pending = std::move(callback); }, mock(home));
    auto* prompt = child<QPlainTextEdit>(c, "codexPrompt");
    auto* send = child<QAbstractButton>(c, "codexSend");
    auto* collapse = child<QAbstractButton>(c, "codexCollapse");
    auto* expand = child<QAbstractButton>(c, "codexExpand");
    auto* project = child<QAbstractButton>(c, "codexProject");
    auto* search = child<QLineEdit>(c, "codexSearch");
    auto* thread = child<QAbstractButton>(c, "codexThread");
    const auto present = [&] {
        c.present({340, 120, 700, 290}, {300, 415, 740, 68}, {0, 0, 1440, 900}, false);
    };
    int cancellations = 0;
    QObject::connect(&c, &CodexShotComposer::cancelRequested, [&] { ++cancellations; });
    present();
    waitUntil([&] { return thread->isEnabled(); }, "preferred project loaded");
    prompt->setPlainText(u"Keep while editing"_s);
    project->click();
    press(search, Qt::Key_Escape);
    require(!search->isVisible() && cancellations == 0, "Escape dismisses picker first");
    collapse->click();
    require(expand->isVisible() && !prompt->isVisible(), "collapse for annotation");
    expand->click();
    require(prompt->isVisible() && prompt->toPlainText() == u"Keep while editing",
            "expanding preserves draft");
    QPalette night = c.palette();
    night.setColor(QPalette::Window, QColor(21, 23, 31));
    c.setPalette(night);
    render(c, u"night"_s);
    send->click();
    require(bool(pending) && !send->isEnabled(), "snapshot export is pending");
    press(prompt, Qt::Key_Escape);
    require(cancellations == 1, "cancel before handoff");
    c.endCapture();
    present();
    waitUntil([&] { return thread->isEnabled(); }, "project loaded on subsequent capture");
    pending(sample());
    QThreadPool::globalInstance()->waitForDone();
    QApplication::processEvents();
    require(deliveries(home) == initial && prompt->toPlainText().isEmpty(),
            "late image callback cannot send to another capture");
    c.endCapture();
    std::puts("PASS picker Escape, collapse, draft, cancellation, stale image isolation");
}
} // namespace

int main(int argc, char** argv) {
    QApplication app(argc, argv);
    QTemporaryDir mockRoot;
    require(mockRoot.isValid(), "temporary home");
    QCoreApplication::setOrganizationName(u"CodexShotTests"_s);
    QCoreApplication::setApplicationName(u"CodexShotTest"_s);
    QSettings::setDefaultFormat(QSettings::IniFormat);
    QSettings::setPath(QSettings::IniFormat, QSettings::UserScope, mockRoot.path());
    QApplication::setQuitOnLastWindowClosed(false);
    QTranslator zh;
    if (!qEnvironmentVariableIsEmpty("SHOT_TEST_QM")) {
        require(zh.load(qEnvironmentVariable("SHOT_TEST_QM")), "load test locale");
        QCoreApplication::installTranslator(&zh);
    }
    fixture(mockRoot.path());
    testPlacement();
    QTemporaryDir unassigned;
    require(unassigned.isValid(), "separate home for general chats");
    fixture(unassigned.path());
    testProjectless(unassigned.path());
    testLocalProjectIndex();
    testClient(mockRoot.path());
    testComposer(mockRoot.path());
    testOptionalProjectPicker(unassigned.path());
    testCaptureLifetime(mockRoot.path());
    testLaunchers();
    testAntigravityIndex();
    testSourceAndTools(mockRoot.path());
    QThreadPool::globalInstance()->waitForDone();
    return 0;
}
