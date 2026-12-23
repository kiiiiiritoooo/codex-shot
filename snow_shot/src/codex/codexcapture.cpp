// SPDX-License-Identifier: GPL-3.0-or-later
#include "codexcapture.h"
#include "antigravity.h"
#include "codexcomposer.h"

#include "snow_shot/platform/screenshotnative.h"
#include "snow_shot/presentation/screenshotcontroller.h"
#include "snow_shot/presentation/screenshotexportartifact.h"
#include "snow_shot/presentation/screenshottoolbarpresenter.h"
#include "snow_shot/presentation/screenshottoolbarwindow.h"
#include <QApplication>
#include <QDesktopServices>
#include <QEvent>
#include <QPushButton>
#include <QScreen>
#include <QTimer>
#include <QUrl>

CodexShotCapture::CodexShotCapture(ScreenshotController& controller,
                                   ScreenshotToolbarPresenter& presenter,
                                   std::function<void()> finish)
    : m_controller(controller), m_finish(std::move(finish)) {
    const QPointer<CodexShotCapture> guard(this);
    presenter.placementObserver = [guard](ScreenshotToolbarWindow* toolbar, const QRect& selection,
                                          const QRect& display) {
        if (guard)
            guard->track(toolbar, selection, display);
    };
    connect(&controller, &ScreenshotController::mcpCaptureTerminated, this,
            &CodexShotCapture::endCapture);
    connect(&controller, &ScreenshotController::captureActivityChanged, this,
            [this](const QString&, bool active) {
                if (active && m_receipt)
                    m_receipt->hide();
            });
}

CodexShotCapture::~CodexShotCapture() = default;

void CodexShotCapture::prepare(bool historical) {
#ifdef CODEX_SHOT_CAPTURE_FIXTURE
    Q_UNUSED(historical);
#else
    m_snapshot =
        historical ? snow_shot::codex::SourceSnapshot{} : snow_shot::codex::snapshotApplications();
#endif
}

void CodexShotCapture::track(ScreenshotToolbarWindow* toolbar, const QRect& selection,
                             const QRect& display) {
#ifdef CODEX_SHOT_CAPTURE_FIXTURE
    if (!m_toolbar && toolbar) {
        m_snapshot = {{{QRect(0, 0, 1440, 900),
                        {QStringLiteral("Messages"), QStringLiteral("com.apple.MobileSMS")}}},
                      {}};
    }
#endif
    m_selection = selection;
    m_display = display;
    if (m_toolbar != toolbar) {
        if (m_toolbar) {
            m_toolbar->removeEventFilter(this);
            disconnect(m_toolbar, nullptr, this, nullptr);
        }
        m_toolbar = toolbar;
        if (toolbar) {
            toolbar->installEventFilter(this);
            connect(toolbar, &ScreenshotToolbarWindow::visibleContentChanged, this,
                    &CodexShotCapture::synchronize);
            connect(toolbar, &ScreenshotToolbarWindow::dragFinished, this,
                    &CodexShotCapture::synchronize);
        }
    }
    synchronize();
}

void CodexShotCapture::synchronize() {
    if (m_pending)
        return;
    m_pending = true;
    QTimer::singleShot(0, this, [this] {
        m_pending = false;
        if (!m_toolbar || !m_toolbar->isVisible() || m_selection.isEmpty() || m_display.isEmpty()) {
            if (m_composer)
                m_composer->hide();
            return;
        }
        if (!m_composer) {
            auto exportSelection = [this](std::function<void(QByteArray)> done) {
                auto artifact = m_controller.selectionExportArtifact(1.0);
                if (!artifact ||
                    !artifact->requestCanonicalPng(
                        m_composer.get(), [done, artifact](ScreenshotExportEncodingResult result) {
                            done(result.succeeded() ? result.image.bytes() : QByteArray{});
                        }))
                    done({});
            };
#ifdef CODEX_SHOT_CAPTURE_FIXTURE
            using namespace snow_shot::codex;
            m_composer = std::make_unique<CodexShotComposer>(exportSelection, std::nullopt, [] {
                return QList<Installation>{{Tool::Codex, {}, {}}, {Tool::Antigravity, {}, {}}};
            });
#else
            m_composer=std::make_unique<CodexShotComposer>(exportSelection);
#endif
            snow_shot::platform::configureScreenshotToolbarWindow(m_composer.get());
            connect(m_composer.get(), &CodexShotComposer::cancelRequested, this,
                    [this] { m_finish(); });
            connect(m_composer.get(), &CodexShotComposer::delivered, this,
                    &CodexShotCapture::acknowledge);
        }
        auto bounds = m_display;
        const auto occupied =
            m_toolbar->occupiedContentRect().translated(m_toolbar->contentPosition());
        if (QScreen* screen = QGuiApplication::screenAt(occupied.center()))
            bounds = screen->availableGeometry();
        m_composer->present(m_selection, occupied, bounds, m_toolbar->styleToolbarAboveMain(),
                            m_snapshot);
    });
}

bool CodexShotCapture::eventFilter(QObject* watched, QEvent* event) {
    if (watched == m_toolbar) {
        switch (event->type()) {
        case QEvent::Hide:
        case QEvent::Destroy:
            if (m_composer)
                m_composer->hide();
            break;
        case QEvent::Show:
        case QEvent::Move:
        case QEvent::Resize:
            synchronize();
            break;
        default:
            break;
        }
    }
    return QObject::eventFilter(watched, event);
}

void CodexShotCapture::endCapture() {
    if (m_toolbar) {
        m_toolbar->removeEventFilter(this);
        disconnect(m_toolbar, nullptr, this, nullptr);
        m_toolbar.clear();
    }
    m_selection = {};
    m_snapshot = {};
    if (m_composer)
        m_composer->endCapture();
}

void CodexShotCapture::releaseIdleResources() {
    if (!m_toolbar && m_composer && !m_composer->isVisible())
        m_composer.reset();
    if (m_receipt && !m_receipt->isVisible())
        m_receipt.reset();
}

void CodexShotCapture::acknowledge(const QString& id, const QString& project) {
    const auto screen = m_display;
    const auto tool = m_composer->target();
    m_finish();
    m_receipt = std::make_unique<QPushButton>();
    auto* button = m_receipt.get();
    button->setWindowFlags(Qt::Tool | Qt::FramelessWindowHint | Qt::WindowStaysOnTopHint |
                           Qt::WindowDoesNotAcceptFocus);
    button->setAttribute(Qt::WA_ShowWithoutActivating);
    button->setAttribute(Qt::WA_TranslucentBackground);
    button->setCursor(Qt::PointingHandCursor);
    button->setObjectName(QStringLiteral("codexShotReceipt"));
    button->setText(
        QCoreApplication::translate("CodexShotComposer", "Sent to %1  ·  Open conversation")
            .arg(button->fontMetrics().elidedText(project, Qt::ElideMiddle, 180)));
    button->setStyleSheet(
        QStringLiteral("QPushButton{background:#102b43;color:#f0fcfa;padding:11px "
                       "17px;border:none;border-radius:11px;font-size:13px} "
                       "QPushButton:hover{background:#00766f}"));
    button->adjustSize();
    button->move(screen.right() - button->width() - 22, screen.bottom() - button->height() - 60);
    connect(button, &QPushButton::clicked, button, [button, id, tool] {
        button->hide();
        if (tool == snow_shot::codex::Tool::Antigravity)
            static_cast<void>(snow_shot::codex::antigravity::open(id));
        else
            QDesktopServices::openUrl(QUrl(QStringLiteral("codex://threads/") + id));
    });
    button->show();
    QTimer::singleShot(5000, button, &QWidget::hide);
}
