// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once

#include "snow_shot/app/edition.h"
#include "snow_shot/presentation/components/icons/snowshoticons.h"

#include "icon_renderer.h"

#include <QPixmap>
#include <QPainter>
#include <QApplication>

namespace snow_shot::presentation::icons {
inline constexpr qreal kWordmarkAspectRatio = app::edition::isMini ? 142.0 / 17.0 : 100.0 / 17.0;

[[nodiscard]] inline QPixmap renderBrandWordmark(int logicalHeight, const QColor& color,
                                                 qreal devicePixelRatio) {
    if (logicalHeight <= 0 || !color.isValid()) {
        return {};
    }
    QFont face = QApplication::font();
    face.setPixelSize(std::max(12, logicalHeight));
    face.setWeight(QFont::DemiBold);
    const auto name = app::edition::productName();
    const QFontMetrics metrics(face);
    const int w = metrics.horizontalAdvance(name) + 4;
    const int h = metrics.height() + 4;
    QPixmap result(qCeil(w * devicePixelRatio), qCeil(h * devicePixelRatio));
    result.setDevicePixelRatio(devicePixelRatio);
    result.fill(Qt::transparent);
    QPainter painter(&result);
    painter.setRenderHint(QPainter::TextAntialiasing);
    painter.setFont(face);
    painter.setPen(color);
    painter.drawText(QRect(0, 0, w, h), Qt::AlignCenter, name);
    return result;
}
} // namespace snow_shot::presentation::icons
