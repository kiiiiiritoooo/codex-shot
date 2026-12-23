// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once
#include "shotcontext.h"

#include <QByteArray>
#include <QList>
#include <QStringList>
#include <atomic>
#include <functional>
#include <memory>

namespace snow_shot::codex {

struct Project {
    QString id;
    QString name;
    QStringList roots;
    // A blank Project means the client has not loaded a destination. Keep the
    // explicit choice distinct, including in per-tool preferences. Only the
    // Antigravity API uses this id on the wire.
    [[nodiscard]] static Project noProject() {
        return {QStringLiteral("outside-of-project"), {}, {}};
    }
    [[nodiscard]] bool isProjectless() const {
        return id == noProject().id;
    }
    bool operator==(const Project&) const = default;
};

struct Conversation {
    QString id;
    QString title;
    QString cwd;
    qint64 updated = 0;
};

enum class Error {
    None,
    MissingCodex,
    MissingTool,
    Accessibility,
    ProjectUnavailable,
    DraftPresent,
    DesktopUnavailable,
    ClipboardUnavailable,
    DraftStaged,
    Disconnected,
    Timeout,
    Rejected,
    WorkspaceUnavailable,
    ProjectChanged,
    ConversationChanged,
    InvalidInput,
    TooLarge,
    Cancelled,
    ReceiptUnknown,
    WakeFailed
};

template <typename T> struct Result {
    T value{};
    Error error = Error::None;
    [[nodiscard]] bool ok() const {
        return error == Error::None;
    }
};

struct Submission {
    Project project;
    Conversation conversation; // Empty id means an explicit new conversation.
    QString prompt;
    QByteArray png;
};

struct Receipt {
    QString threadId;
    QString messageId;
    bool queued = false;
};

// The worker may only cross the delivery boundary once. Cancelling the editor
// before this point must not deliver an image in a subsequent capture.
class Dispatch {
  public:
    bool cancel();
    bool beginDelivery();
    [[nodiscard]] bool cancelled() const;

  private:
    enum class State { Pending, Cancelled, Delivering };
    std::atomic<State> state{State::Pending};
};

class Client {
  public:
    enum class ProjectLookup { PreferLocal, Refresh };
    using Wake = std::function<bool(const QString&)>;
    using Projects = Result<QList<Project>>;
    using Conversations = Result<QList<Conversation>>;
    using Delivery = Result<Receipt>;

    explicit Client(const Installation& target);
    Client(QString executable, QString codexHome, Wake wakeDesktop);
    // Blocking operations for background threads only. Each request owns its
    // transport. No app-server worker or local network listener stays running.
    [[nodiscard]] Projects projects(ProjectLookup lookup = ProjectLookup::PreferLocal) const;
    [[nodiscard]] Conversations conversations(const Project& project) const;
    [[nodiscard]] Delivery send(const Submission& job, Dispatch& dispatch) const;
    [[nodiscard]] bool wake(const QString& threadId) const;

  private:
    QString program;
    QString home;
    Wake wakeDesktop;
    Tool tool = Tool::Codex;
};

} // namespace snow_shot::codex
