// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once

#include "shotcontext.h"
#include <QApplication>
#include <QFontDatabase>
#include <QPainter>
#include <QPainterPath>
#include <QWidget>

namespace snow_shot::codex::style {
inline bool dark(const QWidget* widget) {
    return widget->palette().color(QPalette::Window).lightness() < 128;
}
inline QColor ink(bool night) {
    return QColor(night ? "#edf6fc" : "#14263d");
}
inline QColor muted(bool night) {
    return QColor(night ? "#a6b8c6" : "#53687e");
}
inline QColor accent(bool night) {
    return QColor(night ? "#6ce3d3" : "#00766f");
}
inline QColor wash(bool night) {
    return QColor(night ? "#183f43" : "#dff4f1");
}
inline QColor border(bool night) {
    return QColor(night ? "#34445a" : "#dee5ee");
}
inline QColor paper(bool night) {
    return QColor(night ? "#202b39" : "#ffffff");
}

inline QFont font(int px, QFont::Weight weight = QFont::Normal) {
    auto f = QApplication::font();
    f.setPixelSize(px);
    f.setWeight(weight);
    return f;
}
inline void mark(QPainter& p, QRectF box, bool inverse = false) {
    p.save();
    p.setRenderHint(QPainter::Antialiasing);
    p.translate(box.topLeft());
    p.scale(box.width() / 32., box.height() / 32.);
    QLinearGradient gradient(0, 0, 30, 32);
    gradient.setColorAt(0, QColor("#28527c"));
    gradient.setColorAt(1, QColor("#0d203b"));
    p.setBrush(inverse ? QBrush(QColor(255, 255, 255, 24)) : QBrush(gradient));
    p.setPen(Qt::NoPen);
    p.drawRoundedRect(QRectF(0, 0, 32, 32), 8.4, 8.4);
    p.setBrush(Qt::NoBrush);
    p.setPen(QPen(QColor("#f1f9ff"), 2.3, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
    QPainterPath q;
    q.moveTo(7, 13);
    q.lineTo(7, 9);
    q.quadTo(7, 7, 9, 7);
    q.lineTo(14, 7);
    q.moveTo(25, 19);
    q.lineTo(25, 23);
    q.quadTo(25, 25, 23, 25);
    q.lineTo(18, 25);
    q.moveTo(10, 13);
    q.lineTo(14, 17);
    q.lineTo(10, 21);
    p.drawPath(q);
    p.setPen(QPen(QColor("#62e4d0"), 2.4, Qt::SolidLine, Qt::RoundCap));
    p.drawLine(QPointF(16.5, 21), QPointF(20, 21));
    p.drawLine(QPointF(19, 7), QPointF(25, 7));
    p.drawLine(QPointF(25, 7), QPointF(25, 13));
    p.drawLine(QPointF(18.7, 13.3), QPointF(24.5, 7.5));
    p.restore();
}

// Small, original destination marks keep the controls legible at toolbar sizes.
inline void toolIcon(QPainter& p, QRectF box, Tool tool, bool night) {
    p.save();
    p.setRenderHint(QPainter::Antialiasing);
    p.translate(box.topLeft());
    p.scale(box.width() / 24., box.height() / 24.);
    if (tool == Tool::Codex) {
        p.setPen(Qt::NoPen);
        p.setBrush(night ? QColor("#93d0ff") : QColor("#2164ba"));
        p.drawRoundedRect(QRectF(1, 1, 22, 22), 7, 7);
        p.setBrush(Qt::NoBrush);
        p.setPen(QPen(night ? QColor("#132a4a") : QColor("#ffffff"), 2, Qt::SolidLine, Qt::RoundCap,
                      Qt::RoundJoin));
        p.drawLine(QPointF(6, 8), QPointF(10, 12));
        p.drawLine(QPointF(10, 12), QPointF(6, 16));
        p.drawLine(QPointF(12.7, 16), QPointF(18, 16));
    } else {
        QLinearGradient g(1, 5, 23, 20);
        g.setColorAt(0, QColor("#006da3"));
        g.setColorAt(.42, QColor("#357bea"));
        g.setColorAt(.67, QColor("#9671dd"));
        g.setColorAt(1, QColor("#df6957"));
        p.setPen(QPen(g, 3.7, Qt::SolidLine, Qt::RoundCap));
        p.setBrush(Qt::NoBrush);
        QPainterPath path;
        path.moveTo(2.5, 19.2);
        path.cubicTo(7.8, 18, 7.8, 4, 12, 4);
        path.cubicTo(16.2, 4, 16.2, 18, 21.5, 19.2);
        p.drawPath(path);
    }
    p.restore();
}
} // namespace snow_shot::codex::style
