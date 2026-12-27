#pragma once

#include "session.h"
#include <QIcon>
#include <QJsonObject>
#include <QMap>
#include <QWidget>
#include <array>
#include <functional>
#include <utility>
#include <vector>

class QLabel;
class QLineEdit;
class QPushButton;
class QVBoxLayout;

struct Tab {
    int id, context;
    std::vector<int> history;
    int position = 0;
    int site() const { return history.at(position); }
    int box() const { return context == 3 ? id + 3 : context + 1; }
};

class Window final : public QWidget {
public:
    Window();
    ~Window() override;

private:
    // Only the controller can confirm the selected document and its policy.
    Session session;
    Snapshot view{};
    std::vector<Tab> tabs{{1,0,{-1}}, {2,1,{0}}, {3,2,{1}}, {4,2,{2}}};
    int active = 0, serial = 4;
    QMap<int, QString> names;
    bool pending = true, failed = false, drawing = false;
    bool vertical = false, automatic = false, french = true, dark = false;
    int theme = 2, protocol = 0, provider = 0;
    QString panel, scope = "tab", focus, opener;
    std::array<QJsonObject, 2> dictionary;
    QPixmap orbit;
    QMap<std::pair<QString, QString>, QIcon> glyphs;
    QVBoxLayout *root;
    QWidget *page = nullptr;
    QString ink, muted, green, surface, accent, edge, paper, amber, red;

    Tab &current() { return tabs.at(active); }
    QString text(const QString &key) const;
    QString boxName(const Tab &) const;
    QString address() const;
    QIcon icon(const QString &, QString color = {});
    QLabel *label(const QString &, const QString &role = {}, bool wrap = false);
    QPushButton *button(const QString &id, const QString &caption, const QString &glyph,
                        const QString &role, std::function<void()> action,
                        const QString &visible = {}, const QString &color = {});
    void issue(const QString &command);
    void add(int site, int context);
    void closeTab(int index);
    void select(int index);
    void navigate(int site, int position = -1);
    void toggle(const QString &target, const QString &source);
    void dismiss();
    void redraw();
    void paletteForTheme();
    QWidget *tabStrip(bool side);
    QWidget *toolbar();
    QWidget *content();
    QWidget *drawer();
    QWidget *shortcuts();
    void settingChoices(QVBoxLayout *, const QString &target);
    void displaySettings(QVBoxLayout *);
    void displayContainers(QVBoxLayout *);
    void displayShield(QVBoxLayout *);
    void keyPressEvent(QKeyEvent *) override;
    void resizeEvent(QResizeEvent *) override;
};
