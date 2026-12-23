// SPDX-License-Identifier: GPL-3.0-or-later
#include "shotsettings.h"
#include "shotstyle.h"
#include <QAbstractButton>
#include <QCheckBox>
#include <QDesktopServices>
#include <QDir>
#include <QEvent>
#include <QHBoxLayout>
#include <QLabel>
#include <QPainterPath>
#include <QPushButton>
#include <QShowEvent>
#include <QUrl>
#include <QVBoxLayout>
#include <algorithm>
#include <cmath>

namespace {
using namespace Qt::StringLiterals;
using namespace snow_shot::codex;
namespace visual = snow_shot::codex::style;

class Cover final : public QWidget {
  public:
    explicit Cover(QWidget* parent) : QWidget(parent) {
        setMinimumHeight(146);
        setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Fixed);
    }

  protected:
    void paintEvent(QPaintEvent*) override {
        QPainter p(this);
        p.setRenderHint(QPainter::Antialiasing);
        const auto outer = QRectF(rect());
        QPainterPath mask;
        mask.addRoundedRect(outer, 19, 19);
        p.setClipPath(mask);
        QLinearGradient g(0, 0, width(), height() * 0.6);
        g.setColorAt(0, QColor("#0c203b"));
        g.setColorAt(.57, QColor("#173b56"));
        g.setColorAt(1, QColor("#09585e"));
        p.fillRect(rect(), g);
        const qreal scale = std::clamp(width() / 690., .7, 1.16);
        p.save();
        p.translate(width() - 120 * scale, height() / 2.);
        p.scale(scale, scale);
        for (int y = -120; y < 121; y += 13) {
            for (int x = -195; x < 180; x += 13) {
                p.setPen(QPen(QColor(179, 236, 241, qBound(5, (x + 205) / 3, 60)), 1.4));
                p.drawPoint(QPointF(x, y));
            }
        }
        p.setBrush(Qt::NoBrush);
        for (int i = 0; i < 26; ++i) {
            const qreal f = i / 25.0;
            QPainterPath curve;
            curve.moveTo(-355, 150 + f * 55);
            curve.cubicTo(-130, -78 + f * 174, -68, 152 - f * 115, 190, -165 + f * 175);
            p.setPen(QPen(QColor(103, 232, 209, 25 + i * 3), .95));
            p.drawPath(curve);
        }
        const QRectF frame(-67, -43, 134, 86);
        p.fillRect(frame, QColor(8, 29, 55, 119));
        p.setPen(QPen(QColor(180, 238, 242, 121), 1));
        p.drawRect(frame);
        for (const QPointF point :
             {frame.topLeft(), frame.topRight(), frame.bottomLeft(), frame.bottomRight()}) {
            p.setPen(QPen(QColor("#d9fffb"), 1.65, Qt::SolidLine, Qt::RoundCap));
            p.drawLine(point, point + QPointF(point.x() < 0 ? 11 : -11, 0));
            p.drawLine(point, point + QPointF(0, point.y() < 0 ? 11 : -11));
            p.fillRect(QRectF(point - QPointF(2, 2), QSizeF(4, 4)), QColor("#85ebd9"));
        }
        visual::mark(p, {-24, -24, 48, 48}, true);
        p.restore();
    }
};
QLabel* label(QWidget* parent, int px, QFont::Weight weight = QFont::Normal) {
    auto* l = new QLabel(parent);
    l->setTextFormat(Qt::PlainText);
    l->setFont(visual::font(px, weight));
    l->setWordWrap(true);
    l->setAlignment(Qt::AlignLeft | Qt::AlignVCenter);
    return l;
}
QPushButton* action(QWidget* parent, const QString& key) {
    auto* b = new QPushButton(parent);
    b->setObjectName(key);
    b->setCursor(Qt::PointingHandCursor);
    b->setFont(visual::font(13, QFont::Medium));
    b->setMinimumHeight(32);
    return b;
}
void showLicenses() {
    const QDir base(QCoreApplication::applicationDirPath());
    const auto path = base.absoluteFilePath(u"../Resources/snow-shot/licenses"_s);
    if (QFileInfo::exists(path))
        QDesktopServices::openUrl(QUrl::fromLocalFile(path));
}
} // namespace

class ToolTile final : public QAbstractButton {
  public:
    ToolTile(Tool tool, QWidget* parent) : QAbstractButton(parent), m_tool(tool) {
        setObjectName(tool == Tool::Codex ? u"shotDefaultCodex"_s : u"shotDefaultAntigravity"_s);
        setText(toolName(tool));
        setCheckable(true);
        setCursor(Qt::PointingHandCursor);
        setFocusPolicy(Qt::StrongFocus);
        setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Fixed);
        setFixedHeight(83);
    }
    void present(bool available, bool checked, const QString& status) {
        m_detail = status;
        setEnabled(available);
        setChecked(checked);
        setAccessibleName(text() + u" · "_s + m_detail);
        setToolTip(accessibleName());
        update();
    }
    QSize sizeHint() const override {
        return {196, 83};
    }

  protected:
    void paintEvent(QPaintEvent*) override {
        const bool night = visual::dark(this);
        QPainter p(this);
        p.setRenderHint(QPainter::Antialiasing);
        const auto accent = visual::accent(night);
        const bool highlight = isChecked() || hasFocus() || (underMouse() && isEnabled());
        p.setPen(QPen(highlight ? accent : visual::border(night),
                      isChecked() || hasFocus() ? 1.6 : 1.0));
        p.setBrush(isChecked() ? visual::wash(night) : visual::paper(night));
        p.drawRoundedRect(QRectF(rect()).adjusted(1, 1, -1, -1), 14, 14);
        if (!isEnabled())
            p.setOpacity(0.62);
        const int side = width() < 216 ? 24 : 33;
        visual::toolIcon(p, {16., (height() - side) / 2., qreal(side), qreal(side)}, m_tool, night);
        const int x = side + 28, available = std::max(10, width() - x - 38);
        p.setFont(visual::font(width() < 220 ? 14 : 16, QFont::DemiBold));
        p.setPen(visual::ink(night));
        p.drawText(QRect(x, 16, available, 24), Qt::AlignLeft | Qt::AlignVCenter,
                   p.fontMetrics().elidedText(text(), Qt::ElideRight, available));
        p.setFont(visual::font(12));
        p.setPen(isChecked() ? accent : visual::muted(night));
        p.drawText(QRect(x, 42, width() - x - 10, 22), Qt::AlignLeft | Qt::AlignVCenter,
                   p.fontMetrics().elidedText(m_detail, Qt::ElideRight, width() - x - 10));
        if (isEnabled()) {
            const QPointF c(width() - 24., height() / 2.);
            p.setBrush(isChecked() ? accent : Qt::transparent);
            p.setPen(QPen(isChecked() ? accent : visual::muted(night), 1.2));
            p.drawEllipse(c, 8., 8.);
            if (isChecked()) {
                p.setPen(QPen(night ? visual::paper(true) : Qt::white, 1.8, Qt::SolidLine,
                              Qt::RoundCap));
                p.drawLine(c + QPointF(-3.6, 0), c + QPointF(-1, 2.5));
                p.drawLine(c + QPointF(-1, 2.5), c + QPointF(3.6, -2.4));
            }
        }
    }

  private:
    Tool m_tool;
    QString m_detail;
};

namespace {
class SourceSwitch final : public QCheckBox {
  public:
    using QCheckBox::QCheckBox;
    QSize sizeHint() const override {
        return {52, 32};
    }

  protected:
    bool hitButton(const QPoint& p) const override {
        return rect().contains(p);
    }
    void paintEvent(QPaintEvent*) override {
        QPainter p(this);
        p.setRenderHint(QPainter::Antialiasing);
        const bool night = visual::dark(this);
        p.setPen(Qt::NoPen);
        p.setBrush(isChecked() ? visual::accent(night) : QColor(night ? "#526377" : "#afbdcb"));
        const auto b = QRectF(4, 4, 44, 24);
        p.drawRoundedRect(b, 12, 12);
        p.setBrush(Qt::white);
        p.drawEllipse(QPointF(isChecked() ? 36. : 16., 16), 9.5, 9.5);
        if (hasFocus()) {
            p.setBrush(Qt::NoBrush);
            p.setPen(QPen(visual::accent(night), 1));
            p.drawRoundedRect(b.adjusted(-3, -3, 3, 3), 15, 15);
        }
    }
};
} // namespace

ShotSettingsPage::ShotSettingsPage(QString shortcut, bool about, QWidget* parent, Detection detect)
    : QScrollArea(parent), m_shortcut(std::move(shortcut)), m_about(about),
      m_detect(std::move(detect)) {
    setObjectName(about ? u"shotAbout"_s : u"shotDelivery"_s);
    setWidgetResizable(true);
    setFrameShape(QFrame::NoFrame);
    setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    setAutoFillBackground(false);
    viewport()->setAutoFillBackground(false);
    m_body = new QWidget;
    setWidget(m_body);
    m_body->setAutoFillBackground(false);
    auto* layout = new QVBoxLayout(m_body);
    layout->setContentsMargins(26, 23, 26, 18);
    layout->setSpacing(0);
    auto* cover = new Cover(m_body);
    auto* inner = new QVBoxLayout(cover);
    inner->setContentsMargins(26, 20, 18, 20);
    inner->setSpacing(12);
    inner->addStretch();
    auto* title = label(cover, 28, QFont::DemiBold);
    title->setText(QStringLiteral("Codex Shot"));
    title->setStyleSheet(QStringLiteral("color:#ffffff;background:transparent"));
    title->setWordWrap(false);
    inner->addWidget(title);
    m_primary = action(cover, u"shotCapture"_s);
    m_primary->setMinimumHeight(35);
    inner->addWidget(m_primary, 0, Qt::AlignLeft);
    inner->addStretch();
    layout->addWidget(cover);
    layout->addSpacing(18);
    auto* header = new QHBoxLayout;
    m_heading = label(m_body, 18, QFont::DemiBold);
    header->addWidget(m_heading, 1);
    m_rescan = action(m_body, u"shotRescan"_s);
    header->addWidget(m_rescan);
    layout->addLayout(header);
    m_hint = label(m_body, 13);
    layout->addWidget(m_hint);
    layout->addSpacing(16);
    if (!about) {
        auto* tiles = new QHBoxLayout;
        tiles->setSpacing(13);
        m_codex = new ToolTile(Tool::Codex, m_body);
        m_antigravity = new ToolTile(Tool::Antigravity, m_body);
        tiles->addWidget(m_codex, 1);
        tiles->addWidget(m_antigravity, 1);
        layout->addLayout(tiles);
        for (auto* tile : {m_codex, m_antigravity}) {
            connect(tile, &QAbstractButton::clicked, this, [this, tile] {
                setPreferredTool(tile == m_codex ? Tool::Codex : Tool::Antigravity);
                rescan();
            });
        }
    }
    layout->addSpacing(21);
    auto* divider = new QFrame(m_body);
    divider->setObjectName(u"shotDivider"_s);
    divider->setFixedHeight(1);
    layout->addWidget(divider);
    layout->addSpacing(18);
    auto* contextRow = new QHBoxLayout;
    auto* group = new QVBoxLayout;
    group->setSpacing(6);
    m_context = label(m_body, 15, QFont::DemiBold);
    m_privacy = label(m_body, 13);
    group->addWidget(m_context);
    group->addWidget(m_privacy);
    contextRow->addLayout(group, 1);
    if (!about) {
        m_share = new SourceSwitch(m_body);
        m_share->setFixedSize(m_share->sizeHint());
        m_share->setObjectName(u"shotShareSource"_s);
        m_share->setCursor(Qt::PointingHandCursor);
        connect(m_share, &QCheckBox::clicked, this, [](bool enabled) { setShareSource(enabled); });
        contextRow->addWidget(m_share);
        contextRow->setSpacing(24);
    }
    layout->addLayout(contextRow);
    layout->addSpacing(22);
    auto* links = new QHBoxLayout;
    links->setSpacing(10);
    m_keys = action(m_body, u"shotShortcutSettings"_s);
    m_permissions = action(m_body, u"shotPermissions"_s);
    links->addWidget(m_keys);
    links->addWidget(m_permissions);
    links->addStretch();
    layout->addLayout(links);
    layout->addStretch();
    if (about) {
        m_rescan->hide();
        m_permissions->hide();
        connect(m_keys, &QPushButton::clicked, this, showLicenses);
    } else {
        connect(m_rescan, &QPushButton::clicked, this, &ShotSettingsPage::rescan);
        connect(m_permissions, &QPushButton::clicked, this,
                &ShotSettingsPage::permissionsRequested);
        connect(m_keys, &QPushButton::clicked, this, &ShotSettingsPage::shortcutsRequested);
    }
    connect(m_primary, &QPushButton::clicked, this, &ShotSettingsPage::captureRequested);
    theme();
    renderLabels();
}

void ShotSettingsPage::setShortcut(const QString& shortcut) {
    m_shortcut = shortcut;
    m_primary->setText(m_shortcut.isEmpty() ? tr("Start capture")
                                            : tr("Start capture    %1").arg(m_shortcut));
    m_primary->setAccessibleName(m_primary->text());
}

void ShotSettingsPage::renderLabels() {
    setShortcut(m_shortcut);
    if (m_about) {
        m_heading->setText(tr("Version %1").arg(QCoreApplication::applicationVersion()));
        m_hint->setText(tr("Capture, annotate and send a selection to your AI tool."));
        m_context->setText(tr("Open source"));
        m_privacy->setText(tr(
            "GPL-3.0-or-later · Includes third-party components under their respective licenses."));
        m_keys->setText(tr("Licenses and credits"));
        return;
    }
    m_heading->setText(tr("Default AI tool"));
    m_rescan->setText(tr("Scan again"));
    m_context->setText(tr("Include the source app"));
    m_privacy->setText(tr("Include the app name and identifier with the screenshot. Change or hide "
                          "them before sending."));
    m_share->setAccessibleName(m_context->text());
    m_share->setAccessibleDescription(m_privacy->text());
    m_keys->setText(tr("Keyboard shortcuts"));
    m_permissions->setText(tr("App permissions"));
    rescan();
}
void ShotSettingsPage::rescan() {
    if (m_about)
        return;
    m_apps = m_detect();
    const auto active = chooseTool(m_apps, preferredTool());
    for (auto* tile : {m_codex, m_antigravity}) {
        const auto tool = tile == m_codex ? Tool::Codex : Tool::Antigravity;
        const bool found = std::any_of(m_apps.cbegin(), m_apps.cend(),
                                       [&](const auto& i) { return i.tool == tool; });
        tile->present(found, found && active == tool,
                      !found           ? tr("Not installed")
                      : active == tool ? (active == preferredTool() ? tr("Default") : tr("In use"))
                                       : tr("Installed"));
    }
    m_share->setChecked(shareSource());
    m_hint->setText(
        m_apps.isEmpty()
            ? tr("Install Codex or Antigravity. Local screenshot tools are always available.")
        : m_apps.size() == 1
            ? tr("Only %1 was found. Install the other app to switch when capturing.")
                  .arg(toolName(active))
            : tr("Each capture starts here. Switch tools in the capture bar for a single send."));
}
void ShotSettingsPage::theme() {
    const auto night = visual::dark(this);
    const auto c = visual::ink(night).name();
    const auto muted = visual::muted(night).name();
    const auto line = visual::border(night).name();
    for (auto* l : {m_heading, m_context})
        l->setStyleSheet(u"color:%1;background:transparent"_s.arg(c));
    for (auto* l : {m_hint, m_privacy})
        l->setStyleSheet(u"color:%1;background:transparent"_s.arg(muted));
    m_body->findChild<QFrame*>(u"shotDivider"_s)->setStyleSheet(u"background:%1"_s.arg(line));
    const auto buttons =
        u"QPushButton{color:%1;padding:0 12px;border-radius:9px;border:1px solid "
        u"%2;background:transparent}"
        "QPushButton:hover{background:%3}QPushButton:focus{border:1px solid %4}"_s.arg(
            c, line, visual::wash(night).name(), visual::accent(night).name());
    m_keys->setStyleSheet(buttons);
    m_permissions->setStyleSheet(buttons);
    m_rescan->setStyleSheet(
        u"QPushButton{color:%1;border:1px solid transparent;padding:0 9px;border-radius:8px;}"
        "QPushButton:hover{background:%2}QPushButton:focus{border-color:%1}"_s.arg(
            visual::accent(night).name(), visual::wash(night).name()));
    m_primary->setStyleSheet(
        QStringLiteral("QPushButton{color:#103942;background:#9cf1de;border:1px solid "
                       "transparent;padding:0 16px;border-radius:10px;}"
                       "QPushButton:hover{background:#bcfaed}QPushButton:focus{border-color:white}"
                       "QPushButton:pressed{background:#70dbc9}"));
}
void ShotSettingsPage::showEvent(QShowEvent* event) {
    QScrollArea::showEvent(event);
    rescan();
}
void ShotSettingsPage::changeEvent(QEvent* event) {
    QScrollArea::changeEvent(event);
    if (!m_keys)
        return;
    if (event->type() == QEvent::LanguageChange)
        renderLabels();
    if (event->type() == QEvent::PaletteChange || event->type() == QEvent::ApplicationPaletteChange)
        theme();
    if (event->type() == QEvent::ActivationChange && isActiveWindow())
        rescan();
}
