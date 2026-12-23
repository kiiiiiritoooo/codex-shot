// SPDX-License-Identifier: GPL-3.0-or-later
#include "codexcomposer.h"
#include "antigravity.h"
#include "shotstyle.h"

#include <QAbstractButton>
#include <QApplication>
#include <QDateTime>
#include <QDesktopServices>
#include <QDir>
#include <QFutureWatcher>
#include <QInputMethodEvent>
#include <QKeyEvent>
#include <QLabel>
#include <QLineEdit>
#include <QListWidget>
#include <QPainter>
#include <QPainterPath>
#include <QPlainTextEdit>
#include <QPointer>
#include <QScrollBar>
#include <QSettings>
#include <QStyledItemDelegate>
#include <QTextDocument>
#include <QTimer>
#include <QUrl>
#include <QtConcurrent/QtConcurrentRun>
#include <algorithm>

namespace {
using namespace Qt::StringLiterals;
using snow_shot::codex::Dispatch;
using snow_shot::codex::Submission;
using namespace snow_shot::codex;
namespace style = snow_shot::codex::style;

constexpr int margin = 8;
constexpr int rowHeight = 44;
constexpr int detailRole = Qt::UserRole + 1;
constexpr int chosenRole = Qt::UserRole + 2;
constexpr int toolRole = Qt::UserRole + 3;

template <class Work, class Done> void background(QObject* owner, Work work, Done done) {
    using Result = std::invoke_result_t<Work>;
    auto* watcher = new QFutureWatcher<Result>(owner);
    QObject::connect(watcher, &QFutureWatcher<Result>::finished, owner,
                     [watcher, done = std::move(done)] {
                         watcher->deleteLater();
                         done(watcher->result());
                     });
    watcher->setFuture(QtConcurrent::run(std::move(work)));
}

bool dark(const QWidget* widget) {
    return widget->window()->palette().color(QPalette::Window).lightness() < 128;
}
QColor foreground(bool night) {
    return style::ink(night);
}
QColor subtle(bool night) {
    return style::muted(night);
}
QColor accent(bool night) {
    return style::accent(night);
}
QColor tint(bool night) {
    return night ? QColor(255, 255, 255, 18) : QColor(20, 39, 74, 11);
}
QFont uiFont(int pixels, bool medium = false) {
    auto f = QApplication::font();
    f.setPixelSize(pixels);
    f.setWeight(medium ? QFont::Medium : QFont::Normal);
    return f;
}

enum class Glyph { Tool, Source, Folder, Chat, Send, Collapse, Expand, Retry };
class Button final : public QAbstractButton {
  public:
    Button(Glyph kind, const QString& name, QWidget* parent)
        : QAbstractButton(parent), m_kind(kind) {
        setObjectName(name);
        setCursor(Qt::PointingHandCursor);
        setFocusPolicy(Qt::StrongFocus);
        setFont(uiFont(13, true));
    }

  protected:
    void paintEvent(QPaintEvent*) override {
        const bool night = dark(this);
        const bool active = isChecked() || isDown();
        const bool send = m_kind == Glyph::Send;
        const bool picker = m_kind == Glyph::Folder || m_kind == Glyph::Chat ||
                            m_kind == Glyph::Tool || m_kind == Glyph::Source;
        const bool retry = m_kind == Glyph::Retry;
        const auto ink =
            send ? QColor(Qt::white) : (active || retry ? accent(night) : foreground(night));
        QPainter painter(this);
        painter.setRenderHint(QPainter::Antialiasing);
        const QRectF body = QRectF(rect()).adjusted(1, 1, -1, -1);
        const qreal radius = send ? body.width() / 2 : 8;
        painter.setPen(hasFocus() ? QPen(accent(night), 1.5) : QPen(Qt::NoPen));
        QColor fill = Qt::transparent;
        if (send)
            fill = isEnabled() ? (underMouse() ? QColor(0, 95, 91) : QColor(0, 119, 112))
                               : (night ? QColor(75, 80, 92) : QColor(191, 199, 214));
        else if (active || (m_kind == Glyph::Tool && !underMouse()))
            fill = style::wash(night);
        else if (underMouse() || (picker && m_kind != Glyph::Source))
            fill = underMouse() ? (night ? QColor(255, 255, 255, 30) : QColor(19, 49, 91, 20))
                                : tint(night);
        painter.setBrush(fill);
        painter.drawRoundedRect(body, radius, radius);
        if (!isEnabled() && !send)
            painter.setOpacity(0.58);
        painter.setBrush(Qt::NoBrush);
        painter.setPen(QPen(ink, send ? 2.05 : 1.4, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
        painter.save();
        painter.translate(picker ? 8.0 : (width() - 18) / 2.0, (height() - 18) / 2.0);
        QPainterPath path;
        switch (m_kind) {
        case Glyph::Tool:
            style::toolIcon(painter, QRectF(0, 0, 18, 18),
                            text() == u"Antigravity" ? Tool::Antigravity : Tool::Codex, night);
            break;
        case Glyph::Source:
            painter.setPen(QPen(active ? accent(night) : subtle(night), 1.4, Qt::SolidLine,
                                Qt::RoundCap, Qt::RoundJoin));
            path.addRoundedRect(QRectF(2, 3, 14, 12), 2.5, 2.5);
            path.moveTo(2, 6.5);
            path.lineTo(16, 6.5);
            break;
        case Glyph::Folder:
            path.moveTo(2, 5);
            path.quadTo(2, 3.5, 3.5, 3.5);
            path.lineTo(7, 3.5);
            path.lineTo(9, 5.5);
            path.lineTo(14.5, 5.5);
            path.quadTo(16, 5.5, 16, 7);
            path.lineTo(16, 13);
            path.quadTo(16, 14.5, 14.5, 14.5);
            path.lineTo(3.5, 14.5);
            path.quadTo(2, 14.5, 2, 13);
            path.closeSubpath();
            path.moveTo(2, 7.5);
            path.lineTo(16, 7.5);
            break;
        case Glyph::Chat:
            path.moveTo(5, 3);
            path.lineTo(13, 3);
            path.quadTo(16, 3, 16, 6);
            path.lineTo(16, 10.5);
            path.quadTo(16, 13.5, 13, 13.5);
            path.lineTo(8, 13.5);
            path.lineTo(4, 16);
            path.lineTo(4, 13.3);
            path.quadTo(2, 13, 2, 10.5);
            path.lineTo(2, 6);
            path.quadTo(2, 3, 5, 3);
            path.moveTo(6, 7);
            path.lineTo(12, 7);
            path.moveTo(6, 10);
            path.lineTo(10, 10);
            break;
        case Glyph::Send:
            path.moveTo(9, 15.5);
            path.lineTo(9, 2.5);
            path.moveTo(3, 8.5);
            path.lineTo(9, 2.5);
            path.lineTo(15, 8.5);
            break;
        case Glyph::Collapse:
            path.moveTo(4, 9);
            path.lineTo(14, 9);
            break;
        case Glyph::Expand:
            path.moveTo(3, 4);
            path.lineTo(8, 9);
            path.lineTo(3, 14);
            path.moveTo(10, 14);
            path.lineTo(16, 14);
            break;
        case Glyph::Retry:
            break;
        }
        painter.drawPath(path);
        painter.restore();
        if (picker) {
            painter.setPen(QPen(active ? accent(night) : subtle(night), 1.4, Qt::SolidLine,
                                Qt::RoundCap, Qt::RoundJoin));
            const qreal x = width() - 14, y = height() / 2.0;
            painter.drawLine(QPointF(x - 3, y - 1), QPointF(x, y + 2));
            painter.drawLine(QPointF(x, y + 2), QPointF(x + 3, y - 1));
        }
        if (!text().isEmpty()) {
            painter.setPen(m_kind == Glyph::Source && !active ? subtle(night) : ink);
            const QRect label = picker ? rect().adjusted(31, 0, -23, 0) : rect();
            painter.drawText(
                label,
                static_cast<int>((picker ? Qt::AlignLeft : Qt::AlignHCenter) | Qt::AlignVCenter),
                fontMetrics().elidedText(text(), Qt::ElideRight, label.width()));
        }
    }

  private:
    Glyph m_kind;
};

class Row final : public QStyledItemDelegate {
  public:
    explicit Row(QListWidget* view) : QStyledItemDelegate(view), m_view(view) {}
    QSize sizeHint(const QStyleOptionViewItem&, const QModelIndex&) const override {
        return {0, rowHeight};
    }
    void paint(QPainter* p, const QStyleOptionViewItem& option,
               const QModelIndex& index) const override {
        p->save();
        const bool night = dark(m_view);
        const bool selected = option.state.testFlag(QStyle::State_Selected);
        const bool hovered = option.state.testFlag(QStyle::State_MouseOver);
        const QRect r = option.rect.adjusted(0, 1, 0, -1);
        p->setClipRect(r);
        p->setRenderHint(QPainter::Antialiasing);
        if (selected || hovered) {
            p->setPen(Qt::NoPen);
            p->setBrush(selected ? style::wash(night) : tint(night));
            p->drawRoundedRect(r, 8, 8);
        }
        const bool chosen = index.data(chosenRole).toBool();
        const auto detail = index.data(detailRole).toString();
        const auto title = index.data(Qt::DisplayRole).toString();
        auto area = r.adjusted(10, 0, -30, 0);
        if (const auto icon = index.data(toolRole); icon.isValid()) {
            style::toolIcon(*p, QRectF(area.x(), r.center().y() - 11, 22, 22),
                            static_cast<Tool>(icon.toInt()), night);
            area.adjust(33, 0, 0, 0);
        }
        p->setPen(foreground(night));
        p->setFont(uiFont(13, true));
        auto titleRect = area;
        if (!detail.isEmpty())
            titleRect.setHeight(24);
        p->drawText(titleRect, Qt::AlignLeft | Qt::AlignVCenter,
                    p->fontMetrics().elidedText(title, Qt::ElideRight, area.width()));
        if (!detail.isEmpty()) {
            p->setFont(uiFont(11));
            p->setPen(subtle(night));
            p->drawText(area.adjusted(0, 21, 0, -2), Qt::AlignLeft | Qt::AlignVCenter,
                        p->fontMetrics().elidedText(detail, Qt::ElideMiddle, area.width()));
        }
        if (chosen) {
            p->setPen(QPen(accent(night), 1.8, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
            const auto center = r.center();
            p->translate(r.right() - 18, center.y());
            p->drawLine(-5, 0, -1, 4);
            p->drawLine(-1, 4, 6, -4);
        }
        p->restore();
    }

  private:
    QListWidget* m_view;
};

QString displayPath(const QString& path) {
    const QString prefix = QDir::homePath() + u'/';
    return path.startsWith(prefix) ? u"~/"_s + path.mid(prefix.size()) : path;
}
} // namespace

CodexShotComposer::CodexShotComposer(Export exportImage, std::optional<Client> client,
                                     Detect detect)
    : QWidget(nullptr, Qt::Tool | Qt::FramelessWindowHint | Qt::WindowStaysOnTopHint |
                           Qt::NoDropShadowWindowHint),
      m_testingClient(std::move(client)), m_detect(std::move(detect)),
      m_export(std::move(exportImage)) {
    setObjectName(QStringLiteral("codexShotComposer"));
    setAttribute(Qt::WA_TranslucentBackground);
    setAttribute(Qt::WA_ShowWithoutActivating);
    setAttribute(Qt::WA_MacAlwaysShowToolWindow);
    m_prompt = new QPlainTextEdit(this);
    m_prompt->setObjectName(QStringLiteral("codexPrompt"));
    m_prompt->setFrameStyle(QFrame::NoFrame);
    m_prompt->setFont(uiFont(15));
    m_prompt->document()->setDocumentMargin(1);
    m_prompt->setVerticalScrollBarPolicy(Qt::ScrollBarAsNeeded);
    m_prompt->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    m_prompt->setTabChangesFocus(true);
    m_prompt->viewport()->setAutoFillBackground(false);
    m_search = new QLineEdit(this);
    m_search->setObjectName(QStringLiteral("codexSearch"));
    m_search->setFont(uiFont(14));
    m_search->setClearButtonEnabled(true);
    m_search->setTextMargins(9, 0, 9, 0);
    m_list = new QListWidget(this);
    m_list->setObjectName(QStringLiteral("codexOptions"));
    m_list->setFont(uiFont(13));
    m_list->setMouseTracking(true);
    m_list->setUniformItemSizes(true);
    m_list->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    m_list->setVerticalScrollMode(QAbstractItemView::ScrollPerPixel);
    m_list->setSelectionMode(QAbstractItemView::SingleSelection);
    m_list->setItemDelegate(new Row(m_list));
    m_list->setFrameStyle(QFrame::NoFrame);
    m_list->setFocusPolicy(Qt::NoFocus);
    m_status = new QLabel(this);
    m_status->setObjectName(QStringLiteral("codexStatus"));
    m_status->setTextFormat(Qt::PlainText);
    m_status->setFont(uiFont(12));
    m_toolButton = new Button(Glyph::Tool, u"shotTool"_s, this);
    m_sourceButton = new Button(Glyph::Source, u"shotSource"_s, this);
    m_sourceButton->setFont(uiFont(12, true));
    m_toolButton->setCheckable(true);
    m_sourceButton->setCheckable(true);
    m_projectButton = new Button(Glyph::Folder, u"codexProject"_s, this);
    m_threadButton = new Button(Glyph::Chat, u"codexThread"_s, this);
    m_send = new Button(Glyph::Send, u"codexSend"_s, this);
    m_collapse = new Button(Glyph::Collapse, u"codexCollapse"_s, this);
    m_expand = new Button(Glyph::Expand, u"codexExpand"_s, this);
    m_retry = new Button(Glyph::Retry, u"codexRecovery"_s, this);
    m_projectButton->setCheckable(true);
    m_threadButton->setCheckable(true);
    for (auto* child : findChildren<QWidget*>())
        child->installEventFilter(this);
    connect(m_toolButton, &QAbstractButton::clicked, this,
            [this] { openPicker(m_picker == Picker::Tools ? Picker::None : Picker::Tools); });
    connect(m_sourceButton, &QAbstractButton::clicked, this,
            [this] { openPicker(m_picker == Picker::Sources ? Picker::None : Picker::Sources); });
    connect(m_projectButton, &QAbstractButton::clicked, this, [this] {
        openPicker(m_picker == Picker::ProjectList ? Picker::None : Picker::ProjectList);
    });
    connect(m_threadButton, &QAbstractButton::clicked, this, [this] {
        openPicker(m_picker == Picker::Conversations ? Picker::None : Picker::Conversations);
    });
    connect(m_send, &QAbstractButton::clicked, this, &CodexShotComposer::submit);
    connect(m_retry, &QAbstractButton::clicked, this, &CodexShotComposer::recover);
    connect(m_collapse, &QAbstractButton::clicked, this, &CodexShotComposer::toggleCollapsed);
    connect(m_expand, &QAbstractButton::clicked, this, &CodexShotComposer::toggleCollapsed);
    connect(m_search, &QLineEdit::textChanged, this, [this] {
        if (m_picker != Picker::None)
            populate();
    });
    connect(m_list, &QListWidget::itemClicked, this,
            [this](QListWidgetItem* item) { choose(m_list->row(item)); });
    connect(m_prompt, &QPlainTextEdit::textChanged, this, [this] {
        if (m_error == Error::InvalidInput)
            m_error = Error::None;
        if (m_started)
            refresh();
    });
    setTabOrder(m_prompt, m_toolButton);
    setTabOrder(m_toolButton, m_projectButton);
    setTabOrder(m_projectButton, m_threadButton);
    setTabOrder(m_threadButton, m_sourceButton);
    setTabOrder(m_sourceButton, m_send);
    setTabOrder(m_send, m_collapse);
    updateTheme();
    retranslate();
}

CodexShotComposer::~CodexShotComposer() {
    if (m_dispatch)
        m_dispatch->cancel();
}

void CodexShotComposer::updateTheme() {
    const bool night = dark(this);
    const auto ink = foreground(night).name();
    m_prompt->setStyleSheet(
        u"QPlainTextEdit { background:transparent; border:none; padding:0; color:%1; selection-background-color:#00766f; selection-color:white; }"_s
            .arg(ink));
    auto colors = m_prompt->palette();
    colors.setColor(QPalette::PlaceholderText, subtle(night));
    m_prompt->setPalette(colors);
    m_search->setStyleSheet(
        u"QLineEdit { background:%1; border:1px solid %2; border-radius:8px; color:%3; }"_s.arg(
            night ? u"#34373f"_s : u"#f6f7f9"_s, accent(night).name(), ink));
    m_list->setStyleSheet(u"QListWidget { background:transparent; border:none; outline:none; }"_s);
    update();
}

void CodexShotComposer::retranslate() {
    setWindowTitle(tr("Send to %1").arg(toolName(m_target)));
    m_prompt->setAccessibleName(tr("Instructions for %1").arg(toolName(m_target)));
    m_prompt->setPlaceholderText(
        tr("What should %1 do with this screenshot?").arg(toolName(m_target)));
    const auto label = [](QAbstractButton* b, const QString& text) {
        b->setAccessibleName(text);
        b->setToolTip(text);
    };
    label(m_send, tr("Send to %1 (Enter)").arg(toolName(m_target)));
    label(m_collapse, tr("Collapse input"));
    label(m_expand, tr("Show input"));
    m_prompt->setToolTip(tr("Enter to send, Shift+Enter for a new line"));
    m_list->setAccessibleName(tr("Destinations"));
    if (m_started && m_picker != Picker::None)
        populate();
    else
        refresh();
}

void CodexShotComposer::changeEvent(QEvent* event) {
    QWidget::changeEvent(event);
    if (!m_prompt || !m_list || !m_send)
        return;
    if (event->type() == QEvent::LanguageChange)
        retranslate();
    if (event->type() == QEvent::PaletteChange ||
        event->type() == QEvent::ApplicationPaletteChange) {
        updateTheme();
        refresh();
    }
}

void CodexShotComposer::paintEvent(QPaintEvent*) {
    QPainter painter(this);
    painter.setRenderHint(QPainter::Antialiasing);
    const bool night = dark(this);
    const QRectF card =
        QRectF(rect()).adjusted(margin + 0.5, margin + 0.5, -margin - 0.5, -margin - 0.5);
    const qreal radius = m_collapsed ? 12 : 15;
    painter.setPen(Qt::NoPen);
    for (int i = 6; i > 0; --i) {
        painter.setBrush(QColor(0, 6, 20, 4 + (6 - i) * 2));
        painter.drawRoundedRect(card.adjusted(-i, -i + 2, i, i + 2), radius + i, radius + i);
    }
    painter.setBrush(style::paper(night));
    painter.setPen(QPen(night ? QColor(255, 255, 255, 45) : QColor(16, 30, 51, 33), 1));
    painter.drawRoundedRect(card, radius, radius);
    if (!m_collapsed) {
        style::mark(painter, QRectF(margin + 15, margin + 11, 21, 21));
        painter.setFont(style::font(13, QFont::DemiBold));
        painter.setPen(foreground(night));
        painter.drawText(QRect(margin + 43, margin + 8, 104, 27), Qt::AlignLeft | Qt::AlignVCenter,
                         QStringLiteral("Codex Shot"));
        painter.setPen(QPen(style::border(night), 1));
        painter.drawLine(margin + 131, margin + 14, margin + 131, margin + 29);
    }
}

QRect CodexShotComposer::placement(QSize requested, QRect screen, QRect toolbar, QRect selection,
                                   bool above) {
    if (screen.isEmpty())
        return {};
    const QSize size = requested.boundedTo(screen.size());
    constexpr int gap = 5;
    const int x = std::clamp(toolbar.right() + 1 + margin - size.width(), screen.left(),
                             screen.right() + 1 - size.width());
    const int down = toolbar.bottom() + 1 + gap - margin;
    const int up = toolbar.top() - gap - size.height() + margin;
    const auto fits = [&](int y) {
        return y >= screen.top() && y + size.height() <= screen.bottom() + 1;
    };
    int y = above ? up : down;
    if (!fits(y)) {
        const int outside =
            above ? selection.bottom() + 1 + gap : selection.top() - size.height() - 38;
        if (selection.isValid() && fits(outside) &&
            !QRect(QPoint(x, outside), size).intersects(toolbar))
            y = outside;
        else if (fits(above ? down : up))
            y = above ? down : up;
        else
            y = toolbar.center().y() > screen.center().y() ? up : down;
    }
    return {QPoint(x, std::clamp(y, screen.top(), screen.bottom() + 1 - size.height())), size};
}

void CodexShotComposer::detectTools() {
    if (m_detect)
        m_tools = m_detect();
    else if (m_testingClient)
        m_tools = {{Tool::Codex, {}, {}}};
    else
        m_tools = discoverTools();
    switchTool(chooseTool(m_tools, preferredTool()));
}

void CodexShotComposer::switchTool(Tool tool) {
    ++m_epoch;
    ++m_load;
    m_picker = Picker::None;
    m_loadingProjects = false;
    m_loadingThreads = false;
    m_project = {};
    m_conversation = {};
    m_projects.clear();
    m_threads.clear();
    m_list->clear();
    m_search->clear();
    m_error = Error::None;
    m_target = tool;
    m_client.reset();
    for (const auto& t : m_tools) {
        if (t.tool == m_target) {
            m_client = m_testingClient ? *m_testingClient : Client(t);
            break;
        }
    }
    if (!m_client)
        m_error = Error::MissingTool;
    retranslate();
    if (!m_collapsed && m_client)
        loadProjects();
}

void CodexShotComposer::present(const QRect& selection, const QRect& toolbar, const QRect& screen,
                                bool above, const SourceSnapshot& sources) {
    if (toolbar.isEmpty() || screen.isEmpty() || selection.isEmpty())
        return;
    const bool first = !m_started;
    const bool selectionChanged = first || selection != m_selection;
    // A drag only changes placement. Open pickers need a full layout because
    // their height depends on the available space on either side of the bar.
    const bool moveOnly = !selectionChanged && isVisible() && m_picker == Picker::None &&
                          screen == m_screen && toolbar.size() == m_toolbar.size();
    m_screen = screen;
    m_toolbar = toolbar;
    m_selection = selection;
    m_above = above;
    if (moveOnly) {
        const auto target = placement(size(), screen, toolbar, selection, above);
        if (geometry() != target)
            setGeometry(target);
        return;
    }
    if (first) {
        m_started = true;
        m_snapshot = sources;
        m_sources = sources.choices();
        ++m_epoch;
        m_collapsed = QSettings().value(QStringLiteral("codexShot/collapsed"), false).toBool();
        m_manualSource = !shareSource();
        detectTools();
    }
    if (selectionChanged && !m_manualSource && !m_busy && !m_accepted) {
        const auto owner = m_snapshot.under(selection);
        if (owner != m_source) {
            m_source = owner;
            refresh();
        }
    }
    reflow();
    if (!isVisible())
        show();
    if (first && !m_collapsed) {
        const auto epoch = m_epoch;
        QTimer::singleShot(0, this, [this, epoch] {
            if (epoch == m_epoch && isVisible() && !m_collapsed && m_picker == Picker::None)
                focusInput();
        });
    }
}

void CodexShotComposer::endCapture() {
    ++m_epoch;
    ++m_load;
    m_started = false;
    hide();
    if (m_dispatch)
        m_dispatch->cancel();
    m_dispatch.reset();
    m_picker = Picker::None;
    m_loadingProjects = false;
    m_loadingThreads = false;
    m_busy = false;
    m_accepted = false;
    m_preedit = false;
    m_commit.invalidate();
    m_error = Error::None;
    m_receipt = {};
    m_prompt->clear();
    m_search->clear();
    m_list->clear();
    m_conversation = {};
    m_project = {};
    m_projects.clear();
    m_threads.clear();
    m_client.reset();
    m_source = {};
    m_snapshot = {};
    m_sources.clear();
    m_manualSource = false;
}

bool CodexShotComposer::editing() const {
    return isVisible() && (m_prompt->hasFocus() || m_search->hasFocus() || m_list->hasFocus());
}

void CodexShotComposer::focusInput() {
    if (!isVisible() || m_collapsed || m_busy)
        return;
    activateWindow();
    if (m_picker == Picker::None)
        m_prompt->setFocus(Qt::OtherFocusReason);
    else if (m_picker == Picker::Tools)
        m_list->setFocus(Qt::OtherFocusReason);
    else
        m_search->setFocus(Qt::OtherFocusReason);
}

void CodexShotComposer::toggleCollapsed() {
    if (m_busy)
        return;
    m_collapsed = !m_collapsed;
    QSettings().setValue(QStringLiteral("codexShot/collapsed"), m_collapsed);
    m_picker = Picker::None;
    if (!m_collapsed && m_projects.isEmpty() && !m_loadingProjects && m_client)
        loadProjects();
    refresh();
    if (!m_collapsed)
        focusInput();
}

void CodexShotComposer::loadProjects() {
    if (!m_client)
        return;
    const auto epoch = m_epoch;
    const auto lookup = m_error == Error::ProjectChanged ? Client::ProjectLookup::Refresh
                                                         : Client::ProjectLookup::PreferLocal;
    m_loadingProjects = true;
    m_error = Error::None;
    refresh();
    background(
        this, [client = *m_client, lookup] { return client.projects(lookup); },
        [this, epoch](const Client::Projects& result) {
            if (epoch != m_epoch)
                return;
            m_loadingProjects = false;
            m_error = result.error;
            m_projects = result.value;
            if (result.ok()) {
                const auto last = QSettings().value(projectKey(m_target)).toString();
                const auto found = std::find_if(m_projects.cbegin(), m_projects.cend(),
                                                [&](const auto& item) { return item.id == last; });
                if (found != m_projects.cend())
                    m_project = *found;
                else if (!m_projects.isEmpty() && m_projects.first().isProjectless())
                    m_project = m_projects.first();
            }
            if (m_picker != Picker::None)
                populate();
            else
                refresh();
        });
}

void CodexShotComposer::loadThreads() {
    const auto ticket = ++m_load;
    m_threads.clear();
    m_loadingThreads = true;
    m_error = Error::None;
    populate();
    background(
        this, [client = *m_client, project = m_project] { return client.conversations(project); },
        [this, ticket](const Client::Conversations& result) {
            if (ticket != m_load || m_picker != Picker::Conversations)
                return;
            m_loadingThreads = false;
            m_threads = result.value;
            m_error = result.error;
            populate();
        });
}

void CodexShotComposer::openPicker(Picker picker) {
    if (m_busy || m_error == Error::WakeFailed || m_error == Error::DraftStaged ||
        m_error == Error::ReceiptUnknown)
        return;
    ++m_load;
    m_loadingThreads = false;
    m_picker = picker;
    if (picker == Picker::ProjectList) {
        // Keep the current project next to "No project" even in a long list.
        // Otherwise scrolling to the selected row hides the way out of it.
        const auto current = m_projects.indexOf(m_project);
        if (current > 1)
            m_projects.move(current, 1);
    }
    m_search->clear();
    if (picker == Picker::Conversations && !m_project.id.isEmpty())
        loadThreads();
    else if (picker != Picker::None)
        populate();
    else
        refresh();
    focusInput();
}

void CodexShotComposer::populate() {
    const bool project = m_picker == Picker::ProjectList;
    const QString hint = m_picker == Picker::Tools     ? tr("Choose AI tool")
                         : m_picker == Picker::Sources ? tr("Search source apps")
                         : project                     ? tr("Search projects or folders")
                                                       : tr("Search conversations");
    m_search->setPlaceholderText(hint);
    m_search->setAccessibleName(hint);
    m_list->clear();
    const auto query = m_search->text().trimmed();
    const auto add = [&](int index, const QString& title, const QString& detail, bool chosen) {
        if (!title.contains(query, Qt::CaseInsensitive) &&
            !detail.contains(query, Qt::CaseInsensitive))
            return;
        auto* row = new QListWidgetItem(title, m_list);
        row->setData(Qt::UserRole, index);
        row->setData(detailRole, detail);
        row->setData(chosenRole, chosen);
        if (m_picker == Picker::Tools)
            row->setData(toolRole, static_cast<int>(m_tools.at(index).tool));
        row->setData(Qt::AccessibleDescriptionRole, detail);
        if (chosen)
            m_list->setCurrentItem(row);
    };
    if (m_picker == Picker::Tools) {
        for (qsizetype i = 0; i < m_tools.size(); ++i) {
            const auto t = m_tools.at(i).tool;
            add(static_cast<int>(i), toolName(t), t == preferredTool() ? tr("Default") : QString(),
                t == m_target);
        }
    } else if (m_picker == Picker::Sources) {
        const auto automatic = m_snapshot.under(m_selection);
        if (!automatic.name.isEmpty())
            add(-2, tr("Automatic · %1").arg(automatic.name), {}, !m_manualSource);
        add(-1, tr("Hide source"), {}, m_source.name.isEmpty());
        for (qsizetype i = 0; i < m_sources.size(); ++i) {
            const auto& source = m_sources.at(i);
            add(static_cast<int>(i), source.name, source.bundleId,
                m_manualSource && m_source == source);
        }
    } else if (project) {
        for (qsizetype i = 0; i < m_projects.size(); ++i) {
            const auto& p = m_projects.at(i);
            add(static_cast<int>(i), p.isProjectless() ? tr("No project") : p.name,
                p.isProjectless() ? tr("General conversation") : displayPath(p.roots.value(0)),
                m_project.id == p.id);
        }
    } else {
        add(-1, tr("New conversation"), {}, m_conversation.id.isEmpty());
        for (qsizetype i = 0; i < m_threads.size(); ++i) {
            const auto& t = m_threads.at(i);
            const auto date = QDateTime::fromSecsSinceEpoch(t.updated).toString(
                QStringLiteral("yyyy-MM-dd HH:mm"));
            const auto detail =
                m_project.isProjectless() || t.cwd.isEmpty() || t.cwd == m_project.roots.value(0)
                    ? date
                    : date + u"  ·  "_s + displayPath(t.cwd);
            add(static_cast<int>(i), t.title, detail, m_conversation.id == t.id);
        }
    }
    if (m_list->currentRow() < 0 && m_list->count() > 0)
        m_list->setCurrentRow(0);
    refresh();
    if (m_list->currentItem())
        m_list->scrollToItem(m_list->currentItem());
}

void CodexShotComposer::choose(int row) {
    const auto* item = m_list->item(row);
    if (!item || m_busy)
        return;
    const int index = item->data(Qt::UserRole).toInt();
    if (m_picker == Picker::Tools && index >= 0 && index < m_tools.size()) {
        const auto selected = m_tools.at(index).tool;
        if (m_target != selected) {
            switchTool(selected);
            focusInput();
        } else
            openPicker(Picker::None);
        return;
    }
    if (m_picker == Picker::Sources && index >= -2 && index < m_sources.size()) {
        m_manualSource = index != -2;
        m_source = index == -2   ? m_snapshot.under(m_selection)
                   : index == -1 ? SourceApp{}
                                 : m_sources.at(index);
        openPicker(Picker::None);
        return;
    }
    if (m_picker == Picker::ProjectList && index >= 0 && index < m_projects.size()) {
        const auto& next = m_projects.at(index);
        if (next != m_project) {
            m_project = next;
            m_threads.clear();
            m_conversation = {};
        }
    } else if (m_picker == Picker::Conversations && index >= -1 && index < m_threads.size()) {
        m_conversation = index == -1 ? Conversation{} : m_threads.at(index);
    } else
        return;
    m_error = Error::None;
    openPicker(Picker::None);
}

QString CodexShotComposer::message(Error error) const {
    switch (error) {
    case Error::None:
    case Error::Cancelled:
        return {};
    case Error::MissingCodex:
        return tr("Open the Codex desktop app and check its CLI");
    case Error::MissingTool:
        return tr("Install Codex or Antigravity to send screenshots");
    case Error::Accessibility:
        return tr("Allow Codex Shot in Accessibility to send to Antigravity");
    case Error::DesktopUnavailable:
        return tr("Open one Antigravity window with the message input visible");
    case Error::ProjectUnavailable:
        return tr("Select this project in Antigravity and try again");
    case Error::DraftPresent:
        return tr("Antigravity has a draft or a task in progress");
    case Error::ClipboardUnavailable:
        return tr("Cannot safely restore the clipboard. Copy plain text and try again");
    case Error::DraftStaged:
        return tr("Check the draft in Antigravity. Nothing was submitted");
    case Error::Disconnected:
        return tr("Cannot connect to %1").arg(toolName(m_target));
    case Error::Timeout:
        return tr("Codex took too long to respond");
    case Error::Rejected:
        return tr("Check the request in Codex");
    case Error::WorkspaceUnavailable:
        return tr("Could not create a folder for this conversation");
    case Error::ProjectChanged:
        return tr("This project has changed. Choose it again");
    case Error::ConversationChanged:
        return tr("Conversation unavailable. Choose another destination");
    case Error::InvalidInput:
        return tr("Could not export this selection. Try again");
    case Error::TooLarge:
        return tr("Image exceeds 20 MB. Select a smaller area");
    case Error::ReceiptUnknown:
        return tr("Delivery unconfirmed. Check the conversation before resending");
    case Error::WakeFailed:
        return tr("Queued. Open Codex to start the task");
    }
    return {};
}

void CodexShotComposer::refresh() {
    const bool picking = m_picker != Picker::None;
    const bool locked = m_accepted || m_busy || m_error == Error::WakeFailed ||
                        m_error == Error::DraftStaged || m_error == Error::ReceiptUnknown;
    const bool project = !m_project.id.isEmpty();
    m_expand->setVisible(m_collapsed);
    m_collapse->setVisible(!m_collapsed);
    m_collapse->setEnabled(!m_busy);
    m_prompt->setVisible(!m_collapsed);
    m_prompt->setReadOnly(locked);
    m_search->setVisible(!m_collapsed && picking && m_picker != Picker::Tools);
    m_list->setAccessibleName(m_picker == Picker::Tools ? tr("Choose AI tool")
                                                        : tr("Destinations"));
    m_list->setVisible(!m_collapsed && picking && m_list->count() > 0);
    m_toolButton->setVisible(!m_collapsed && m_tools.size() > 1);
    m_toolButton->setText(toolName(m_target));
    m_toolButton->setEnabled(!locked);
    m_toolButton->setChecked(m_picker == Picker::Tools);
    m_toolButton->setAccessibleName(tr("AI tool · %1").arg(toolName(m_target)));
    m_toolButton->setToolTip(m_toolButton->accessibleName());
    m_sourceButton->setVisible(!m_collapsed);
    m_sourceButton->setEnabled(!locked && !m_sources.isEmpty());
    m_sourceButton->setChecked(m_picker == Picker::Sources);
    m_sourceButton->setText(m_source.name.isEmpty()
                                ? (m_manualSource ? tr("Source hidden") : tr("Unknown source"))
                                : tr("From %1").arg(m_source.name));
    m_sourceButton->setAccessibleName(m_sourceButton->text());
    m_sourceButton->setToolTip(m_sourceButton->text() + (m_source.bundleId.isEmpty()
                                                             ? QString()
                                                             : u" · "_s + m_source.bundleId));
    m_projectButton->setVisible(!m_collapsed && m_client.has_value());
    m_threadButton->setVisible(!m_collapsed && m_client.has_value());
    m_send->setVisible(!m_collapsed);
    m_send->setEnabled(!locked && project && !m_prompt->toPlainText().trimmed().isEmpty() &&
                       !m_loadingProjects && !m_loadingThreads && !picking &&
                       m_error != Error::ConversationChanged && m_error != Error::ProjectChanged);
    m_projectButton->setEnabled(!locked && !m_loadingProjects && m_client.has_value());
    m_threadButton->setEnabled(!locked && project);
    m_projectButton->setChecked(m_picker == Picker::ProjectList);
    m_threadButton->setChecked(m_picker == Picker::Conversations);
    const auto destination =
        m_project.isProjectless() ? tr("No project")
        : project ? m_project.name
                  : (m_loadingProjects ? tr("Loading projects…") : tr("Select project"));
    m_projectButton->setText(destination);
    m_projectButton->setAccessibleName(tr("Project · %1").arg(destination));
    m_projectButton->setToolTip(project && !m_project.roots.isEmpty() ? m_project.roots.join(u'\n')
                                                                      : destination);
    m_threadButton->setText(m_conversation.id.isEmpty() ? tr("New conversation")
                                                        : m_conversation.title);
    m_threadButton->setAccessibleName(tr("Conversation · %1").arg(m_threadButton->text()));
    m_threadButton->setToolTip(m_threadButton->text());
    QString info;
    if (m_accepted)
        info =
            tr("Sent to %1").arg(m_project.isProjectless() ? toolName(m_target) : m_project.name);
    else if (m_busy)
        info = tr("Sending to %1…").arg(toolName(m_target));
    else if (m_error != Error::None)
        info = message(m_error);
    else if (m_loadingThreads && m_picker == Picker::Conversations)
        info = tr("Loading conversations…");
    else if (picking && m_list->count() == 0 && !m_loadingProjects)
        info = tr("No matches");
    else if (m_picker == Picker::Conversations && m_threads.isEmpty() && m_search->text().isEmpty())
        info = m_project.isProjectless() ? tr("No previous conversations without a project")
                                         : tr("No previous conversations in this project");
    m_status->setText(info);
    m_status->setToolTip(info);
    m_status->setVisible(!m_collapsed && !info.isEmpty());
    auto colors = m_status->palette();
    colors.setColor(QPalette::WindowText, m_error == Error::None ? subtle(dark(this))
                                          : dark(this)           ? QColor(255, 183, 141)
                                                                 : QColor(171, 63, 22));
    m_status->setPalette(colors);
    const bool recoverable = m_error != Error::None && m_error != Error::TooLarge &&
                             m_error != Error::Cancelled && !m_busy;
    m_retry->setVisible(!m_collapsed && recoverable);
    m_retry->setText(m_error == Error::Accessibility         ? tr("Open settings")
                     : m_error == Error::DraftStaged         ? tr("View draft")
                     : m_error == Error::ReceiptUnknown      ? tr("Open conversation")
                     : m_error == Error::WakeFailed          ? tr("Open Codex")
                     : m_error == Error::ConversationChanged ? tr("Choose again")
                                                             : tr("Retry"));
    m_retry->setAccessibleName(m_retry->text());
    reflow();
    update();
}

void CodexShotComposer::reflow() {
    if (m_screen.isEmpty())
        return;
    const int w = std::min(m_screen.width(),
                           m_collapsed ? 52 : std::clamp(m_toolbar.width() + 2 * margin, 570, 692));
    if (m_collapsed) {
        setGeometry(placement({w, 52}, m_screen, m_toolbar, m_selection, m_above));
        m_expand->setGeometry(margin + 1, margin + 1, 34, 34);
        return;
    }
    const int left = margin + 12, right = w - margin - 12;
    const int editW = std::max(40, right - left - 5);
    m_prompt->setFixedWidth(editW);
    const int lines = std::clamp(qCeil(m_prompt->document()->size().height()), 1, 4);
    const int editH = std::max(32, lines * m_prompt->fontMetrics().lineSpacing() + 8);
    const int inputY = margin + 42;
    const int controlsY = inputY + editH;
    m_prompt->setGeometry(left + 3, inputY, editW, editH);
    m_collapse->setGeometry(right - 23, margin + 8, 26, 26);
    m_sourceButton->setGeometry(
        margin + 137, margin + 7,
        std::max(30, std::min(right - margin - 168, m_sourceButton->fontMetrics().horizontalAdvance(
                                                        m_sourceButton->text()) +
                                                        57)),
        28);
    m_send->setGeometry(right - 34, controlsY, 34, 34);
    const int space = std::max(110, right - left - 47);
    const int toolWidth =
        m_toolButton->isHidden()
            ? 0
            : std::min(space / 3,
                       m_toolButton->fontMetrics().horizontalAdvance(m_toolButton->text()) + 59);
    m_toolButton->setGeometry(left, controlsY + 1, toolWidth, 32);
    const int offset = toolWidth > 0 ? toolWidth + 6 : 0;
    const int rest = space - offset;
    const int first =
        std::clamp(m_projectButton->fontMetrics().horizontalAdvance(m_projectButton->text()) + 58,
                   std::min(122, rest / 2), rest / 2);
    const int second =
        std::min(rest - first - 6,
                 m_threadButton->fontMetrics().horizontalAdvance(m_threadButton->text()) + 58);
    m_projectButton->setGeometry(left + offset, controlsY + 1, first, 32);
    m_threadButton->setGeometry(left + offset + first + 6, controlsY + 1, second, 32);
    int y = controlsY + 43;
    if (!m_status->isHidden()) {
        const int retry = m_retry->isHidden()
                              ? 0
                              : m_retry->fontMetrics().horizontalAdvance(m_retry->text()) + 15;
        m_status->setGeometry(left + 2, y, std::max(1, right - left - 4 - retry), 23);
        m_retry->setGeometry(right - retry, y, retry, 23);
        m_status->setText(m_status->fontMetrics().elidedText(m_status->toolTip(), Qt::ElideRight,
                                                             m_status->width()));
        y += 25;
    }
    if (m_picker != Picker::None) {
        if (m_picker != Picker::Tools) {
            m_search->setGeometry(left, y, right - left, 34);
            y += 39;
        }
        const int natural = rowHeight * std::min(5, m_list->count());
        const int room =
            std::max(m_toolbar.top() - m_screen.top(), m_screen.bottom() - m_toolbar.bottom());
        const int maxList = std::max(rowHeight, room - y - margin - 9);
        const int height = std::min(natural, maxList);
        m_list->setGeometry(left, y, right - left, height);
        y += height + 2;
    }
    const QRect target = placement({w, y + margin + 2}, m_screen, m_toolbar, m_selection, m_above);
    if (geometry() != target)
        setGeometry(target);
}

bool CodexShotComposer::eventFilter(QObject* watched, QEvent* event) {
    const bool choice = watched == m_search || (watched == m_list && m_picker == Picker::Tools);
    const bool field = watched == m_prompt || choice;
    if (field && event->type() == QEvent::InputMethod) {
        const auto* input = static_cast<QInputMethodEvent*>(event);
        if (m_preedit && !input->commitString().isEmpty())
            m_commit.start();
        m_preedit = !input->preeditString().isEmpty();
    }
    if (field && event->type() == QEvent::FocusOut) {
        m_preedit = false;
        m_commit.invalidate();
    }
    if (watched == m_prompt && event->type() == QEvent::FocusIn && m_picker != Picker::None) {
        m_picker = Picker::None;
        ++m_load;
        m_loadingThreads = false;
        refresh();
    }
    if (field && event->type() == QEvent::ShortcutOverride) {
        event->accept();
        return true;
    }
    if (event->type() != QEvent::KeyPress)
        return QWidget::eventFilter(watched, event);
    auto* key = static_cast<QKeyEvent*>(event);
    const bool enter = key->key() == Qt::Key_Return || key->key() == Qt::Key_Enter;
    if (m_preedit) {
        if (enter || key->key() == Qt::Key_Escape)
            return true;
        return false;
    }
    if (key->key() == Qt::Key_Escape) {
        if (m_picker != Picker::None)
            openPicker(Picker::None);
        else if (!m_busy || (m_dispatch && m_dispatch->cancel()))
            emit cancelRequested();
        return true;
    }
    if (choice && (key->key() == Qt::Key_Up || key->key() == Qt::Key_Down)) {
        if (m_list->count() > 0)
            m_list->setCurrentRow(
                std::clamp(m_list->currentRow() + (key->key() == Qt::Key_Up ? -1 : 1), 0,
                           m_list->count() - 1));
        return true;
    }
    if (!enter || !field)
        return false;
    if (key->isAutoRepeat() || (m_commit.isValid() && m_commit.elapsed() < 45))
        return true;
    if (choice)
        choose(m_list->currentRow());
    else if (key->modifiers().testFlag(Qt::ShiftModifier)) {
        if (!m_prompt->isReadOnly())
            m_prompt->insertPlainText(QStringLiteral("\n"));
    } else if (m_project.id.isEmpty() && !m_loadingProjects && m_client)
        openPicker(Picker::ProjectList);
    else
        submit();
    return true;
}

void CodexShotComposer::submit() {
    if (!m_client || m_busy || !m_send->isEnabled() || !m_started || m_preedit || m_accepted)
        return;
    m_error = Error::None;
    m_busy = true;
    const auto epoch = m_epoch;
    const auto dispatch = std::make_shared<Dispatch>();
    m_dispatch = dispatch;
    refresh();
    const QPointer<CodexShotComposer> self(this);
    m_export([self, epoch, dispatch](QByteArray png) {
        if (!self || epoch != self->m_epoch || self->m_dispatch != dispatch ||
            dispatch->cancelled())
            return;
        if (png.isEmpty()) {
            self->handleReceipt({{}, Error::InvalidInput});
            return;
        }
        Submission job{self->m_project, self->m_conversation,
                       withSource(self->m_prompt->toPlainText(), self->m_source), std::move(png)};
        background(
            self,
            [client = *self->m_client, job = std::move(job), dispatch] {
                return client.send(job, *dispatch);
            },
            [self, epoch, dispatch](const Client::Delivery& result) {
                if (self && epoch == self->m_epoch && self->m_dispatch == dispatch)
                    self->handleReceipt(result);
            });
    });
}

void CodexShotComposer::handleReceipt(const Client::Delivery& result) {
    m_busy = false;
    m_error = result.error;
    m_receipt = result.value;
    m_dispatch.reset();
    if (m_receipt.queued)
        QSettings().setValue(projectKey(m_target), m_project.id);
    if (result.ok()) {
        notifyAccepted(result.value.threadId);
        return;
    }
    if (!m_manualSource && !m_receipt.queued)
        m_source = m_snapshot.under(m_selection);
    refresh();
    focusInput();
}

void CodexShotComposer::notifyAccepted(const QString& threadId) {
    m_accepted = true;
    m_busy = false;
    m_error = Error::None;
    refresh();
    const auto epoch = m_epoch;
    QTimer::singleShot(250, this, [this, epoch, threadId] {
        if (epoch == m_epoch)
            emit delivered(threadId, m_target == Tool::Antigravity || m_project.isProjectless()
                                         ? toolName(m_target)
                                         : m_project.name);
    });
}

void CodexShotComposer::recover() {
    if (m_busy)
        return;
    if (m_error == Error::Accessibility) {
        QDesktopServices::openUrl(QUrl(QStringLiteral(
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")));
    } else if (m_error == Error::MissingTool) {
        detectTools();
    } else if (m_target == Tool::Antigravity &&
               (m_error == Error::DraftStaged || m_error == Error::ReceiptUnknown)) {
        if (antigravity::open(m_receipt.threadId))
            emit cancelRequested();
    } else if (m_error == Error::WakeFailed) {
        m_busy = true;
        const auto epoch = m_epoch;
        refresh();
        background(
            this, [client = *m_client, id = m_receipt.threadId] { return client.wake(id); },
            [this, epoch](bool opened) {
                if (epoch != m_epoch)
                    return;
                m_busy = false;
                if (opened)
                    notifyAccepted(m_receipt.threadId);
                else
                    refresh();
            });
    } else if (m_error == Error::ReceiptUnknown) {
        if (QDesktopServices::openUrl(
                QUrl(QStringLiteral("codex://threads/") + m_receipt.threadId)))
            emit cancelRequested();
    } else if (m_error == Error::ProjectChanged || m_projects.isEmpty()) {
        m_project = {};
        m_conversation = {};
        m_threads.clear();
        m_projects.clear();
        loadProjects();
        openPicker(Picker::ProjectList);
    } else if (m_error == Error::ConversationChanged || m_picker == Picker::Conversations) {
        openPicker(Picker::Conversations);
    } else {
        submit();
    }
}
