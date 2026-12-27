// Build with session.cpp and Qt Core. Run beside the real WardenCore executable.
#include "session.h"

#include <QCoreApplication>
#include <QEventLoop>
#include <QFile>
#include <QFileInfo>
#include <QTemporaryDir>
#include <QThread>

#include <cstdio>

namespace {
#define CHECK(condition) do { if (!(condition)) { \
    std::fprintf(stderr, "Session check failed at line %d\n", __LINE__); \
    return false; \
} } while (false)

struct Probe {
    Session session{nullptr};
    QEventLoop loop;
    Snapshot view;
    int replies = 0, losses = 0;

    Probe()
    {
        session.received = [this](const Snapshot &s) {
            ++replies;
            view = s;
            loop.quit();
        };
        session.lost = [this] {
            ++losses;
            loop.quit();
        };
        session.start();
    }

    void wait()
    {
        QTimer watchdog;
        watchdog.setSingleShot(true);
        QObject::connect(&watchdog, &QTimer::timeout, &loop, &QEventLoop::quit);
        watchdog.start(6000);
        loop.exec();
    }

    bool step(const QString &command, int id, int site, int context)
    {
        int next = replies + 1;
        CHECK(session.send(command, id, site, context));
        CHECK(session.busy() && !session.send("navigate 3", id, 3, context));
        wait();
        CHECK(!session.busy() && !losses && replies == next && view.seq == next);
        CHECK(view.id == id && view.site == site && view.context == context);
        return true;
    }
};

bool integration()
{
    Probe p;
    CHECK(p.session.busy() && !p.session.send("navigate 0", 1, 0, 0));
    p.wait();
    const auto &s = p.view;
    CHECK(s.seq == 1 && s.site == -1 && s.id == 1 && s.profile == 2 && s.blocked == 0);
    CHECK(!s.receipts && s.pixels.isEmpty());
    CHECK(p.step("select 2", 2, 0, 1));
    CHECK(s.receipts == 1 && s.pixels.size() == 35000);
    CHECK(p.step("set tab enhanced", 2, 0, 1));
    CHECK(p.step("navigate 0", 2, 0, 1) && s.tabLevel == 3);
    CHECK(p.step("set site pause", 2, 0, 1));
    CHECK(p.step("set container essential", 2, 0, 1));
    CHECK(s.level == 3 && s.siteChoice == 0 && s.containerChoice == 1 && s.source == u"tab");
    CHECK(p.step("open 0 1", 5, 0, 1));
    CHECK(s.receipts == 3 && s.pixels.size() == 35000);
    CHECK(s.source == u"site" && s.level == 0 && s.blocked == 1 && s.cosmetic == 0);
    CHECK(p.step("open 0 3", 6, 0, 3));
    CHECK(s.source == u"profile" && s.level == 2 && s.siteLevel == -1);
    CHECK(p.step("set profile enhanced", 6, 0, 3));
    CHECK(p.step("set container essential", 6, 0, 3));
    CHECK(p.step("set site pause", 6, 0, 3));
    CHECK(p.step("navigate 5", 6, 5, 3) && s.risk == u"suspicious");
    CHECK(p.step("navigate 6", 6, 6, 3) && s.risk == u"malicious");
    CHECK(p.step("navigate 7", 6, 7, 3) && s.risk == u"disclosure" && s.blocked == 1);
    CHECK(!s.receipts && s.pixels.isEmpty());
    CHECK(p.step("navigate 0", 6, 0, 3) && s.risk == u"none" && s.siteLevel == 0);
    CHECK(p.step("close 6 3", 5, 0, 1));
    CHECK(p.step("set site reset", 5, 0, 1) && s.source == u"container");
    CHECK(p.step("set container reset", 5, 0, 1) && s.source == u"profile" && s.level == 3);
    CHECK(p.step("set profile reset", 5, 0, 1) && s.profile == 2);
    CHECK(p.step("close 1 3", 5, 0, 1));
    CHECK(p.step("close 2 3", 5, 0, 1));
    CHECK(p.step("close 3 3", 5, 0, 1));
    CHECK(p.step("close 4 3", 5, 0, 1));
    CHECK(p.step("close 5 3", 7, -1, 3));
    CHECK(p.step("navigate 0", 7, 0, 3) && s.level == 2 && s.source == u"profile");
    p.session.stop();
    p.session.start();
    CHECK(!p.session.busy() && !p.session.send("select 7", 7, 0, 3));

    for (const auto *invalid : {"init", "navigate 0\n2 navigate 1", "set profile pause",
                                "set tab pause", "close 01 0", "navigate -0"}) {
        Probe bad;
        bad.wait();
        CHECK(bad.replies == 1 && !bad.session.send(invalid, 1, -1, 0));
        bad.wait();
        CHECK(bad.replies == 1 && bad.losses == 1);
    }
    Probe stale;
    stale.wait();
    CHECK(stale.session.send("select 2", 2, 0, 3));
    stale.wait();
    CHECK(stale.replies == 1 && stale.losses == 1);
    return true;
}

#ifdef Q_OS_UNIX
// A test-only sibling in a fresh directory can exercise transport failures
// without adding a path override or injection hook to the production client.
bool sibling()
{
    QFile data("fixture");
    char command[66];
    CHECK(!qEnvironmentVariableIsSet("SESSION_TEST_PARENT"));
    CHECK(data.open(QIODevice::ReadOnly));
    CHECK(std::fgets(command, sizeof(command), stdin) && QByteArray(command) == "0 init\n");
    const auto transcript = data.readAll().split('|');
    for (const auto &bytes : transcript) {
        if (bytes == "late") {
            for (int i = 0; i < 500 && !QFile::exists("delivered"); ++i)
                QThread::msleep(5);
            CHECK(QFile::exists("delivered"));
        } else if (&bytes != &transcript.front()) {
            CHECK(std::fgets(command, sizeof(command), stdin));
            CHECK(QByteArray(command) == "1 navigate 0\n");
        }
        CHECK(std::fwrite(bytes.constData(), 1, bytes.size(), stdout) == size_t(bytes.size()));
        CHECK(std::fflush(stdout) == 0);
    }
    return std::fgets(command, sizeof(command), stdin) == nullptr;
}

bool runner(const QByteArray &mode)
{
    Probe probe;
    probe.wait();
    if (mode == "reject")
        return probe.replies == 0 && probe.losses == 1;
    CHECK(probe.replies == 1 && probe.losses == 0);
    if (mode == "accept")
        return true;
    if (mode == "page") {
        CHECK(probe.session.send("navigate 0", 1, 0, 0));
        probe.wait();
        return probe.replies == 2 && probe.losses == 0;
    }
    if (mode == "late") {
        QFile ack(QCoreApplication::applicationDirPath() + "/delivered");
        CHECK(ack.open(QIODevice::WriteOnly));
    } else {
        CHECK(probe.session.send("navigate 0", 1, 0, 0));
    }
    probe.wait();
    CHECK(probe.replies == 1 && probe.losses == 1);
    CHECK(!probe.session.send("navigate 0", 1, 0, 0));
    return true;
}

bool transport()
{
    QTemporaryDir dir;
    CHECK(dir.isValid());
    const auto runner = dir.filePath("runner");
    const auto program = dir.filePath("WardenCore");
    CHECK(QFile::copy(QCoreApplication::applicationFilePath(), runner));
    const auto run = [&](const QString &mode) {
        QProcess test;
        auto environment = QProcessEnvironment::systemEnvironment();
        environment.insert("SESSION_TEST_PARENT", "private");
        test.setProcessEnvironment(environment);
        test.start(runner, {mode});
        return test.waitForFinished(8000) && test.exitStatus() == QProcess::NormalExit &&
               test.exitCode() == 0 && test.readAllStandardError().isEmpty();
    };
    const QByteArray good =
        "WW3 0 - " R"({"seq":1,"id":1,"site":-1,"context":0,"tabLevel":null,"siteLevel":null,"containerLevel":null,)"
        R"("profile":2,"level":2,"source":"profile","risk":"none","blocked":0,"cosmetic":0,"siteChoice":2,"containerChoice":2})" "#\n";
    const auto fixture = [&](const QByteArray &bytes) {
        QFile file(dir.filePath("fixture"));
        return file.open(QIODevice::WriteOnly) && file.write(bytes) == bytes.size();
    };
    CHECK(fixture(good) && run("reject")); // Missing sibling.
    CHECK(QFile::link(runner, program) && run("reject"));
    CHECK(QFile::remove(program) && QFile::copy(runner, program));
    CHECK(run("accept"));
    CHECK(fixture(good + "|late") && run("late"));
    QByteArray tile(64, 'J');
    for (int y = 1; y < 7; ++y)
        for (int x = 1; x < 5; ++x)
            tile[y * 8 + x] = 'M';
    // 147 maximal runs of 237 and a final run of 161 pixels.
    const auto full = QByteArray::fromHex("f0ff").repeated(147);
    const auto encoded = full + QByteArray::fromHex("f0b3");
    const auto page = QByteArray(good).replace("WW3 0 - ", "WW3 1 J ")
        .replace("#\n", "#" + tile + encoded + "\n")
        .replace("\"seq\":1", "\"seq\":2")
        .replace("\"site\":-1", "\"site\":0").replace("\"blocked\":0", "\"blocked\":3")
        .replace("\"cosmetic\":0", "\"cosmetic\":1");
    CHECK(fixture(good + '|' + page) && run("page"));
    for (const auto &bad : {
             QByteArray(page).replace("WW3 1 J", "WW3 3 J"),
             QByteArray(page).replace("WW3 1 J", "WW3 1 C"),
             QByteArray(page).replace("MMMM", "MMMT"),
             QByteArray(page).replace(encoded, full + QByteArray::fromHex("f0b2")),
             QByteArray(page).replace(encoded, full + QByteArray::fromHex("f0b4")),
             QByteArray(page).replace(encoded, full + QByteArray::fromHex("f0")),
             QByteArray(page).replace(encoded, full + QByteArray::fromHex("f01f")),
             QByteArray(page).replace(encoded, full + QByteArray::fromHex("201f")),
             QByteArray(page).replace(encoded, full + QByteArray::fromHex("20f0b2")),
             QByteArray(page).replace(encoded, encoded + " "),
             QByteArray(page).replace(encoded, QByteArray(4096, 'A'))})
        CHECK(fixture(good + '|' + bad) && run("navigate"));
    const auto changedProfile = QByteArray(page).replace("\"profile\":2", "\"profile\":3")
        .replace("\"level\":2", "\"level\":3").replace("\"cosmetic\":1", "\"cosmetic\":2")
        .replace("Choice\":2", "Choice\":3");
    const auto staleOverride = QByteArray(page).replace("\"tabLevel\":null", "\"tabLevel\":2")
        .replace("\"source\":\"profile\"", "\"source\":\"tab\"");
    CHECK(fixture(good + '|' + changedProfile) && run("navigate"));
    CHECK(fixture(good + '|' + staleOverride) && run("navigate"));
    const QList<QByteArray> invalid{
        QByteArray(good).replace("WW3", "WW2"), good.mid(8), QByteArray(good).replace("WW3 0 - ", "WW3 1 J "),
        good + '\n', good + good, good.left(good.size() - 1) + "\r\n",
        QByteArray(good).replace("\"seq\":1", "\"seq\":1,\"seq\":1"),
        QByteArray(good).replace("\"seq\":1", "\"seq\":2"),
        QByteArray(good).replace("\"seq\":1", "\"seq\":4294967297"),
        QByteArray(good).replace("\"seq\":1", "\"seq\":1.0"),
        QByteArray(good).replace("\"id\":1", "\"id\":2"),
        QByteArray(good).replace("\"context\":0", "\"context\":2"),
        QByteArray(good).replace("\"blocked\":0", "\"blocked\":1"),
        QByteArray(good).replace("\"siteChoice\":2", "\"siteChoice\":3"),
        QByteArray(good).replace("\"source\":\"profile\"", "\"source\":\"site\""),
        QByteArray(good).replace("\"none\"", "\"malicious\""),
        QByteArray(385, 'x'), QByteArray("partial")
    };
    for (const auto &bad : invalid)
        CHECK(fixture(bad) && run("reject"));
    return true;
}
#endif
} // namespace

int main(int argc, char **argv)
{
    QCoreApplication app(argc, argv);
#ifdef Q_OS_UNIX
    if (QFileInfo(app.applicationFilePath()).fileName() == u"WardenCore")
        return sibling() ? 0 : 1;
    if (argc == 2)
        return runner(argv[1]) ? 0 : 1;
    if (!transport())
        return 1;
#endif
    return integration() ? 0 : 1;
}
