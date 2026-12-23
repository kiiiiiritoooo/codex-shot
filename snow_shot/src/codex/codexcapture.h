// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once
#include "shotcontext.h"

#include <QObject>
#include <QPointer>
#include <QRect>
#include <functional>
#include <memory>

class CodexShotComposer;
class ScreenshotController;
class ScreenshotToolbarPresenter;
class ScreenshotToolbarWindow;
class QPushButton;

class CodexShotCapture final : public QObject {
  public:
    CodexShotCapture(ScreenshotController& controller, ScreenshotToolbarPresenter& presenter,
                     std::function<void()> finish);
    ~CodexShotCapture() override;
    void prepare(bool historical);
    void releaseIdleResources();

  protected:
    bool eventFilter(QObject* watched, QEvent* event) override;

  private:
    void track(ScreenshotToolbarWindow* toolbar, const QRect& selection, const QRect& display);
    void synchronize();
    void acknowledge(const QString& id, const QString& project);
    void endCapture();
    ScreenshotController& m_controller;
    std::function<void()> m_finish;
    QPointer<ScreenshotToolbarWindow> m_toolbar;
    std::unique_ptr<CodexShotComposer> m_composer;
    std::unique_ptr<QPushButton> m_receipt;
    QRect m_selection;
    QRect m_display;
    snow_shot::codex::SourceSnapshot m_snapshot;
    bool m_pending = false;
};
