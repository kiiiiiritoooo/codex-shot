// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once

#include <QList>
#include <QRect>
#include <QString>
#include <QStringList>

namespace snow_shot::codex {

enum class Tool { Codex, Antigravity };

struct Installation {
    Tool tool;
    QString bundle;
    QString executable;
    bool operator==(const Installation&) const = default;
};

struct SourceApp {
    QString name;
    QString bundleId;
    bool operator==(const SourceApp&) const = default;
};

struct SourceWindow {
    QRect bounds;
    SourceApp app;
};

struct SourceSnapshot {
    QList<SourceWindow> windows; // Front to back, in global logical screen coordinates.
    SourceApp front;
    [[nodiscard]] QList<SourceApp> choices() const;
    [[nodiscard]] SourceApp under(const QRect& selection) const;
};

[[nodiscard]] QList<Installation> discoverTools();
[[nodiscard]] SourceSnapshot snapshotApplications();
// Only during an explicit delivery, on the worker thread.
[[nodiscard]] QStringList launchArguments(Tool tool, const QString& app, const QString& launcher);
[[nodiscard]] bool prepareDesktop(Tool tool, const QString& app);
[[nodiscard]] QString toolName(Tool tool);
[[nodiscard]] QString projectKey(Tool tool);
[[nodiscard]] Tool preferredTool();
[[nodiscard]] Tool chooseTool(const QList<Installation>& installed, Tool preference);
void setPreferredTool(Tool tool);
[[nodiscard]] bool shareSource();
void setShareSource(bool enabled);
[[nodiscard]] QString withSource(const QString& prompt, const SourceApp& source);
} // namespace snow_shot::codex
