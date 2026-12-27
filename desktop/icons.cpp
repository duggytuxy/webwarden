#include "window.h"
#include <QPainter>
#include <QPainterPath>

// Draw only the fixed interface symbols. The window does not load an SVG engine.
QIcon Window::icon(const QString &key, QString color) {
    // Only fixed chrome artwork is shared between redraws of this window.
    if (color.isEmpty()) color = ink;
    const auto id = std::make_pair(key, color);
    const auto cached = glyphs.constFind(id);
    if (cached != glyphs.cend()) return cached.value();
    if (key=="orbit") return QIcon(orbit);
    QPixmap tile(72,72);
    tile.fill(Qt::transparent);
    const QColor tint(color);
    QPainter p(&tile);
    p.setRenderHint(QPainter::Antialiasing);
    p.scale(3,3);
    p.setPen(QPen(tint,1.65,Qt::SolidLine,Qt::RoundCap,Qt::RoundJoin));
    if (key=="home") {
        p.drawPolygon(QPolygon{{3,10},{12,3},{21,10},{21,21},{15,21},{15,14},{9,14},{9,21},{3,21}});
    } else if (key=="back" || key=="next" || key=="arrow") {
        if (key=="next") { p.translate(24,0); p.scale(-1,1); }
        p.drawLine(4,12,20,12); p.drawPolyline(QPolygon{{11,5},{4,12},{11,19}});
    } else if (key=="vertical" || key=="horizontal") {
        p.drawRect(3,5,18,14);
        if (key=="vertical") {p.drawLine(10,5,10,19);p.drawLine(5,9,7,9);p.drawLine(5,13,7,13);}
        else {p.drawLine(3,10,21,10);p.drawLine(10,5,10,10);p.drawLine(16,5,16,10);}
    } else if (key=="close") {
        p.drawLine(8,8,16,16);p.drawLine(16,8,8,16);
    } else if (key=="add") {
        p.drawLine(4,12,20,12);p.drawLine(12,4,12,20);
    } else if (key=="search") {
        p.drawEllipse(3,3,14,14);p.drawLine(15,15,21,21);
    } else if (key=="dns") {
        p.drawEllipse(2,2,20,20);p.drawEllipse(7,2,10,20);p.drawLine(2,12,22,12);
    } else if (key=="container") {
        p.drawPolygon(QPolygon{{3,7},{12,2},{21,7},{21,17},{12,22},{3,17}});
        p.drawPolyline(QPolygon{{3,7},{12,12},{21,7}});p.drawLine(12,12,12,22);p.drawLine(8,4,17,9);
    } else if (key=="shield") {
        QPainterPath path;
        path.moveTo(12,2);path.quadTo(16,5,21,6);path.quadTo(21,17,12,22);
        path.quadTo(3,17,3,6);path.quadTo(8,5,12,2);p.drawPath(path);
        p.drawPolyline(QPolygon{{8,11},{11,14},{16,9}});
    } else if (key=="check") {
        p.drawPolyline(QPolygon{{4,12},{9,17},{20,6}});
    } else if (key=="menu" || key=="options") {
        for (int y : {6,12,18}) {
            p.drawLine(4,y,20,y);
            if (key=="options") {p.setBrush(QColor(paper));p.drawEllipse(QPoint(y==12?9:15,y),2,2);}
        }
    } else if (key=="mail") {
        p.drawRect(3,5,18,14);p.drawPolyline(QPolygon{{3,6},{12,13},{21,6}});
    } else if (key=="agenda") {
        p.drawRect(3,5,18,16);p.drawLine(8,3,8,7);p.drawLine(16,3,16,7);p.drawLine(3,10,21,10);
        p.drawLine(8,14,10,14);p.drawLine(14,14,16,14);p.drawLine(8,17,10,17);
    } else if (key=="music") {
        p.drawPolyline(QPolygon{{9,17},{9,6},{20,3},{20,15}});
        p.drawEllipse(3,14,6,6);p.drawEllipse(14,12,6,6);
    } else if (key=="notes") {
        p.drawPolygon(QPolygon{{4,3},{20,3},{20,15},{14,21},{4,21}});
        p.drawPolyline(QPolygon{{14,21},{14,15},{20,15}});p.drawLine(8,8,16,8);p.drawLine(8,12,12,12);
    } else if (key=="journal") {
        p.drawRect(5,5,16,15);p.drawPolyline(QPolygon{{5,20},{2,20},{2,9},{5,9}});
        p.drawRect(8,8,4,4);p.drawLine(15,8,18,8);p.drawLine(15,12,18,12);p.drawLine(8,16,17,16);
    } else if (key=="light") {
        p.drawEllipse(7,7,10,10);p.translate(12,12);
        for (int i=0;i<8;++i) {p.drawLine(0,8,0,10);p.rotate(45);}
    } else if (key=="dark") {
        QPainterPath path;
        path.moveTo(10,2); path.cubicTo(-6,9,10,31,21,13); path.cubicTo(13,16,8,9,10,2);p.drawPath(path);
    } else if (key=="system") {
        p.drawRect(2,4,20,13);p.drawLine(12,17,12,21);p.drawLine(8,21,16,21);
    } else {
        p.drawPolygon(QPolygon{{2,20},{12,3},{22,20}});
        p.drawLine(12,10,12,14);p.drawPoint(12,17);
    }
    p.end();
    const QIcon result(tile);
    if (glyphs.size() < 48) glyphs.insert(id, result);
    return result;
}
