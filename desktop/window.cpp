#include "window.h"
#include <QApplication>
#include <QFile>
#include <QJsonDocument>
#include <QKeyEvent>
#include <QLabel>
#include <QLineEdit>
#include <QPainter>
#include <QPainterPath>
#include <QTextDocument>
#include <limits>
#include <QPushButton>
#include <QRegularExpression>
#include <QResizeEvent>
#include <QScreen>
#include <QSignalBlocker>
#include <QScrollArea>
#include <QScrollBar>
#include <QStyleHints>
#include <QVBoxLayout>
#include <algorithm>

namespace {
const QStringList sites{"journal","mail","agenda","music","notes","suspicious","malicious","disclosure"};
const QStringList hosts{"journal.example","mail.example","agenda.example","studio.example",
                        "notes.example","review.example","malware.example","transfer.example"};
const QStringList boxes{"standard","personal","work","isolated"};
const QStringList levels{"pause","essential","balanced","enhanced"};
const QStringList dns{"system","DoT","DoH","DoQ"};
const QStringList themes{"light","dark","system"};
const QStringList boxSources{"tab","site","container","profile"};
const QStringList sourceText{"tabScope","siteScope","container","profile"};
const QStringList providers{"Alto","Cirrus","Nacre"};
const QStringList finishes{"#2364c3","#7542ce","#b4531b","#b9296c","#00865d"};
const QStringList tints{"#e6f1ff","#efeaff","#fff0de","#fce9f3","#e2f8ee"};

QBoxLayout *box(QWidget *parent, bool row, int x = 0, int y = 0, int space = 6) {
    auto *layout = new QBoxLayout(row ? QBoxLayout::LeftToRight : QBoxLayout::TopToBottom, parent);
    layout->setContentsMargins(x,y,x,y);
    layout->setSpacing(space);
    return layout;
}

QScrollArea *scrollPanel(QWidget *widget, bool horizontal = false) {
    auto *area = new QScrollArea;
    area->setFrameShape(QFrame::NoFrame);
    area->setWidgetResizable(true);
    area->setWidget(widget);
    if (horizontal) area->setVerticalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    else area->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    return area;
}

// Render only the fixed, validated palette frame from WardenCore. No image
// decoder, markup, script or untrusted geometry enters the desktop process.
class Scene final : public QWidget {
    QImage image;
public:
    explicit Scene(const QByteArray &pixels) : image(350,100,QImage::Format_RGB32) {
        setObjectName("coreScene");
        setFixedHeight(200);
        static const QRgb palette[] = {
            0xff7cc5c7,0xff97d2c7,0xffb7ddc7,0xffdfe8bf,0xfffff4c7,0xffffdfa2,
            0xffb6d7bc,0xff8ebfb0,0xff6caaa2,0xff508e8b,0xff387674,0xff245e5d,
            0xff0f4543,0xff082f32,0xff55adab,0xff88cfc0
        };
        if (image.isNull() || pixels.size()!=35000) { image=QImage(); return; }
        for (int y=0;y<image.height();++y) {
            auto *row=reinterpret_cast<QRgb *>(image.scanLine(y));
            for (int x=0;x<image.width();++x) {
                const int index=pixels[y*image.width()+x]-'A';
                if (index<0 || index>=16) { image=QImage(); return; }
                row[x]=palette[index];
            }
        }
    }

    void paintEvent(QPaintEvent *) override {
        if (image.isNull()) return;
        QPainter paint(this);
        paint.setRenderHint(QPainter::Antialiasing);
        paint.setRenderHint(QPainter::SmoothPixmapTransform);
        QPainterPath clip;
        clip.addRoundedRect(QRectF(rect()),16,16);
        paint.setClipPath(clip);
        paint.drawImage(rect(),image);
    }
};

class Artwork final : public QWidget {
    QPixmap mark;
    QColor foreground;
public:
    Artwork(const QPixmap &logo, const QColor &color) : mark(logo), foreground(color) {
        setFixedHeight(218);
        setAccessibleName("WEBwarden");
    }
    void paintEvent(QPaintEvent *) override {
        QPainter p(this);
        p.setRenderHint(QPainter::Antialiasing);
        p.translate(width()/2.,0);
        p.scale(std::min(1.,width()/368.),1.);
        p.setPen(QColor(48,143,110,52));
        for (int angle : {-19,24}) {
            p.save();
            p.translate(0,76);
            p.rotate(angle);
            p.drawEllipse(QPointF(0,0),angle<0 ? 123 : 99,45);
            p.restore();
        }
        p.setPen(Qt::NoPen);
        p.setBrush(QColor("#eba747")); p.drawEllipse(98,36,9,9);
        p.setBrush(QColor("#109675")); p.drawEllipse(-113,91,7,7);
        p.setBrush(QColor("#51c9a7")); p.drawEllipse(76,129,6,6);
        p.setRenderHint(QPainter::SmoothPixmapTransform);
        p.drawPixmap(-76,0,152,152,mark);
        QFont regular = font();
        regular.setPixelSize(60);
        regular.setLetterSpacing(QFont::AbsoluteSpacing,-3);
        QFont bold = regular;
        bold.setWeight(QFont::Bold);
        const int first = QFontMetrics(bold).horizontalAdvance("WEB");
        const int left = -(first+QFontMetrics(regular).horizontalAdvance("warden"))/2;
        p.setFont(bold); p.setPen(foreground);
        p.drawText(left,204,"WEB");
        p.setFont(regular);
        p.drawText(left+first,204,"warden");
    }
};
} // namespace

Window::Window() : session(this), root(new QVBoxLayout(this)) {
    root->setContentsMargins(0,0,0,0);
    setWindowTitle("WEBwarden 0.0.1");
    setMinimumSize(700,460);
    resize(QSize(1440,900).boundedTo(screen()->availableGeometry().size()-QSize(40,80)));
    for (int i = 0; i < 2; ++i) {
        QFile file(i ? ":/window/fr.json" : ":/window/en.json");
        if (file.open(QFile::ReadOnly)) dictionary[i] = QJsonDocument::fromJson(file.readAll()).object();
    }
    orbit = QPixmap(":/window/orbit.png").scaled(320,320,Qt::KeepAspectRatio,Qt::SmoothTransformation);
    if (orbit.isNull() || dictionary[0].isEmpty() || dictionary[0].keys()!=dictionary[1].keys()) {
        failed = true;
        root->addWidget(new QLabel("WEBwarden 0.0.1"));
        return;
    }
    setWindowIcon(QIcon(orbit));
    connect(qApp->styleHints(), &QStyleHints::colorSchemeChanged, this, [this] {
        if (theme == 2 && !pending) redraw();
    });
    session.lost = [this] {
        failed = true;
        pending = false;
        view = {};
        names.clear();
        redraw();
    };
    session.received = [this](const Snapshot &result) {
        view = result;
        pending = false;
        redraw();
    };
    redraw();
    session.start();
}

Window::~Window() { session.stop(); }

QString Window::text(const QString &key) const {
    return dictionary[french].value(key).toString(key);
}

QString Window::boxName(const Tab &tab) const {
    return names.value(tab.box(), text(boxes[tab.context]) +
                       (tab.context == 3 ? " " + QString::number(tab.id) : QString()));
}

QString Window::address() const {
    return view.site < 0 ? "webwarden://home" : hosts[view.site];
}

void Window::issue(const QString &command) {
    pending = true;
    if (page) page->setEnabled(false);
    if (!session.send(command,current().id,current().site(),current().context)) {
        session.stop();
        session.lost();
    }
}

void Window::add(int site, int context) {
    if (tabs.size() >= 12 || serial >= std::numeric_limits<int>::max()-3) { panel = "limit"; redraw(); return; }
    tabs.push_back({++serial,context,{site}});
    active = int(tabs.size())-1;
    panel.clear();
    issue(QString("open %1 %2").arg(site).arg(context));
}

void Window::closeTab(int index) {
    if (tabs.size()==1 && serial>=std::numeric_limits<int>::max()-3) {
        session.stop(); session.lost(); return;
    }
    const auto tab = tabs.at(index);
    const int fallback = automatic ? 3 : 0;
    if (tab.context == 3) names.remove(tab.box());
    tabs.erase(tabs.begin()+index);
    if (tabs.empty()) tabs.push_back({++serial,fallback,{-1}});
    if (active > index || active == int(tabs.size())) --active;
    panel.clear();
    issue(QString("close %1 %2").arg(tab.id).arg(fallback));
}

void Window::select(int index) {
    active = index;
    panel.clear();
    issue("select " + QString::number(current().id));
}

void Window::navigate(int site, int position) {
    auto &tab = current();
    if (position >= 0) tab.position = position;
    else if (tab.site() != site) {
        tab.history.resize(tab.position+1);
        tab.history.push_back(site);
        if (tab.history.size() > 64) tab.history.erase(tab.history.begin());
        tab.position = int(tab.history.size())-1;
    }
    panel.clear();
    focus = "address";
    issue("navigate " + QString::number(site));
}

void Window::toggle(const QString &target, const QString &source) {
    if (panel == target) { dismiss(); return; }
    if (panel.isEmpty()) opener = source;
    panel = target;
    if (panel == "shield") scope = "tab";
    focus = "dismiss";
    redraw();
}

void Window::dismiss() {
    panel.clear();
    focus = opener;
    opener.clear();
    redraw();
}

QLabel *Window::label(const QString &caption, const QString &role, bool wrap) {
    auto *l = new QLabel;
    l->setTextFormat(Qt::PlainText);
    l->setText(caption);
    l->setWordWrap(wrap);
    l->setProperty("role",role);
    return l;
}

QPushButton *Window::button(const QString &id, const QString &caption, const QString &glyph,
                           const QString &role, std::function<void()> action,
                           const QString &visible, const QString &color) {
    auto *b = new QPushButton;
    b->setObjectName(id);
    b->setProperty("role",role);
    b->setAccessibleName(caption);
    b->setToolTip(Qt::convertFromPlainText(caption));
    b->setText(QString(visible).replace("&","&&"));
    b->setCursor(Qt::PointingHandCursor);
    if (!glyph.isEmpty()) {
        b->setIcon(icon(glyph, color));
        b->setIconSize(QSize(19,19));
    }
    connect(b,&QPushButton::clicked,this,[this,b,action=std::move(action)] {
        if (!pending && !failed && page && page->isAncestorOf(b)) {
            focus = b->objectName();
            action();
        }
    });
    return b;
}

void Window::paletteForTheme() {
    dark = theme == 1 || (theme == 2 && qApp->styleHints()->colorScheme()==Qt::ColorScheme::Dark);
    ink = dark ? "#f2faf7" : "#102f29";
    muted = dark ? "#b0c1bd" : "#546965";
    green = dark ? "#61e9b5" : "#006f52";
    const QString background = dark ? "#000000" : "#ffffff";
    // The settings symbol also paints the background inside its knobs.
    if (paper != background) glyphs.clear();
    paper = background;
    surface = dark ? "#0e1513" : "#f4f7f6";
    accent = dark ? "#0d3025" : "#e2f7ed";
    edge = dark ? "#28332f" : "#d9e7e1";
    amber = dark ? "#ffc886" : "#914707";
    red = dark ? "#ff9696" : "#af243b";
    const auto css = QString(R"(
        QWidget {background:%1;color:%2;font-size:14px;}
        QWidget#top, QWidget#side, QWidget#strip {background:%3;}
        QPushButton, QLabel {background:transparent;}
        QLabel[role=muted] {color:%4;font-size:13px;}
        QLabel[role=heading] {font-size:20px;font-weight:700;}
        QLabel[role=sub] {font-size:14px;font-weight:650;}
        QLabel[role=eyebrow] {font-size:12px;font-weight:600;color:%5;}
        QLabel[role=title] {font-size:32px;font-weight:650;}
        QLabel[role=alert] {font-size:16px;font-weight:650;color:%7;}
        QPushButton {border:1px solid transparent;border-radius:9px;padding:4px 8px;min-height:26px;}
        QPushButton[role=row], QPushButton[role=tab], QPushButton[role=current],
        QPushButton[role=address], QPushButton[role=search] {text-align:left;}
        QPushButton[role=tab], QPushButton[role=current] {font-size:13px;padding:2px 6px;}
        QPushButton[role=address], QLineEdit {border:1px solid %6;border-radius:12px;padding:5px 12px;}
        QLineEdit {font-size:14px;min-height:26px;selection-background-color:%5;selection-color:%1;}
        QPushButton[role=search] {border:1px solid %6; padding:14px 21px; border-radius:27px;
                                   background:%3; font-size:15px; color:%4;}
        QPushButton[role=current] {background:%1;font-weight:600;}
        QPushButton[role=selected], QPushButton[role=chip] {background:%8;color:%5;font-weight:650;}
        QPushButton[role=selected] {border-color:%5;}
        QPushButton[role=alert] {border-color:%7;color:%7;}
        QPushButton[role=minor] {color:%4;font-size:13px;}
        QPushButton[role=primary] {color:%1;background:%5;font-weight:650;}
        QPushButton[role=choice] {border-color:%6;}
        QPushButton:hover {border-color:%5;}
        QPushButton:focus, QLineEdit:focus {border:2px solid %5;}
        QPushButton:disabled {color:%4;}
        QScrollBar {border:none;background:%3;}
        QScrollBar:vertical {width:8px;}
        QScrollBar:horizontal {height:7px;}
        QScrollBar::handle {background:%4;border-radius:3px;min-height:20px;min-width:20px;}
        QScrollBar::add-line, QScrollBar::sub-line {width:0;height:0;}
        QToolTip {color:%2;background:%1;border:1px solid %6;padding:4px;}
    )").arg(paper,ink,surface,muted,green,edge,red,accent);
    if (styleSheet()!=css) setStyleSheet(css);
}

QWidget *Window::tabStrip(bool side) {
    const bool slim = side && width()<850;
    auto *bar = new QWidget;
    bar->setObjectName(side ? "side" : "strip");
    auto *layout = box(bar,!side,side?9:0,side?14:0,6);
    if (side) {
        bar->setFixedWidth(slim?128:224);
        layout->addWidget(label(text("tabs").toUpper()+"   "+QString::number(tabs.size()),"eyebrow"));
    }
    auto *items = new QWidget;
    items->setStyleSheet("QWidget#items{background:"+surface+";}");
    items->setObjectName("items");
    auto *list = box(items,!side);
    QPushButton *selected = nullptr;
    for (int i=0; i<int(tabs.size()); ++i) {
        const auto &tab = tabs.at(i);
        const auto site = tab.site();
        const auto title = text(site < 0 ? "newtab" : sites[site]);
        auto *tile = new QWidget;
        tile->setObjectName("tile");
        tile->setFixedSize(side ? (slim?108:204) : 192,36);
        const bool currentTab = i==active;
        tile->setStyleSheet("QWidget#tile{border:1px solid "+(currentTab?edge:surface)+
                            ";border-radius:11px;background:"+(currentTab?paper:surface)+";}");
        auto *pair = box(tile,true,1,1,0);
        const auto color = site < 0 ? ink : site < 5 ? (dark?tints[site]:finishes[site])
                                                     : site == 5 ? amber : red;
        auto *pick = button("tab"+QString::number(tab.id),title+" · #"+QString::number(tab.box())+" "+boxName(tab),
                            site<0?"orbit":sites[site],currentTab?"current":"tab",[this,i]{select(i);},
                            slim?QString():fontMetrics().elidedText(title,Qt::ElideRight,114), color);
        pick->setContextMenuPolicy(Qt::CustomContextMenu);
        connect(pick,&QWidget::customContextMenuRequested,this,[this,pick,i] {
            if (pending || failed || !page->isAncestorOf(pick)) return;
            select(i);
            panel="containers";
            focus="name";
        });
        if (currentTab) selected = pick;
        pair->addWidget(pick,1);
        auto *remove = button("close"+QString::number(tab.id),text("close")+" · "+title,
                              "close","",[this,i]{closeTab(i);},{},muted);
        remove->setFixedSize(32,32);
        pair->addWidget(remove);
        list->addWidget(tile);
    }
    list->addStretch();
    auto *area = scrollPanel(items,!side);
    area->viewport()->setObjectName("tabView");
    area->viewport()->setStyleSheet("QWidget#tabView{background:"+surface+";}");
    area->setAccessibleName(text("tabslist"));
    if (!side) {
        area->setFixedHeight(44);
        area->setMaximumWidth(int(tabs.size())*198);
    }
    layout->addWidget(area,1);
    QTimer::singleShot(0,area,[area,selected]{area->ensureWidgetVisible(selected,0,0);});
    layout->addWidget(button("add",text("newtab"),"add","row",
                             [this]{add(-1,automatic?3:0);},side && !slim?text("newtab"):QString()));
    return bar;
}

QWidget *Window::toolbar() {
    auto *bar = new QWidget;
    bar->setObjectName("toolbar");
    auto *row = box(bar,true,12,8,4);
    row->addWidget(button("flip",text("layout"),vertical?"horizontal":"vertical","",
                          [this]{vertical=!vertical;redraw();}));
    auto &tab = current();
    for (int step : {-1,1}) {
        const int to = tab.position+step;
        const QString key = step < 0 ? "back" : "next";
        const bool enabled = to>=0 && to<int(tab.history.size());
        auto *arrow = button(key,text(key),key,"",[this,to]{navigate(current().history.at(to),to);},
                             {},enabled?ink:muted);
        arrow->setEnabled(enabled);
        row->addWidget(arrow);
    }
    row->addWidget(button("home",text("home"),"home","",[this]{navigate(-1);}));
    if (view.site>=0) {
        row->addWidget(button("security",text("security"),view.risk=="none"?"dns":view.risk,"",
                              [this]{toggle("security","security");},{},
                              view.site==5?amber:view.site>5?red:muted));
    }
    auto *addr = button("address",address(),view.site<0?"orbit":"","address",
                        [this]{toggle("sites","address");},address());
    addr->setMinimumWidth(80);
    addr->setSizePolicy(QSizePolicy::Ignored,QSizePolicy::Preferred);
    row->addWidget(addr,1);
    const auto title = boxName(tab);
    const auto shortName = width() - (vertical?224:0) < 805 ? QString() : fontMetrics().elidedText(title,Qt::ElideRight,122);
    row->addWidget(button("container",text("container")+" · #"+QString::number(tab.box())+" "+title,"container","chip",
                          [this]{toggle("containers","container");},shortName,green));
    const auto state = view.risk!="none" ? view.risk : levels[view.level];
    row->addWidget(button("shield",text("netbtn")+" · "+text(state)+" · "+QString::number(view.blocked),
                          "shield",view.risk=="none"?"chip":"alert",[this]{toggle("shield","shield");},
                          QString::number(view.blocked),view.risk=="none"?green:red));
    row->addWidget(button("menu",text("menu"),"menu","",[this]{toggle("options","menu");}));
    return bar;
}

QWidget *Window::shortcuts() {
    auto *links = new QWidget;
    auto *row = box(links,true,0,0,6);
    row->addStretch();
    for (int i=0;i<5;++i) {
        auto *column = new QWidget;
        auto *stack = box(column,false);
        auto *link = button("site"+QString::number(i),text(sites[i]),sites[i],"",
                            [this,i]{navigate(i);},{},finishes[i]);
        link->setFixedSize(50,50);
        link->setIconSize(QSize(23,23));
        link->setStyleSheet("QPushButton{background:"+tints[i]+";border-radius:15px;min-height:40px;}");
        stack->addWidget(link,0,Qt::AlignHCenter);
        auto *name = label(text(sites[i]));
        name->setAlignment(Qt::AlignCenter);
        name->setStyleSheet("font-size:12px;font-weight:600;");
        name->setFixedWidth(82);
        stack->addWidget(name);
        row->addWidget(column);
    }
    row->addStretch();
    return links;
}

QWidget *Window::content() {
    auto *body = new QWidget;
    auto *layout = box(body,false,16,14,18);
    layout->addStretch();
    auto *frame = new QWidget;
    frame->setMaximumWidth(view.site == 0 ? 760 : 598);
    auto *stack = box(frame,false,0,0,18);
    const int site = view.site;
    if (site == -1) {
        stack->addWidget(new Artwork(orbit,QColor(ink)));
        stack->addSpacing(6);
        auto *search = button("search",text("search"),"search","search",
                              [this]{toggle("sites","search");},text("search"),muted);
        stack->addWidget(search);
        stack->addSpacing(12);
        stack->addWidget(shortcuts());
    } else if (view.risk!="none") {
        auto *risk = label(text(view.risk)+"   ·   "+address(),"alert",true);
        risk->setObjectName("warning");
        if (view.risk=="suspicious") risk->setStyleSheet("color:"+amber+";");
        stack->addWidget(risk);
        stack->addWidget(label(text(view.risk+"Title"),"title",true));
        stack->addWidget(label(text(view.risk+"Info"),"",true));
        stack->addWidget(label(text(view.risk+"Rule"),"sub",true));
        stack->addWidget(button("safe",text("returnSafe"),"back","primary",[this] {
            const auto &tab = current();
            for (int at=tab.position-1;at>=0;--at) {
                if (tab.history.at(at)<5) {navigate(tab.history.at(at),at);return;}
            }
            navigate(-1);
        },text("returnSafe"),paper),0,Qt::AlignLeft);
    } else {
        stack->addWidget(label(text(sites[site])+"   ·   "+text("sample"),"sub"));
        if (view.cosmetic<1) stack->addWidget(label(text("sampleAd"),"muted"));
        if (view.cosmetic<2) stack->addWidget(label(text("samplePrompt"),"muted"));
        auto *scene = new Scene(view.pixels);
        scene->setAccessibleName(text("coreScene"));
        stack->addWidget(scene);
        if (site == 0) {
            stack->addWidget(label(text("reader").toUpper(),"eyebrow"));
            stack->addWidget(label(text("headline"),"title",true));
            stack->addWidget(label(text("excerpt"),"",true));
        } else {
            stack->addWidget(label(text(sites[site]),"title"));
            stack->addWidget(label(address(),"muted"));
            stack->addWidget(shortcuts());
        }
    }
    auto *centered = new QHBoxLayout;
    centered->addStretch();
    centered->addWidget(frame,100);
    centered->addStretch();
    layout->addLayout(centered);
    layout->addStretch();
    return scrollPanel(body);
}

void Window::settingChoices(QVBoxLayout *layout, const QString &target) {
    const auto selected = target=="profile" ? view.profile : target=="container" ? view.containerLevel :
                          target=="site" ? view.siteLevel : view.tabLevel;
    const bool optional = target=="site" || target=="tab";
    for (int i=optional?0:1;i<4;++i) {
        auto *choice = button("level"+QString::number(i),text(levels[i]),selected==i?"check":"",
                              selected==i?"selected":"choice",[this,target,i] {
            issue("set "+target+" "+levels[i]);
        },text(levels[i]),green);
        choice->setCheckable(true);
        choice->setChecked(selected==i);
        // Keep the last confirmed state visible until Rust acknowledges the edit.
        connect(choice,&QPushButton::toggled,choice,[choice,confirmed=selected==i] {
            const QSignalBlocker block(choice);
            choice->setChecked(confirmed);
        });
        layout->addWidget(choice);
    }
    if (target!="profile" && selected!=-1) {
        const auto reset = optional ? text(target=="tab"?"resetTab":"resetSite") : text("profile");
        layout->addWidget(button("reset",reset,"back","minor",[this,target] {
            issue("set "+target+" reset");
        },reset));
    }
}

void Window::displaySettings(QVBoxLayout *layout) {
    layout->addWidget(label(text("theme"),"sub"));
    auto *row = new QHBoxLayout;
    for (int i=0;i<3;++i) {
        auto *b = button(themes[i],text(themes[i]),themes[i],theme==i?"selected":"choice",
                         [this,i]{theme=i;redraw();},text(themes[i]),theme==i?green:ink);
        row->addWidget(b);
    }
    layout->addLayout(row);
    layout->addSpacing(6);
    layout->addWidget(label(text("tabs"),"sub"));
    auto *orientation = new QHBoxLayout;
    for (bool side : {false,true}) {
        const QString key = side?"vertical":"horizontal";
        orientation->addWidget(button(key,text(key),key,side==vertical?"selected":"choice",
                                      [this,side]{vertical=side;redraw();},text(key)));
    }
    layout->addLayout(orientation);
    layout->addWidget(button("auto",text("auto"),automatic?"check":"container",automatic?"selected":"row",
                             [this]{automatic=!automatic;redraw();},text("auto")));
    layout->addSpacing(6);
    layout->addWidget(label(text("dns"),"sub"));
    for (int i=0;i<4;++i) {
        const auto title = i ? dns[i]+"   ·   "+text(dns[i]+"Info") : text("system")+"   ·   "+text("default");
        layout->addWidget(button("dns"+QString::number(i),title,protocol==i?"check":"dns",
                                 protocol==i?"selected":"row",[this,i] {
            protocol=i;
            if (i && provider==i%3) provider=i==3 ? 1 : 0;
            redraw();
        },title));
    }
    if (protocol) {
        for (int i=0;i<3;++i) {
            if (i==protocol%3) continue;
            const auto title = providers[i]+"   ·   "+providers[i].toLower()+".example";
            layout->addWidget(button("provider"+QString::number(i),title,provider==i?"check":"dns",
                                     provider==i?"selected":"row",[this,i]{provider=i;redraw();},title));
        }
    }
    layout->addWidget(label(text(protocol?"strict":"dnsinfo"),"muted",true));
    layout->addWidget(label(text("profileLevel"),"sub"));
    settingChoices(layout,"profile");
}

void Window::displayContainers(QVBoxLayout *layout) {
    auto *field = new QLineEdit;
    field->setObjectName("name");
    field->setAccessibleName(text("rename"));
    field->setPlaceholderText(boxName(current()));
    field->setAcceptDrops(false);
    field->setMaxLength(32);
    field->setText(names.value(current().box()));
    const auto count = std::count_if(tabs.begin(),tabs.end(),[this](const Tab &tab){
        return tab.box() == current().box();
    });
    const auto sharing = text(current().context == 3 ? "temporaryName" :
                              count == 1 ? "singleName" : "sharedName").replace("{count}",QString::number(count));
    field->setAccessibleDescription(sharing);
    layout->addWidget(label(text("rename")+"   ·   #"+QString::number(current().box()),"sub"));
    layout->addWidget(label(sharing,"muted",true));
    layout->addWidget(field);
    auto *help = label(text("invalid"),"muted",true);
    help->hide();
    layout->addWidget(help);
    auto *save = button("save",text("save"),"check","primary",[this,field,help] {
        const auto value=field->text().simplified().normalized(QString::NormalizationForm_C);
        static const QRegularExpression allowed(
            QStringLiteral(R"pattern(\A\p{L}[\p{L}\p{M}\p{N} .’'&_-]{0,31}\z)pattern"));
        static const QRegularExpression invisible(QStringLiteral(R"(\p{Default_Ignorable_Code_Point})"));
        if (!allowed.isValid() || !invisible.isValid() || !allowed.match(value).hasMatch() ||
            invisible.match(value).hasMatch()) {
            help->show();
            field->setFocus();
            return;
        }
        names[current().box()]=value;
        redraw();
    },text("save"),paper);
    connect(field,&QLineEdit::returnPressed,save,&QPushButton::click);
    layout->addWidget(save);
    if (names.contains(current().box())) {
        layout->addWidget(button("restore",text("restore"),"back","minor",[this] {
            names.remove(current().box());
            redraw();
        },text("restore")));
    }
    layout->addWidget(label(text("move"),"sub"));
    for (int i=0;i<4;++i) {
        auto title = i==3 ? text("fresh") : "#"+QString::number(i+1)+"   "+names.value(i+1,text(boxes[i]));
        auto caption = fontMetrics().elidedText(title,Qt::ElideRight,245);
        layout->addWidget(button("box"+QString::number(i),title,"container","row",
                                 [this,i]{add(current().site(),i);},caption,green));
    }
    layout->addWidget(label(text("nativeRules"),"muted",true));
    layout->addWidget(label(text("containerLevel"),"sub"));
    settingChoices(layout,"container");
}

void Window::displayShield(QVBoxLayout *layout) {
    layout->addWidget(label(address(),"sub"));
    const auto boxTitle = "#"+QString::number(current().box())+"   ·   "+boxName(current());
    auto *badge=label(fontMetrics().elidedText(boxTitle,Qt::ElideRight,280),"muted");
    badge->setAccessibleName(boxTitle);
    badge->setToolTip(Qt::convertFromPlainText(boxTitle));
    layout->addWidget(badge);
    if (view.risk!="none") {
        layout->addWidget(label(text(view.risk+"Title"),"alert",true));
        layout->addWidget(label(text(view.risk+"Rule"),"",true));
        return;
    }
    if (view.site<0) {
        layout->addWidget(label(text("internal"),"muted",true));
        return;
    }
    layout->addWidget(label(text(levels[view.level])+"   ·   "+QString::number(view.blocked),"heading"));
    layout->addWidget(label(text("count")+"   ·   "+text("hidden").replace("{count}",QString::number(view.cosmetic)),
                            "muted",true));
    layout->addWidget(label(text("applied")+"   ·   "+text(sourceText.at(boxSources.indexOf(view.source))),"sub"));
    auto *row = new QHBoxLayout;
    for (const QString &key : {QString("tab"),QString("site")}) {
        const auto title = text(key+"Scope");
        row->addWidget(button(key,title,"",scope==key?"selected":"choice",
                              [this,key]{scope=key;redraw();},title));
    }
    layout->addLayout(row);
    settingChoices(layout,scope);
    if (scope=="site" && view.tabLevel>=0) layout->addWidget(label(text("priority"),"muted",true));
    layout->addWidget(label(text(scope=="tab"?"over":"siteHelp"),"muted",true));
    layout->addWidget(label(text("manual"),"muted",true));
    layout->addWidget(label(text("sim"),"muted",true));
}

QWidget *Window::drawer() {
    auto *pane = new QWidget;
    pane->setFixedWidth(360);
    auto *stack = box(pane,false,10,12);
    auto *top = new QHBoxLayout;
    top->addWidget(label(panel=="shield"?"NETwarden":text(panel=="limit"?"tabs":panel),"heading"),1);
    top->addWidget(button("dismiss",text("close"),"close","",[this]{dismiss();}));
    stack->addLayout(top);
    auto *inside = new QWidget;
    auto *layout = new QVBoxLayout(inside);
    layout->setContentsMargins(6,10,6,10);
    layout->setSpacing(9);
    if (panel=="sites") {
        for (int i=0;i<sites.size();++i) {
            if (i==5) layout->addWidget(label(text("tests"),"sub"));
            const auto caption = text(sites[i])+"  ·  "+hosts[i];
            if (i>=5) layout->addWidget(label(text(sites[i]),"sub",true));
            layout->addWidget(button("visit"+QString::number(i),caption,sites[i],"row",
                                     [this,i]{navigate(i);},i>=5?hosts[i]:caption,i==5?amber:i>5?red:green));
        }
        layout->addWidget(label(text("sim"),"muted",true));
    } else if (panel=="options") displaySettings(layout);
    else if (panel=="containers") displayContainers(layout);
    else if (panel=="shield") displayShield(layout);
    else if (panel=="security") {
        layout->addWidget(label(address(),"sub"));
        if (view.risk!="none") layout->addWidget(label(text(view.risk+"Rule"),"alert",true));
        if (view.receipts > 0) {
            auto *proof = label(text("localPeer"),"heading",true);
            proof->setObjectName("verifiedPeer");
            layout->addWidget(proof);
            layout->addWidget(label("media.test   ·   TLS 1.3","eyebrow",true));
            layout->addWidget(label(text("localTLS"),"muted",true));
            layout->addSpacing(8);
            layout->addWidget(label(text("received"),"sub",true));
            auto *receipt = label(view.receipts == 3 ? "media.test, tracker.test, beacon.test" : "media.test","",true);
            receipt->setObjectName("receipts");
            layout->addWidget(receipt);
            layout->addWidget(label(text("coreScene"),"muted",true));
        } else {
            layout->addWidget(label(text("neutral"),"sub"));
            layout->addWidget(label(text("noProof"),"muted",true));
        }
    } else layout->addWidget(label(text("limit"),"",true));
    layout->addStretch();
    auto *area=scrollPanel(inside);
    area->setObjectName("drawerScroll");
    stack->addWidget(area,1);
    return pane;
}

void Window::redraw() {
    if (drawing) return;
    drawing=true;
    QWidget *old = page;
    if (old) {
        root->removeWidget(old);
        old->setObjectName({});
        old->hide();
        old->deleteLater();
    }
    paletteForTheme();
    page = new QWidget;
    page->setObjectName("activePage");
    root->addWidget(page);
    auto *all = box(page,false,0,0,0);
    if (failed || pending) {
        auto *status = label(text(failed?"unavailable":"waiting"),"sub",true);
        status->setObjectName(failed?"unavailable":"waiting");
        status->setAlignment(Qt::AlignCenter);
        all->addWidget(status);
        drawing=false;
        return;
    }
    page->setProperty("sequence",view.seq);
    auto *top = new QWidget;
    top->setObjectName("top");
    auto *row = box(top,true,10,2,8);
    if (!vertical) row->addWidget(tabStrip(false),1);
    else {
        auto *logo = new QLabel;
        logo->setPixmap(orbit.scaled(34,34,Qt::KeepAspectRatio,Qt::SmoothTransformation));
        row->addWidget(logo);
        row->addWidget(label("WEBwarden","heading"));
    }
    row->addStretch(vertical?1:0);
    row->addWidget(label(text("offline")+"   ·   0.0.1","muted"));
    row->addWidget(button("lang",text("language"),"","choice",
                          [this]{french=!french;redraw();},french?"EN":"FR"));
    all->addWidget(top);
    auto *body = new QHBoxLayout;
    body->setSpacing(0);
    all->addLayout(body,1);
    if (vertical && (width()>=1074 || panel.isEmpty())) body->addWidget(tabStrip(true));
    auto *main = new QWidget;
    auto *column=box(main,false,0,0,0);
    body->addWidget(main,1);
    column->addWidget(toolbar());
    auto *line = new QWidget;
    line->setFixedHeight(1);
    line->setStyleSheet("background:"+edge+";");
    column->addWidget(line);
    auto *center = new QHBoxLayout;
    center->setSpacing(0);
    column->addLayout(center,1);
    const int available=width()-(vertical && width()>=1074?224:0);
    if (panel.isEmpty() || available>=850) {
        auto *stage = new QWidget;
        auto *stack = box(stage,false,0,0,0);
        center->addWidget(stage,1);
        stack->addWidget(content(),1);
        auto *bottom = new QWidget;
        auto *footer = box(bottom,true,14,7);
        const auto caption = "DNS · "+text(dns[protocol]);
        footer->addWidget(button("dns",text("dns"),"dns","minor",[this]{toggle("options","dns");},caption,muted));
        footer->addStretch();
        footer->addWidget(button("settings",text("options"),"options","minor",[this]{toggle("options","settings");},
                                 text("options"),muted));
        stack->addWidget(bottom);
    }
    if (!panel.isEmpty()) {
        auto *divider = new QWidget;
        divider->setFixedWidth(1);
        divider->setStyleSheet("background:"+edge+";");
        center->addWidget(divider);
        center->addWidget(drawer());
        if (available<850) {center->insertStretch(0);center->addStretch();}
    }
    page->show();
    if (!focus.isEmpty()) {
        auto *control = page->findChild<QWidget *>(focus);
        if (control) {
            control->setFocus(Qt::OtherFocusReason);
            if (auto *field=qobject_cast<QLineEdit *>(control)) field->selectAll();
            auto *area=page->findChild<QScrollArea *>("drawerScroll");
            if (area && area->isAncestorOf(control))
                QTimer::singleShot(0,area,[area,control]{area->ensureWidgetVisible(control);});
        }
    }
    focus.clear();
    drawing=false;
}

void Window::keyPressEvent(QKeyEvent *event) {
    if (failed || pending) return;
    const int key=event->key();
    const auto mods=event->modifiers();
    if (key==Qt::Key_Escape && !panel.isEmpty()) dismiss();
    else if (mods==Qt::ControlModifier && key==Qt::Key_T) add(-1,automatic?3:0);
    else if (mods==Qt::ControlModifier && key==Qt::Key_W) closeTab(active);
    else if (mods==Qt::ControlModifier && key==Qt::Key_L) toggle("sites","address");
    else if (mods==Qt::ControlModifier && key==Qt::Key_Comma) toggle("options","menu");
    else if (mods==Qt::ControlModifier && key==Qt::Key_Tab) select((active+1)%int(tabs.size()));
    else if (mods==Qt::ShiftModifier && key==Qt::Key_F10) {
        panel="containers";focus="name";redraw();
    } else QWidget::keyPressEvent(event);
}

void Window::resizeEvent(QResizeEvent *event) {
    QWidget::resizeEvent(event);
    const int old=event->oldSize().width();
    for (int boundary : {805,850,1029,1074}) {
        if (old>0 && ((old<boundary)!=(width()<boundary)) && !pending && !failed) {
            redraw();
            break;
        }
    }
}
