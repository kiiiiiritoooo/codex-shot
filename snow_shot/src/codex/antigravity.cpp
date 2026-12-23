// SPDX-License-Identifier: GPL-3.0-or-later
#include "antigravity.h"
#include <QDir>
#include <QFile>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QUrl>
#include <QUuid>
#include <sqlite3.h>
#include <sys/stat.h>
#include <algorithm>

namespace snow_shot::codex::antigravity {
namespace {
using namespace Qt::StringLiterals;

// Idle Antigravity closes and checkpoints its WAL. macOS SQLite can reject
// an ordinary read-only connection when no -wal/-shm pair is left on disk.
// Only use immutable mode on that fully checkpointed file. If a writer
// reappears during the query, discard the result instead of routing on it.
bool checkpointed(const QString& path, struct stat& info) {
    if (QFileInfo::exists(path + u"-wal"_s) || QFileInfo::exists(path + u"-shm"_s) ||
        QFileInfo::exists(path + u"-journal"_s) ||
        stat(QFile::encodeName(path).constData(), &info) != 0 || !S_ISREG(info.st_mode))
        return false;
    QFile db(path);
    return db.open(QIODevice::ReadOnly) && db.seek(18) && db.read(2) == QByteArray(2, '\x02');
}
bool unchanged(const QString& path, const struct stat& before) {
    struct stat after{};
    return checkpointed(path, after) && before.st_dev == after.st_dev &&
           before.st_ino == after.st_ino && before.st_size == after.st_size &&
           before.st_mtimespec.tv_sec == after.st_mtimespec.tv_sec &&
           before.st_mtimespec.tv_nsec == after.st_mtimespec.tv_nsec &&
           before.st_ctimespec.tv_sec == after.st_ctimespec.tv_sec &&
           before.st_ctimespec.tv_nsec == after.st_ctimespec.tv_nsec;
}

QStringList directories(const QJsonValue& value) {
    QStringList roots;
    if (value.isObject()) {
        const auto obj = value.toObject();
        for (const auto& v : obj)
            roots += directories(v);
    } else if (value.isArray()) {
        for (const auto& v : value.toArray())
            roots += directories(v);
    } else if (value.isString()) {
        const auto path = value.toString();
        if (path.startsWith(u"file:///"))
            roots += QUrl(path).toLocalFile();
        else if (QDir::isAbsolutePath(path))
            roots += path;
    }
    roots.removeDuplicates();
    return roots;
}
bool containsProject(const QString& root, const Project& project) {
    const auto all = projects(root).value;
    return all.contains(project) && std::count_if(all.cbegin(), all.cend(), [&](const Project& p) {
                                        return projectLabel(p) == projectLabel(project);
                                    }) == 1;
}
} // namespace

QString projectLabel(const Project& project) {
    return project.isProjectless() ? QStringLiteral("No Project") : project.name;
}

Client::Projects projects(const QString& root) {
    QList<Project> result{Project::noProject()};
    const QDir dir(root + u"/config/projects"_s);
    for (const auto& path :
         dir.entryInfoList({u"*.json"_s}, QDir::Files | QDir::NoSymLinks, QDir::Name)) {
        QFile file(path.absoluteFilePath());
        if (file.size() > 2 * 1024 * 1024 || !file.open(QIODevice::ReadOnly))
            continue;
        const auto obj = QJsonDocument::fromJson(file.readAll()).object();
        const auto id = obj.value(u"id").toString();
        const auto name = obj.value(u"name").toString().trimmed();
        if (id.isEmpty() || id != path.completeBaseName() || id == Project::noProject().id ||
            name.isEmpty() || obj.contains(u"sidecar") || obj.value(u"archived").toBool() ||
            obj.value(u"deleted").toBool())
            continue;
        result.append({id, name, directories(obj.value(u"projectResources"))});
    }
    std::sort(result.begin() + 1, result.end(), [](const Project& a, const Project& b) {
        return QString::localeAwareCompare(a.name, b.name) < 0;
    });
    return {result};
}

Client::Conversations conversations(const QString& root, const Project& project) {
    if (!containsProject(root, project))
        return {{}, Error::ProjectChanged};
    // Only read routing metadata for top-level desktop conversations. The archive
    // flag is stored separately from the summaries. Never select message bodies.
    const QString file = root + u"/antigravity/conversation_summaries.db"_s;
    if (!QFileInfo::exists(file))
        return {};
    sqlite3* handle = nullptr;
    struct stat info{};
    const bool idle = checkpointed(file, info);
    auto url = QUrl::fromLocalFile(file);
    if (idle)
        url.setQuery(u"immutable=1"_s);
    const auto opened = sqlite3_open_v2(url.toEncoded().constData(), &handle,
                                        SQLITE_OPEN_READONLY | SQLITE_OPEN_URI, nullptr);
    const std::unique_ptr<sqlite3, decltype(&sqlite3_close)> db(handle, sqlite3_close);
    if (opened != SQLITE_OK)
        return {{}, Error::Disconnected};
    sqlite3_busy_timeout(db.get(), 300);
    sqlite3_stmt* statement = nullptr;
    QByteArray sql = "SELECT conversation_id, title, CAST(strftime('%s', "
                     "substr(last_modified_time,1,19)) AS INTEGER) "
                     "FROM conversation_summaries WHERE project_id=?1 "
                     "AND COALESCE(parent_conversation_id,'')='' AND COALESCE(nesting_depth,0)=0 "
                     "AND COALESCE(not_fully_idle,0)=0 AND COALESCE(killed,0)=0 "
                     "AND status='CASCADE_RUN_STATUS_IDLE' AND app_data_dir='antigravity' "
                     "AND length(trim(title))>0 ";
    // The desktop app creates its local search index lazily. Opening an old
    // conversation additionally requires a matching link in the desktop UI.
    sqlite3_stmt* archiveColumns = nullptr;
    const auto archives = sqlite3_prepare_v2(
        handle, "SELECT conversation_id, archived FROM conversations_fts LIMIT 0", -1,
        &archiveColumns, nullptr);
    sqlite3_finalize(archiveColumns);
    if (archives == SQLITE_OK)
        sql += "AND conversation_id NOT IN (SELECT conversation_id FROM conversations_fts "
               "WHERE archived<>0 AND conversation_id IS NOT NULL) ";
    sql += "ORDER BY last_modified_time DESC LIMIT 500";
    if (sqlite3_prepare_v2(handle, sql.constData(), -1, &statement, nullptr) != SQLITE_OK)
        return {{}, Error::Disconnected};
    const std::unique_ptr<sqlite3_stmt, decltype(&sqlite3_finalize)> query(statement,
                                                                           sqlite3_finalize);
    sqlite3_bind_text(statement, 1, project.id.toUtf8().constData(), -1, SQLITE_TRANSIENT);
    QList<Conversation> result;
    int rc = 0;
    while ((rc = sqlite3_step(statement)) == SQLITE_ROW) {
        const auto text = [&](int index) {
            return QString::fromUtf8(
                reinterpret_cast<const char*>(sqlite3_column_text(statement, index)));
        };
        const auto id = text(0);
        const auto title = text(1).simplified();
        if (!title.isEmpty() && !QUuid(id).isNull() &&
            QUuid(id).toString(QUuid::WithoutBraces) == id)
            result.append({id, title, {}, sqlite3_column_int64(statement, 2)});
    }
    return rc == SQLITE_DONE && (!idle || unchanged(file, info))
               ? Client::Conversations{result}
               : Client::Conversations{{}, Error::Disconnected};
}

Error validate(const QString& root, const Submission& job) {
    if (!containsProject(root, job.project))
        return Error::ProjectChanged;
    if (job.conversation.id.isEmpty())
        return Error::None;
    const auto history = conversations(root, job.project);
    if (!history.ok())
        return history.error;
    for (const auto& c : history.value)
        if (c.id == job.conversation.id)
            return Error::None;
    return Error::ConversationChanged;
}
} // namespace snow_shot::codex::antigravity
