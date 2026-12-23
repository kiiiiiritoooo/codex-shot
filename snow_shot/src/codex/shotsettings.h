// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once
#include "shotcontext.h"
#include <QScrollArea>
#include <functional>

class QLabel;
class QPushButton;
class QCheckBox;
class ShotSettingsPage final : public QScrollArea {
    Q_OBJECT
  public:
    using Detection = std::function<QList<snow_shot::codex::Installation>()>;
    explicit ShotSettingsPage(QString shortcut, bool about, QWidget* parent = nullptr,
                              Detection detect = snow_shot::codex::discoverTools);
    void setShortcut(const QString& shortcut);

  signals:
    void captureRequested();
    void permissionsRequested();
    void shortcutsRequested();

  protected:
    void changeEvent(QEvent* event) override;
    void showEvent(QShowEvent* event) override;

  private:
    void renderLabels();
    void rescan();
    void theme();
    QString m_shortcut;
    bool m_about;
    Detection m_detect;
    QList<snow_shot::codex::Installation> m_apps;
    QWidget* m_body = nullptr;
    QLabel* m_heading = nullptr;
    QLabel* m_hint = nullptr;
    QLabel* m_context = nullptr;
    QLabel* m_privacy = nullptr;
    QPushButton* m_primary = nullptr;
    QPushButton* m_rescan = nullptr;
    QPushButton* m_permissions = nullptr;
    QPushButton* m_keys = nullptr;
    QCheckBox* m_share = nullptr;
    class ToolTile* m_codex = nullptr;
    class ToolTile* m_antigravity = nullptr;
};
