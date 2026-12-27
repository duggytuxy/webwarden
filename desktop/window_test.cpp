// Run from a fresh private output directory in the isolated desktop lab.
#include "window.h"
#include <QApplication>
#include <QElapsedTimer>
#include <QFile>
#include <QLabel>
#include <QLineEdit>
#include <QPushButton>
#include <QThread>
#include <QScrollArea>
#include <cstdio>

namespace {
#define VERIFY(condition) do { if (!(condition)) { \
    std::fprintf(stderr,"Window check failed at line %d\n",__LINE__); \
    return false; \
} } while (false)

void pump() {
    QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
    QCoreApplication::processEvents(QEventLoop::AllEvents, 15);
}

bool exercise(Window &window, bool rejection) {
    auto page=[&]{return window.findChild<QWidget *>("activePage");};
    auto button=[&](const QString &key){return page()->findChild<QPushButton *>(key);};
    auto ready=[&] {
        QElapsedTimer clock;
        clock.start();
        do {
            pump();
            if (page()->findChild<QLabel *>("unavailable")) return false;
            if (page()->isEnabled() && button("shield")) return true;
            QThread::msleep(1);
        } while (clock.elapsed()<5800);
        return false;
    };
    auto click=[&](const QString &id) {
        auto *control=button(id);
        if (!control || !control->isEnabled() || !control->isVisible()) {
            std::fprintf(stderr,"Missing control %s\n",qPrintable(id));
            return false;
        }
        control->click();
        return ready();
    };
    auto shot=[&](const QString &file) {
        pump();
        QFile output(file+".png");
        return output.open(QIODevice::WriteOnly | QIODevice::NewOnly) && window.grab().save(&output,"PNG");
    };
    auto selected=[&](const QString &key) {
        return button(key) && button(key)->property("role").toString()=="selected";
    };
    auto count=[&](int n){return button("shield")->text()==QString::number(n);};
    auto here=[&](const QString &site){return button("address")->text()==site;};
    VERIFY(ready() && count(0) && here("webwarden://home") && button("tab4"));
    if (rejection) {
        VERIFY(button("site0"));
        button("site0")->click();
        VERIFY(!ready());
        VERIFY(page()->findChild<QLabel *>("unavailable") && !button("shield") &&
               !page()->findChild<QWidget *>("coreScene") && !page()->findChild<QLabel *>("verifiedPeer"));
        std::puts("rejection=closed stale_frame=0");
        return true;
    }
    VERIFY(click("menu") && click("light") && click("dismiss"));
    const auto center=button("search")->mapTo(&window,button("search")->rect().center());
    VERIFY(qAbs(center.x()-window.width()/2)<4);
    VERIFY(shot("home") && click("lang") && button("tab1")->text()=="New tab" && click("lang"));
    VERIFY(click("menu") && click("vertical") && click("dark") && click("auto"));
    VERIFY(selected("auto") && selected("vertical") && selected("dark"));
    for (int i : {3,2,1,0,1,2,3,0}) {
        VERIFY(click("dns"+QString::number(i)));
        int visible=0, chosen=0;
        for (int j=0;j<3;++j) {
            const auto key="provider"+QString::number(j);
            if (button(key)) ++visible;
            if (selected(key)) ++chosen;
            if (i && j==i%3) VERIFY(!button(key));
        }
        VERIFY(visible==(i?2:0) && chosen==(i?1:0));
    }
    VERIFY(click("system") && shot("settings") && click("dark") && click("dismiss"));
    VERIFY(click("add") && button("tab5") && click("site0") && count(3));
    VERIFY(page()->findChild<QWidget *>("coreScene"));
    VERIFY(click("security") && page()->findChild<QLabel *>("verifiedPeer"));
    VERIFY(page()->findChild<QLabel *>("receipts")->text()=="media.test" && shot("https"));
    VERIFY(click("dismiss"));
    VERIFY(click("shield") && button("level3") && !button("level3")->isChecked());
    auto *requested=button("level3");
    requested->click();
    VERIFY(!requested->isChecked() && !page()->isEnabled());
    VERIFY(ready() && selected("level3") && shot("journal"));
    VERIFY(click("site") && click("level0") && selected("level0") && count(3));
    VERIFY(click("tab") && click("reset") && count(1));
    VERIFY(click("container") && click("box3") && count(3) && button("tab6"));
    VERIFY(click("tab5") && count(1) && click("close5") && count(3));
    VERIFY(click("tab3") && here("mail.example") && click("container"));
    auto *edit=page()->findChild<QLineEdit *>("name");
    VERIFY(edit && !edit->acceptDrops());
    edit->setText("<unsafe>");
    VERIFY(click("save") && !button("restore"));
    edit->setText(QString(32,'W'));
    VERIFY(click("save") && click("shield"));
    auto fits=[&] {
        auto *drawer=page()->findChild<QScrollArea *>("drawerScroll");
        return drawer && drawer->widget()->width() <= drawer->viewport()->width();
    };
    VERIFY(fits() && click("address") && fits() && click("container"));
    edit=page()->findChild<QLineEdit *>("name");
    VERIFY(edit);
    edit->setText("Team & Work");
    VERIFY(click("save") && button("restore") && click("level3"));
    VERIFY(click("dismiss") && click("tab4") && button("container")->accessibleName().contains("Team & Work"));
    VERIFY(click("shield") && click("site") && click("level0") && count(1));
    VERIFY(click("dismiss") && click("tab2") && count(3) && click("tab4") && count(1));
    VERIFY(click("security") && page()->findChild<QLabel *>("verifiedPeer"));
    VERIFY(page()->findChild<QLabel *>("receipts")->text()=="media.test, tracker.test, beacon.test");
    VERIFY(click("dismiss"));
    VERIFY(click("container") && click("box2") && count(1));
    VERIFY(click("container") && click("box0") && count(3));
    VERIFY(click("security"));
    VERIFY(page()->findChild<QLabel *>("verifiedPeer") && click("dismiss"));
    for (int i : {5,6,7}) {
        VERIFY(click("address") && click("visit"+QString::number(i)) && count(1));
        VERIFY(page()->findChild<QLabel *>("warning") && button("safe"));
        VERIFY(!page()->findChild<QWidget *>("coreScene") && click("security"));
        VERIFY(!page()->findChild<QLabel *>("verifiedPeer") && !page()->findChild<QLabel *>("receipts"));
        VERIFY(click("dismiss"));
        VERIFY(click("shield") && !button("level0") && click("dismiss"));
        if (i==7) VERIFY(shot("warning"));
        if (i==7) {
            const auto restore=window.size();
            for (int w : {700,760,850,980,1060,1074}) {
                window.resize(w,510);
                pump();
                auto *addr=button("address");
                VERIFY(addr && addr->width()>=addr->fontMetrics().horizontalAdvance(addr->text())+26);
            }
            window.resize(restore);
            pump();
        }
        VERIFY(click("safe") && here("agenda.example") && count(3));
    }
    VERIFY(click("home") && click("back") && here("agenda.example") && click("next"));
    VERIFY(click("settings") && click("light") && click("horizontal") && click("level1"));
    VERIFY(click("dismiss") && click("site0") && count(3));
    VERIFY(click("shield") && click("level0") && count(1) && click("dismiss"));
    VERIFY(click("add") && click("add") && click("add") && click("add"));
    VERIFY(click("add") && button("tab13") && !button("tab14"));
    VERIFY(click("add") && !button("tab14") && button("dismiss") && click("dismiss"));
    for (int i=13;i>0;--i) {
        const auto key="close"+QString::number(i);
        if (button(key)) VERIFY(click(key));
    }
    VERIFY(button("tab14") && here("webwarden://home") && count(0));
    QElapsedTimer timer;
    timer.start();
    for (int i=0;i<20;++i) {
        VERIFY(click("add") && click("site2") && count(3));
        VERIFY(click("close"+QString::number(15+i)) && count(0));
    }
    std::printf("window=ok cycles=20 actions=60 elapsed_ms=%lld screenshots=5\n",
                static_cast<long long>(timer.elapsed()));
    return true;
}
} // namespace

int main(int argc, char **argv) {
    const bool rejection=argc==2 && QByteArray(argv[1])=="--expect-rejection";
    if (argc!=1 && !rejection) return 2;
    QApplication app(argc,argv);
    app.setStyle("Fusion");
    Window window;
    window.show();
    const bool ok=exercise(window,rejection);
    window.close();
    pump();
    return ok?0:1;
}
