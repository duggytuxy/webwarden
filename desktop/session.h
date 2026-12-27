#pragma once

#include <QByteArray>
#include <QDeadlineTimer>
#include <QObject>
#include <QProcess>
#include <QString>
#include <QTimer>

#include <functional>

struct Snapshot {
    int seq = 0, id = 0, site = -1, context = 0;
    int tabLevel = -1, siteLevel = -1, containerLevel = -1;
    int profile = 0, level = 0, blocked = 0, cosmetic = 0;
    int siteChoice = 0, containerChoice = 0;
    QString source, risk;
    int receipts = 0;
    QByteArray pixels;
};

// One local owner, one WardenCore process, at most one outstanding command.
// Callbacks run on the event loop. Loss retires the session permanently.
class Session final : public QObject {
public:
    explicit Session(QObject *parent);
    ~Session() override;

    std::function<void(const Snapshot &)> received;
    std::function<void()> lost;

    void start();
    bool send(const QString &command, int id, int site, int context);
    bool busy() const;
    void stop();

private:
    enum class Phase { New, Starting, Waiting, Delivering, Ready, Failed, Stopped };
    Phase phase = Phase::New;
    QProcess child;
    QTimer timeout;
    QDeadlineTimer deadline;
    QByteArray frame;
    Snapshot current, expected;
    bool opening = false;

    void arm();
    bool prepare(const QString &command, int id, int site, int context);
    bool matches(const Snapshot &reply) const;
    bool writeCommand(const QByteArray &line);
    void readResponse();
    void fail();
};
