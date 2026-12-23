// SPDX-License-Identifier: GPL-3.0-or-later
#include "shotcontext.h"
#include <QCoreApplication>
#include <QRegion>
#include <QSet>
#include <QSettings>

namespace snow_shot::codex {
namespace {
using namespace Qt::StringLiterals;

QString keyOf(const SourceApp& app) {
    return app.bundleId.isEmpty() ? app.name : app.bundleId;
}
QString singleLine(QString value) {
    value = value.simplified().left(100);
    value.removeIf([](QChar c) {
        return c.category() == QChar::Other_Control || c.category() == QChar::Other_Format;
    });
    return value.trimmed();
}
} // namespace

QList<SourceApp> SourceSnapshot::choices() const {
    QList<SourceApp> apps;
    QSet<QString> seen;
    const auto add = [&](const SourceApp& app) {
        if (app.name.isEmpty())
            return;
        const auto key = keyOf(app);
        if (seen.contains(key))
            return;
        seen.insert(key);
        apps.append(app);
    };
    add(front);
    for (const auto& window : windows)
        add(window.app);
    return apps;
}

SourceApp SourceSnapshot::under(const QRect& selection) const {
    if (selection.isEmpty())
        return {};
    // Subtract obscured pixels so a large window behind a chat doesn't win.
    QRegion remaining(selection);
    QHash<QString, qint64> area;
    SourceApp best;
    qint64 most = 0;
    for (const auto& window : windows) {
        if (remaining.isEmpty())
            break;
        if (window.app.name.isEmpty() || !window.bounds.intersects(selection))
            continue;
        const QRegion visible = remaining.intersected(window.bounds);
        if (visible.isEmpty())
            continue;
        remaining -= window.bounds;
        auto& total = area[keyOf(window.app)];
        for (const QRect& rect : visible)
            total += qint64(rect.width()) * rect.height();
        if (total > most || (total == most && keyOf(window.app) == keyOf(front))) {
            best = window.app;
            most = total;
        }
    }
    return windows.isEmpty() ? front : best;
}

QStringList launchArguments(Tool tool, const QString& app, const QString& launcher) {
    if (!launcher.isEmpty()) {
        QStringList args{u"-g"_s, launcher};
        if (tool == Tool::Antigravity)
            args << u"--args"_s << u"--background"_s;
        return args;
    }
    // Without a dedicated launcher the Codex wake URL starts its own desktop.
    return tool == Tool::Codex ? QStringList{} : QStringList{u"-g"_s, app};
}

QString toolName(Tool tool) {
    return tool == Tool::Antigravity ? QStringLiteral("Antigravity") : QStringLiteral("Codex");
}
QString projectKey(Tool tool) {
    return tool == Tool::Antigravity ? u"codexShot/antigravityProject"_s : u"codexShot/project"_s;
}
Tool preferredTool() {
    return QSettings().value(u"codexShot/defaultAI"_s).toString() == u"antigravity"
               ? Tool::Antigravity
               : Tool::Codex;
}
Tool chooseTool(const QList<Installation>& installed, Tool preference) {
    if (installed.isEmpty())
        return preference;
    for (const auto& it : installed)
        if (it.tool == preference)
            return preference;
    return installed.first().tool;
}
void setPreferredTool(Tool tool) {
    QSettings().setValue(u"codexShot/defaultAI"_s,
                         tool == Tool::Antigravity ? u"antigravity"_s : u"codex"_s);
}
bool shareSource() {
    return QSettings().value(u"codexShot/shareApp"_s, true).toBool();
}
void setShareSource(bool enabled) {
    QSettings().setValue(u"codexShot/shareApp"_s, enabled);
}
QString withSource(const QString& prompt, const SourceApp& source) {
    const auto name = singleLine(source.name);
    if (name.isEmpty() || prompt.trimmed().isEmpty())
        return prompt;
    const auto bundle = singleLine(source.bundleId);
    const auto label = bundle.isEmpty() ? name : name + u" ("_s + bundle + u')';
    return prompt + u"\n\n"_s +
           QCoreApplication::translate("CodexShotComposer", "Screenshot source: %1").arg(label);
}
} // namespace snow_shot::codex
