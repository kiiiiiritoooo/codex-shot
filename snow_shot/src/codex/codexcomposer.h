// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once

#include "codexclient.h"
#include <QElapsedTimer>
#include <QWidget>
#include <optional>

class QAbstractButton;
class QPlainTextEdit;
class QLineEdit;
class QListWidget;
class QLabel;

class CodexShotComposer final : public QWidget {
    Q_OBJECT
  public:
    using Export = std::function<void(std::function<void(QByteArray)>)>;
    using Client = snow_shot::codex::Client;
    using Installation = snow_shot::codex::Installation;
    using Tool = snow_shot::codex::Tool;
    using SourceApp = snow_shot::codex::SourceApp;
    using Detect = std::function<QList<Installation>()>;
    explicit CodexShotComposer(Export exportImage, std::optional<Client> client = {},
                               Detect detect = {});
    ~CodexShotComposer() override;

    // The window stack belongs to the frozen screen at the start of this capture.
    void present(const QRect& selection, const QRect& toolbar, const QRect& screen, bool above,
                 const snow_shot::codex::SourceSnapshot& sources = {});
    void endCapture();
    [[nodiscard]] Tool target() const {
        return m_target;
    }
    [[nodiscard]] static QRect placement(QSize size, QRect screen, QRect toolbar, QRect selection,
                                         bool above);
    [[nodiscard]] bool editing() const;

  signals:
    void cancelRequested();
    void delivered(const QString& threadId, const QString& project);

  protected:
    bool eventFilter(QObject* watched, QEvent* event) override;
    void paintEvent(QPaintEvent* event) override;
    void changeEvent(QEvent* event) override;

  private:
    using Project = snow_shot::codex::Project;
    using Conversation = snow_shot::codex::Conversation;
    using Error = snow_shot::codex::Error;
    enum class Picker { None, ProjectList, Conversations, Tools, Sources };

    void switchTool(Tool tool);
    void detectTools();
    void loadProjects();
    void loadThreads();
    void openPicker(Picker picker);
    void populate();
    void choose(int row);
    void focusInput();
    void toggleCollapsed();
    void refresh();
    void reflow();
    void submit();
    void handleReceipt(const Client::Delivery& result);
    void notifyAccepted(const QString& threadId);
    void recover();
    void updateTheme();
    void retranslate();
    [[nodiscard]] QString message(Error error) const;

    std::optional<Client> m_client;
    std::optional<Client> m_testingClient;
    Detect m_detect;
    QList<Installation> m_tools;
    Tool m_target = Tool::Codex;
    snow_shot::codex::SourceSnapshot m_snapshot;
    SourceApp m_source;
    QList<SourceApp> m_sources;
    bool m_manualSource = false;
    Export m_export;
    QPlainTextEdit* m_prompt = nullptr;
    QLineEdit* m_search = nullptr;
    QListWidget* m_list = nullptr;
    QLabel* m_status = nullptr;
    QAbstractButton* m_projectButton = nullptr;
    QAbstractButton* m_toolButton = nullptr;
    QAbstractButton* m_sourceButton = nullptr;
    QAbstractButton* m_threadButton = nullptr;
    QAbstractButton* m_send = nullptr;
    QAbstractButton* m_collapse = nullptr;
    QAbstractButton* m_retry = nullptr;
    QAbstractButton* m_expand = nullptr;
    QList<Project> m_projects;
    QList<Conversation> m_threads;
    Project m_project;
    Conversation m_conversation;
    snow_shot::codex::Receipt m_receipt;
    std::shared_ptr<snow_shot::codex::Dispatch> m_dispatch;
    QRect m_screen;
    QRect m_toolbar;
    QRect m_selection;
    QElapsedTimer m_commit;
    quint64 m_epoch = 0;
    quint64 m_load = 0;
    Error m_error = Error::None;
    Picker m_picker = Picker::None;
    bool m_started = false;
    bool m_above = false;
    bool m_preedit = false;
    bool m_busy = false;
    bool m_loadingProjects = false;
    bool m_loadingThreads = false;
    bool m_collapsed = false;
    bool m_accepted = false;
};
