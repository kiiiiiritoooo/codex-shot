// SPDX-License-Identifier: GPL-3.0-or-later
#include "codexclient.h"
#include "antigravity.h"

#include <QDate>
#include <QDeadlineTimer>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QProcess>
#include <QProcessEnvironment>
#include <QSet>
#include <QTextBoundaryFinder>
#include <QUuid>
#include <algorithm>
#include <optional>
#include <sqlite3.h>

namespace snow_shot::codex {
namespace {
using Object = QJsonObject;
using Array = QJsonArray;
using namespace Qt::StringLiterals;

constexpr qsizetype maxImageBytes = 20 * 1024 * 1024;
constexpr qsizetype maxReplyBytes = 64 * 1024 * 1024;
constexpr auto imagePrefix = "data:image/png;base64,"_L1;

QProcessEnvironment environment(const QString& codexHome) {
    auto env = QProcessEnvironment::systemEnvironment();
    for (const auto& key : env.keys())
        if (key.startsWith(u"CODEX_"))
            env.remove(key);
    env.insert(QStringLiteral("CODEX_HOME"), codexHome);
    env.insert(QStringLiteral("PATH"),
               QDir::homePath() +
                   u"/.local/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin"_s);
    return env;
}

bool validId(const QString& id) {
    const QUuid uuid(id);
    return !uuid.isNull() && uuid.toString(QUuid::WithoutBraces) == id;
}

bool openInBackground(const QString& id) {
    QProcess opener;
    opener.setStandardOutputFile(QProcess::nullDevice());
    opener.setStandardErrorFile(QProcess::nullDevice());
    opener.start(QStringLiteral("/usr/bin/open"),
                 {QStringLiteral("-g"), QStringLiteral("codex://threads/wake/") + id});
    return opener.waitForFinished(6000) && opener.exitStatus() == QProcess::NormalExit &&
           opener.exitCode() == 0;
}

class Rpc {
  public:
    Rpc(const QString& program, const QString& home) {
        if (program.isEmpty() || !QFileInfo(program).isExecutable())
            throw Error::MissingCodex;
        process.setWorkingDirectory(QDir::homePath());
        process.setProcessEnvironment(environment(home));
        // Never print or persist model input, screenshots, or CLI diagnostics.
        process.setStandardErrorFile(QProcess::nullDevice());
        process.start(program, {QStringLiteral("app-server")});
        if (!process.waitForStarted(6000))
            throw Error::MissingCodex;
        call(QStringLiteral("initialize"),
             {{u"clientInfo"_s, Object{{u"name"_s, u"codex_shot"_s},
                                       {u"title"_s, u"Codex Shot"_s},
                                       {u"version"_s, u"1.0.0"_s}}},
              {u"capabilities"_s, Object{{u"experimentalApi"_s, true}}}});
        write({{u"method"_s, u"initialized"_s}, {u"params"_s, Object{}}});
    }
    ~Rpc() {
        process.closeWriteChannel();
        if (!process.waitForFinished(1200)) {
            process.kill();
            process.waitForFinished(1000);
        }
    }
    Object call(const QString& method, const Object& params, const QByteArray& image = {}) {
        const int id = ++sequence;
        write({{u"id"_s, id}, {u"method"_s, method}, {u"params"_s, params}}, image);
        QDeadlineTimer timer(20000);
        while (!timer.hasExpired()) {
            const auto message = QJsonDocument::fromJson(readLine(timer, image.size())).object();
            if (message.isEmpty())
                throw Error::Disconnected;
            if (message.contains(u"method")) {
                // The desktop owns execution and all permission requests.
                if (message.contains(u"id"))
                    write({{u"id"_s, message.value(u"id")},
                           {u"error"_s,
                            Object{{u"code"_s, -32601}, {u"message"_s, u"Unsupported"_s}}}});
                continue;
            }
            if (message.value(u"id").toInt(-1) != id)
                continue;
            if (message.contains(u"error") || !message.value(u"result").isObject())
                throw Error::Rejected;
            return message.value(u"result").toObject();
        }
        throw Error::Timeout;
    }

    // Process each page before requesting the next one. Chat previews and other
    // server metadata can be much larger than the rows shown in the picker.
    template <typename Visit> void list(const QString& method, Object params, Visit visit) {
        QSet<QString> seen;
        params.insert(u"limit"_s, 100);
        for (;;) {
            const auto result = call(method, params);
            if (!result.value(u"data").isArray())
                throw Error::Rejected;
            const auto page = result.value(u"data").toArray();
            for (const auto& row : page)
                visit(row.toObject());
            const auto cursor = result.value(u"nextCursor").toString();
            if (cursor.isEmpty())
                return;
            if (seen.contains(cursor))
                throw Error::Rejected;
            seen.insert(cursor);
            params.insert(u"cursor"_s, cursor);
        }
    }

  private:
    QByteArray readLine(const QDeadlineTimer& timer, qsizetype expected) {
        // Consume each pipe fragment once. Repeated canReadLine() scans of an
        // incomplete image receipt would repeatedly walk its entire prefix.
        QByteArray line;
        while (!timer.hasExpired()) {
            if (!process.bytesAvailable() &&
                !process.waitForReadyRead(static_cast<int>(timer.remainingTime())) &&
                !process.bytesAvailable())
                throw process.state() == QProcess::NotRunning ? Error::Disconnected
                                                              : Error::Timeout;
            const auto used = line.size();
            const auto count = std::min<qsizetype>(process.bytesAvailable(), maxReplyBytes - used);
            if (count <= 0)
                throw Error::Rejected;
            if (used == 0 && expected > 0)
                line.reserve(expected + 4096);
            line.resizeForOverwrite(used + count + 1);
            const auto n = process.readLine(line.data() + used, count + 1);
            if (n <= 0)
                throw Error::Disconnected;
            line.resize(used + n);
            if (line.endsWith('\n'))
                return line;
        }
        throw Error::Timeout;
    }

    void write(const Object& object, const QByteArray& image = {}) {
        const QByteArray line = QJsonDocument(object).toJson(QJsonDocument::Compact) + '\n';
        if (image.isEmpty()) {
            if (process.write(line) != line.size())
                throw Error::Disconnected;
            return;
        }
        // Qt escapes all user text. Standard base64 needs no JSON escaping,
        // so the pipe can share its byte array instead of making a second
        // full-size JSON document and a UTF-16 copy of the image.
        static constexpr QByteArrayView marker = R"("url":"data:image/png;base64,")";
        const auto pos = line.indexOf(marker);
        if (pos < 0 || line.indexOf(marker, pos + 1) >= 0)
            throw Error::Rejected;
        const auto split = pos + marker.size() - 1;
        if (process.write(line.constData(), split) != split ||
            process.write(image) != image.size() ||
            process.write(line.constData() + split, line.size() - split) != line.size() - split)
            throw Error::Disconnected;
    }
    QProcess process;
    int sequence = 0;
};

struct ProjectList {
    QList<Project> items{Project::noProject()};
    QSet<QString> ids{items.first().id};

    void add(Project item) {
        if (item.id.isEmpty() || ids.contains(item.id) || item.roots.isEmpty())
            return;
        item.name = item.name.trimmed();
        if (item.name.isEmpty())
            item.name = QFileInfo(item.roots.front()).fileName();
        ids.insert(item.id);
        items.append(std::move(item));
    }
};

void addRoot(Project& item, const QString& root) {
    if (QDir::isAbsolutePath(root))
        item.roots.append(QDir::cleanPath(root));
}

QList<Project> readProjects(Rpc& rpc) {
    ProjectList projects;
    rpc.list(u"project/list"_s, {{u"sortKey"_s, u"position"_s}}, [&](const Object& raw) {
        Project item{raw.value(u"id").toString(), raw.value(u"name").toString(), {}};
        const auto roots = raw.value(u"roots").toArray();
        for (const auto& value : roots)
            addRoot(item, value.toObject().value(u"path").toString());
        projects.add(std::move(item));
    });
    return projects.items;
}

// Display only. The server remains authoritative for account-scoped history,
// project validation and delivery. Never hold a SQLite connection across shots.
std::optional<QList<Project>> localProjectList(const QString& home) {
    const QDir dir(home);
    constexpr int schema = 5;
    const auto prefix = u"state_"_s;
    const auto suffix = u".sqlite"_s;
    const auto name = prefix + QString::number(schema) + suffix;
    if (!dir.exists(name))
        return std::nullopt;
    // An older database can be left behind after a Codex schema upgrade.
    for (const auto& entry : dir.entryList({prefix + u'*' + suffix}, QDir::Files, QDir::Unsorted)) {
        if (QStringView(entry).sliced(prefix.size()).chopped(suffix.size()).toInt() > schema)
            return std::nullopt;
    }
    sqlite3* raw = nullptr;
    const auto path = QFile::encodeName(dir.filePath(name));
    const auto status = sqlite3_open_v2(path.constData(), &raw,
                                        SQLITE_OPEN_READONLY | SQLITE_OPEN_NOMUTEX, nullptr);
    const std::unique_ptr<sqlite3, decltype(&sqlite3_close)> db(raw, sqlite3_close);
    if (status != SQLITE_OK)
        return std::nullopt;
    constexpr auto sql =
        "SELECT p.id,p.name,r.path FROM projects p JOIN project_roots r ON r.project_id=p.id "
        "ORDER BY p.position,p.id,r.position";
    sqlite3_stmt* cursor = nullptr;
    if (sqlite3_prepare_v2(db.get(), sql, -1, &cursor, nullptr) != SQLITE_OK)
        return std::nullopt;
    const std::unique_ptr<sqlite3_stmt, decltype(&sqlite3_finalize)> query(cursor,
                                                                           sqlite3_finalize);
    ProjectList projects;
    Project item;
    const auto text = [cursor](int column) {
        return QString::fromUtf8(
            reinterpret_cast<const char*>(sqlite3_column_text(cursor, column)));
    };
    int step;
    while ((step = sqlite3_step(cursor)) == SQLITE_ROW) {
        const auto id = text(0);
        if (item.id != id) {
            projects.add(std::move(item));
            item = {id, text(1), {}};
        }
        addRoot(item, text(2));
    }
    if (step != SQLITE_DONE)
        return std::nullopt;
    projects.add(std::move(item));
    return projects.items;
}

// Pre-project/list desktop conversations may have no projectId. Consult only the
// desktop's local assignment index. SQLite is opened read-only, with no migrations.
struct Assignments {
    QHash<QString, QString> projects;
    QSet<QString> projectless;
    QSet<QString> roots;
    QSet<QString> ambiguousRoots;
    bool reliable = true;
};

Assignments assignments(const QString& home, const QList<Project>& projects) {
    Assignments result;
    for (const auto& p : projects) {
        for (const auto& root : p.roots) {
            if (result.roots.contains(root))
                result.ambiguousRoots.insert(root);
            result.roots.insert(root);
        }
    }
    const auto file = QDir(home).filePath(QStringLiteral(".codex-global-state.sqlite"));
    if (!QFileInfo::exists(file))
        return result;
    result.reliable = false;
    sqlite3* raw = nullptr;
    const int status = sqlite3_open_v2(QFile::encodeName(file).constData(), &raw,
                                       SQLITE_OPEN_READONLY | SQLITE_OPEN_NOMUTEX, nullptr);
    std::unique_ptr<sqlite3, decltype(&sqlite3_close)> db(raw, sqlite3_close);
    if (status != SQLITE_OK)
        return result;
    sqlite3_busy_timeout(db.get(), 300);
    sqlite3_stmt* statement = nullptr;
    constexpr auto query =
        "SELECT key, value FROM settings WHERE scope='global' AND key IN "
        "('thread-project-assignments','app-server-project-id-by-legacy-project-id-by-host',"
        "'local-projects','projectless-thread-ids')";
    if (sqlite3_prepare_v2(db.get(), query, -1, &statement, nullptr) != SQLITE_OK)
        return result;
    std::unique_ptr<sqlite3_stmt, decltype(&sqlite3_finalize)> stmt(statement, sqlite3_finalize);
    Object index;
    int step = SQLITE_OK;
    while ((step = sqlite3_step(stmt.get())) == SQLITE_ROW) {
        const auto column = [&](int i) {
            const auto* bytes = static_cast<const char*>(sqlite3_column_blob(stmt.get(), i));
            return QByteArray(bytes, sqlite3_column_bytes(stmt.get(), i));
        };
        const auto key = QString::fromUtf8(column(0));
        const auto doc = QJsonDocument::fromJson(column(1));
        if (key == u"projectless-thread-ids") {
            if (!doc.isArray())
                return result;
            for (const auto& id : doc.array())
                result.projectless.insert(id.toString());
            continue;
        }
        if (!doc.isObject())
            return result;
        index.insert(key, doc.object());
    }
    if (step != SQLITE_DONE)
        return result;
    auto mapping = index.value(u"app-server-project-id-by-legacy-project-id-by-host")
                       .toObject()
                       .value(u"local:"_s + home)
                       .toObject();
    const auto local = index.value(u"local-projects").toObject();
    for (auto it = local.begin(); it != local.end(); ++it) {
        if (mapping.contains(it.key()))
            continue;
        QStringList paths;
        for (const auto& r : it.value().toObject().value(u"rootPaths").toArray())
            paths.append(QDir::cleanPath(r.toString()));
        const auto found =
            std::find_if(projects.cbegin(), projects.cend(), [&](const auto& candidate) {
                return candidate.roots == paths && !paths.isEmpty() &&
                       !result.ambiguousRoots.contains(paths.front());
            });
        if (found != projects.cend())
            mapping.insert(it.key(), found->id);
    }
    const auto byThread = index.value(u"thread-project-assignments").toObject();
    for (auto it = byThread.begin(); it != byThread.end(); ++it) {
        const auto assignment = it.value().toObject();
        const auto legacy = assignment.value(u"projectId").toString();
        // An unknown explicit assignment must never fall through to a cwd match.
        result.projects.insert(it.key(), assignment.value(u"projectKind").toString() == u"local"
                                             ? mapping.value(legacy).toString(legacy)
                                             : QString());
    }
    result.reliable = true;
    return result;
}

bool belongs(const Object& row, const Project& project, const Assignments& index) {
    const auto id = row.value(u"id").toString();
    if (!validId(id) || row.value(u"ephemeral").toBool() || row.value(u"archived").toBool() ||
        !row.value(u"parentThreadId").toString().isEmpty() ||
        !row.value(u"attachedToThreadId").toString().isEmpty() ||
        !row.value(u"canAcceptDirectInput").toBool(true))
        return false;
    const auto cwd = QDir::cleanPath(row.value(u"cwd").toString());
    if (project.isProjectless()) {
        // A null app-server projectId also occurs on older desktop projects.
        // Respect explicit moves out of a project, then exclude legacy roots
        // and their subdirectories when falling back to the working folder.
        if (!row.value(u"projectId").isNull() || !index.reliable || index.projects.contains(id) ||
            !QDir::isAbsolutePath(cwd))
            return false;
        if (index.projectless.contains(id))
            return true;
        return std::none_of(index.roots.cbegin(), index.roots.cend(), [&](const QString& root) {
            return cwd == root || cwd.startsWith(root + u'/');
        });
    }
    if (index.projectless.contains(id))
        return false;
    if (index.projects.contains(id) && index.projects.value(id) != project.id)
        return false;
    const auto server = row.value(u"projectId").toString();
    if (!server.isEmpty())
        return server == project.id;
    if (index.projects.contains(id))
        return true;
    return index.reliable && !index.ambiguousRoots.contains(cwd) && project.roots.contains(cwd);
}

QJsonValue projectId(const Project& project) {
    return project.isProjectless() ? QJsonValue(QJsonValue::Null) : QJsonValue(project.id);
}

Object threadFilter() {
    return {{u"archived"_s, false},
            {u"sortKey"_s, u"updated_at"_s},
            {u"useStateDbOnly"_s, true},
            {u"currentAccountOnly"_s, true}};
}

QList<Conversation> readThreads(Rpc& rpc, const Project& project, const Assignments& index) {
    QList<Conversation> threads;
    QSet<QString> seen;
    const auto add = [&](const Object& filter) {
        rpc.list(u"thread/list"_s, filter, [&](const Object& row) {
            const auto id = row.value(u"id").toString();
            if (seen.contains(id) || !belongs(row, project, index))
                return;
            seen.insert(id);
            auto title = row.value(u"name").toString().simplified();
            if (title.isEmpty())
                title = row.value(u"preview").toString().simplified();
            if (title.isEmpty())
                title = id.left(10);
            threads.append({id, title.left(240), row.value(u"cwd").toString(),
                            row.value(u"updatedAt").toInteger()});
        });
    };
    auto filter = threadFilter();
    // Omitting projectId asks for every project. JSON null asks for unassigned threads.
    filter.insert(u"projectId"_s, projectId(project));
    add(filter);
    if (!project.isProjectless()) {
        filter = threadFilter();
        filter.insert(u"cwd"_s, Array::fromStringList(project.roots));
        add(filter);
        // Explicit desktop assignments can include worktrees outside a project's roots.
        Array ids;
        const auto flush = [&] {
            if (!ids.isEmpty()) {
                auto extra = threadFilter();
                extra.insert(u"includedThreadIds"_s, ids);
                add(extra);
                ids = Array{};
            }
        };
        for (auto it = index.projects.cbegin(); it != index.projects.cend(); ++it) {
            if (it.value() == project.id && !seen.contains(it.key()) && validId(it.key()))
                ids.append(it.key());
            if (ids.size() >= 80)
                flush();
        }
        flush();
    }
    std::sort(threads.begin(), threads.end(), [](const Conversation& a, const Conversation& b) {
        return a.updated == b.updated ? a.id > b.id : a.updated > b.updated;
    });
    return threads;
}

void checkProject(const QList<Project>& all, const Project& chosen) {
    if (!all.contains(chosen) ||
        (!chosen.isProjectless() &&
         (chosen.roots.isEmpty() || !QFileInfo(chosen.roots.front()).isDir())))
        throw Error::ProjectChanged;
}

void checkExisting(Rpc& rpc, const Project& project, const Conversation& thread,
                   const Assignments& index) {
    if (!validId(thread.id))
        throw Error::ConversationChanged;
    auto params = threadFilter();
    params.insert(u"includedThreadIds"_s, Array{thread.id});
    bool found = false;
    rpc.list(u"thread/list"_s, params, [&](const Object& row) {
        if (found || row.value(u"id").toString() != thread.id ||
            row.value(u"cwd").toString() != thread.cwd || !belongs(row, project, index))
            throw Error::ConversationChanged;
        found = true;
    });
    if (!found)
        throw Error::ConversationChanged;
}

QString titleFor(const QString& prompt) {
    const auto title = prompt.simplified();
    if (title.size() <= 48)
        return title;
    QTextBoundaryFinder finder(QTextBoundaryFinder::Grapheme, title);
    finder.setPosition(48);
    const auto end = finder.isAtBoundary() ? 48 : finder.toPreviousBoundary();
    return title.left(std::max<qsizetype>(0, end)) + QChar(0x2026);
}

QString newWorkingDirectory(Rpc& creator, const Project& project) {
    if (!project.isProjectless())
        return project.roots.front();

    // Follow the desktop workspace convention, without registering a project
    // or using the previous project's folder as the new thread's working area.
    const auto configured = creator.call(u"configRequirements/read"_s, {})
                                .value(u"requirements")
                                .toObject()
                                .value(u"application")
                                .toObject()
                                .value(u"storage")
                                .toObject()
                                .value(u"projectlessWorkspaceRoot");
    const auto root = configured.isNull() || configured.isUndefined()
                          ? QDir::home().filePath(u"Documents/Codex"_s)
                          : configured.toString();
    if (!QDir::isAbsolutePath(root))
        throw Error::WorkspaceUnavailable;
    const QDir day(QDir(root).filePath(QDate::currentDate().toString(Qt::ISODate)));
    const auto name = u"codex-shot-"_s + QUuid::createUuid().toString(QUuid::Id128).left(12);
    if (!day.mkpath(u"."_s) ||
        !day.mkdir(name, QFileDevice::ReadOwner | QFileDevice::WriteOwner | QFileDevice::ExeOwner))
        throw Error::WorkspaceUnavailable;
    return QDir::cleanPath(day.filePath(name));
}

void checkCreated(const Object& row, const Project& project, const QString& id,
                  const QString& cwd) {
    if (!validId(id) || row.value(u"id").toString() != id ||
        row.value(u"projectId") != projectId(project) ||
        QDir::cleanPath(row.value(u"cwd").toString()) != cwd)
        throw Error::ConversationChanged;
}

QString createThread(Rpc& creator, const Project& project, const QString& text,
                     const QString& cwd) {
    const auto row = creator
                         .call(u"thread/start"_s, {{u"cwd"_s, cwd},
                                                   {u"projectId"_s, projectId(project)},
                                                   {u"threadSource"_s, u"user"_s},
                                                   {u"ephemeral"_s, false}})
                         .value(u"thread")
                         .toObject();
    const auto id = row.value(u"id").toString();
    checkCreated(row, project, id, cwd);
    // A new session is lazy. Giving it a title materializes its history before
    // the owner exits. An enqueue on that same server would start a local turn
    // and interrupt it as soon as that short-lived worker disconnects.
    creator.call(u"thread/name/set"_s, {{u"threadId"_s, id}, {u"name"_s, titleFor(text)}});
    creator.call(u"thread/unsubscribe"_s, {{u"threadId"_s, id}});
    return id;
}
} // namespace

bool Dispatch::cancel() {
    State expected = State::Pending;
    return state.compare_exchange_strong(expected, State::Cancelled);
}
bool Dispatch::beginDelivery() {
    State expected = State::Pending;
    return state.compare_exchange_strong(expected, State::Delivering);
}
bool Dispatch::cancelled() const {
    return state.load() == State::Cancelled;
}

Client::Client(const Installation& target)
    : program(target.tool == Tool::Codex ? target.executable : target.bundle),
      home(target.tool == Tool::Codex
               ? qEnvironmentVariable("CODEX_HOME", QDir::home().filePath(QStringLiteral(".codex")))
               : QDir::home().filePath(QStringLiteral(".gemini"))),
      wakeDesktop([app = target.bundle](const QString& threadId) {
          return prepareDesktop(Tool::Codex, app) && openInBackground(threadId);
      }),
      tool(target.tool) {
#ifdef CODEX_SHOT_FIXTURE_MOCK
    program = QString::fromUtf8(CODEX_SHOT_FIXTURE_MOCK);
    wakeDesktop = [](const QString&) { return true; };
    tool = Tool::Codex;
#endif
}
Client::Client(QString executablePath, QString codexHome, Wake wake)
    : program(std::move(executablePath)), home(QDir::cleanPath(codexHome)),
      wakeDesktop(std::move(wake)) {}

Client::Projects Client::projects(ProjectLookup lookup) const {
    if (tool == Tool::Antigravity)
        return antigravity::projects(home);
    if (program.isEmpty() || !QFileInfo(program).isExecutable())
        return {{}, Error::MissingCodex};
    if (lookup == ProjectLookup::PreferLocal) {
        if (auto local = localProjectList(home))
            return {std::move(*local)};
    }
    try {
        Rpc rpc(program, home);
        return {readProjects(rpc)};
    } catch (Error e) {
        return {{}, e};
    }
}

Client::Conversations Client::conversations(const Project& project) const {
    if (tool == Tool::Antigravity)
        return antigravity::conversations(home, project);
    try {
        Rpc rpc(program, home);
        const auto all = readProjects(rpc);
        checkProject(all, project);
        return {readThreads(rpc, project, assignments(home, all))};
    } catch (Error e) {
        return {{}, e};
    }
}

bool Client::wake(const QString& threadId) const {
    return validId(threadId) && wakeDesktop && wakeDesktop(threadId);
}

Client::Delivery Client::send(const Submission& job, Dispatch& dispatch) const {
    Receipt result;
    bool uncertain = false;
    try {
        if (dispatch.cancelled())
            throw Error::Cancelled;
        if (job.prompt.trimmed().isEmpty() || !job.png.startsWith("\x89PNG\r\n\x1a\n"))
            throw Error::InvalidInput;
        if (job.png.size() > maxImageBytes)
            throw Error::TooLarge;
        if (tool == Tool::Antigravity)
            return antigravity::send(program, home, job, dispatch);
        const auto& project = job.project;
        const bool create = job.conversation.id.isEmpty();
        QString cwd;
        if (create) {
            Rpc creator(program, home);
            checkProject(readProjects(creator), project);
            if (dispatch.cancelled())
                throw Error::Cancelled;
            cwd = newWorkingDirectory(creator, project);
            result.threadId = createThread(creator, project, job.prompt, cwd);
        } else {
            result.threadId = job.conversation.id;
        }
        Rpc sender(program, home);
        const auto all = readProjects(sender);
        checkProject(all, project);
        if (create) {
            const auto saved = sender
                                   .call(u"thread/read"_s, {{u"threadId"_s, result.threadId},
                                                            {u"includeTurns"_s, false}})
                                   .value(u"thread")
                                   .toObject();
            checkCreated(saved, project, result.threadId, cwd);
        } else {
            checkExisting(sender, project, job.conversation, assignments(home, all));
        }
        const auto encoded = job.png.toBase64();
        if (encoded.isEmpty())
            throw Error::TooLarge;
        const Array input{Object{{u"type"_s, u"text"_s}, {u"text"_s, job.prompt}},
                          Object{{u"type"_s, u"image"_s}, {u"url"_s, imagePrefix}}};
        result.messageId = QUuid::createUuid().toString(QUuid::WithoutBraces);
        if (!dispatch.beginDelivery())
            throw Error::Cancelled;
        uncertain = true;
        const auto ack = sender
                             .call(u"thread/queue/add"_s,
                                   {{u"threadId"_s, result.threadId},
                                    {u"clientUserMessageId"_s, result.messageId},
                                    {u"input"_s, input}},
                                   encoded)
                             .value(u"queuedSubmission")
                             .toObject();
        // The server may expand optional metadata, for example text_elements.
        // Require the original text and PNG in order, including their exact bytes.
        const auto returned = ack.value(u"input").toArray();
        const auto url = returned.at(1).toObject().value(u"url");
        const auto view = url.toStringView();
        if (ack.value(u"clientUserMessageId").toString() != result.messageId ||
            ack.value(u"id").toString().isEmpty() || returned.size() != 2 ||
            returned.at(0).toObject().value(u"type").toString() != u"text" ||
            returned.at(0).toObject().value(u"text").toString() != job.prompt ||
            returned.at(1).toObject().value(u"type").toString() != u"image" ||
            view.size() != imagePrefix.size() + encoded.size() ||
            view.first(imagePrefix.size()) != imagePrefix ||
            view.sliced(imagePrefix.size()) != QLatin1StringView(encoded))
            throw Error::ReceiptUnknown;
        result.queued = true;
        uncertain = false;
        if (!wake(result.threadId))
            throw Error::WakeFailed;
        return {result};
    } catch (Error e) {
        return {result, uncertain && e != Error::Rejected ? Error::ReceiptUnknown : e};
    }
}
} // namespace snow_shot::codex
