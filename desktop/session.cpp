#include "session.h"

#include <QByteArrayView>
#include <QCoreApplication>
#include <QDir>
#include <QFileInfo>
#include <QRegularExpression>

#include <limits>

#ifdef Q_OS_WIN
#include <windows.h>
#endif

namespace {
constexpr int MaxCommand = 64;
constexpr int HeaderLimit = 384;
constexpr int TileSize = 64;
constexpr int PixelCount = 350 * 100;
constexpr int MaxResponse = 4096;
constexpr int TimeoutMs = 3500;

// Require the exact closed ASCII format emitted by write_snapshot.
// In particular, a generic JSON object parser can hide duplicate keys.
bool decodeHeader(const QByteArray &frame, Snapshot &s)
{
    static const QRegularExpression format(QStringLiteral(
        R"wire(\A\{"seq":([1-9][0-9]{0,9}),"id":([1-9][0-9]{0,9}),"site":(-1|[0-7]),"context":([0-3]),)wire"
        R"wire("tabLevel":(null|[0-3]),"siteLevel":(null|[0-3]),"containerLevel":(null|[1-3]),)wire"
        R"wire("profile":([1-3]),"level":([0-3]),"source":"(tab|site|container|profile)",)wire"
        R"wire("risk":"(none|suspicious|malicious|disclosure)","blocked":([013]),"cosmetic":([0-2]),)wire"
        R"wire("siteChoice":([0-3]),"containerChoice":([1-3])\}\n\z)wire"));
    const auto match = format.match(QString::fromLatin1(frame));
    if (!match.hasMatch())
        return false;
    const auto number = [&match](int field) {
        const auto text = match.capturedView(field);
        return text == u"null" ? -1 : text.toInt();
    };
    s.seq = number(1);
    s.id = number(2);
    s.site = number(3);
    s.context = number(4);
    s.tabLevel = number(5);
    s.siteLevel = number(6);
    s.containerLevel = number(7);
    s.profile = number(8);
    s.level = number(9);
    s.source = match.captured(10);
    s.risk = match.captured(11);
    s.blocked = number(12);
    s.cosmetic = number(13);
    s.siteChoice = number(14);
    s.containerChoice = number(15);

    // Out-of-range sequence or tab numbers convert to zero and must fail.
    if (s.seq <= 0 || s.id <= 0 ||
        s.containerChoice != (s.containerLevel >= 0 ? s.containerLevel : s.profile) ||
        s.siteChoice != (s.siteLevel >= 0 ? s.siteLevel : s.containerChoice) ||
        s.level != (s.tabLevel >= 0 ? s.tabLevel : s.siteChoice) ||
        s.source != (s.tabLevel >= 0 ? u"tab" : s.siteLevel >= 0 ? u"site" :
                     s.containerLevel >= 0 ? u"container" : u"profile"))
        return false;

    if (s.site == -1 || s.site >= 5) {
        const auto risk = s.site == 5 ? u"suspicious" : s.site == 6 ? u"malicious" :
                          s.site == 7 ? u"disclosure" : u"none";
        return s.risk == risk && s.tabLevel == -1 && s.siteLevel == -1 &&
               s.blocked == (s.site == -1 ? 0 : 1) && s.cosmetic == 0;
    }
    return s.risk == u"none" && s.blocked == (s.level == 0 ? 1 : 3) &&
           s.cosmetic == (s.level == 0 ? 0 : s.level - 1);
}

// Decode only canonical bounded runs. The low nibble selects one of the
// existing 16 colors. A length of 14 takes one extension byte.
bool expandPixels(QByteArrayView encoded, QByteArray &pixels)
{
    QByteArray result;
    result.reserve(PixelCount);
    int last = -1;
    int previous = 0;
    while (!encoded.empty()) {
        const auto token = static_cast<unsigned char>(encoded.front());
        encoded.slice(1);
        if (token < 0x20)
            return false;
        int count = (token >> 4) - 1;
        if (count == 14) {
            if (encoded.empty())
                return false;
            const auto extra = static_cast<unsigned char>(encoded.front());
            encoded.slice(1);
            if (extra < 0x20)
                return false;
            count += extra - 0x20;
        }
        const int color = token & 15;
        if ((last == color && previous != 237) || count > PixelCount - result.size())
            return false;
        result.append(count, static_cast<char>('A' + color));
        previous = count;
        last = color;
    }
    if (result.size() != PixelCount)
        return false;
    pixels.swap(result);
    return true;
}

// Bind a complete display frame to a single ordered snapshot. Only a
// successful fixed HTTPS exchange can carry an image. Local views carry none.
bool decode(const QByteArray &frame, Snapshot &s)
{
    const auto boundary = frame.indexOf('#');
    if (!frame.startsWith("WW3 ") || boundary < 9 || boundary >= HeaderLimit ||
        frame[5] != ' ' || frame[7] != ' ' || !frame.endsWith('\n') ||
        !decodeHeader(frame.mid(8, boundary - 8) + '\n', s))
        return false;
    const auto dataLength = frame.size() - boundary - 2;
    if (s.site < 0 || s.risk != u"none")
        return dataLength == 0 && frame[4] == '0' && frame[6] == '-';
    const char site = "JCASN"[s.site];
    const int count = s.level == 0 ? 3 : 1;
    if (dataLength <= TileSize || frame[4] != '0' + count || frame[6] != site)
        return false;
    const auto tile = frame.constData() + boundary + 1;
    for (int i = 0; i < TileSize; ++i) {
        const int x = i % 8, y = i / 8;
        const bool inside = x > 0 && x < 7 && y > 0 && y < 7;
        const char expected = !inside ? site : x < 5 ? 'M' : count == 3 ? 'T' : site;
        if (tile[i] != expected)
            return false;
    }
    if (!expandPixels(QByteArrayView(tile + TileSize, dataLength - TileSize), s.pixels))
        return false;
    s.receipts = count;
    return true;
}

bool configureChild(QProcess &child)
{
    // The application directory and its ancestors are a trusted installation
    // boundary. No command, working directory or search path comes from the UI.
    const auto base = QCoreApplication::applicationDirPath();
    if (!QDir::isAbsolutePath(base))
        return false;
    QProcessEnvironment environment;
#ifdef Q_OS_WIN
    if (base.size() < 3 || base.mid(1, 2) != u":/")
        return false;
    const auto drive = QDir::toNativeSeparators(base.left(3)).toStdWString();
    const auto type = GetDriveTypeW(drive.c_str());
    if (type != DRIVE_FIXED && type != DRIVE_REMOVABLE && type != DRIVE_RAMDISK)
        return false;
    const QFileInfo program(QDir(base), QStringLiteral("WardenCore.exe"));
    wchar_t buffer[MAX_PATH];
    const auto size = GetSystemWindowsDirectoryW(buffer, MAX_PATH);
    if (size == 0 || size >= MAX_PATH)
        return false;
    const auto root = QString::fromWCharArray(buffer, size);
    environment.insert(QStringLiteral("SystemRoot"), root);
    environment.insert(QStringLiteral("PATH"), root + QStringLiteral("\\System32"));
    const auto exe = QDir::toNativeSeparators(program.filePath()).toStdWString();
    child.setCreateProcessArgumentsModifier([exe](QProcess::CreateProcessArguments *args) {
        args->applicationName = exe.c_str();
        args->flags |= CREATE_NO_WINDOW;
    });
#else
    const QFileInfo program(QDir(base), QStringLiteral("WardenCore"));
    constexpr auto writable = QFileDevice::WriteGroup | QFileDevice::WriteOther;
    if ((program.permissions() | QFileInfo(base).permissions()) & writable)
        return false;
    environment.insert(QStringLiteral("LC_ALL"), QStringLiteral("C"));
    using Flag = QProcess::UnixProcessFlag;
    child.setUnixProcessParameters(Flag::CloseFileDescriptors | Flag::ResetSignalHandlers |
                                   Flag::ResetIds | Flag::DisableCoreDumps);
#endif
    if (!program.isFile() || !program.isExecutable() || program.isSymLink() ||
        program.canonicalFilePath() != program.absoluteFilePath())
        return false;
    child.setProgram(program.absoluteFilePath());
    child.setWorkingDirectory(base);
    child.setProcessEnvironment(environment);
    child.setStandardErrorFile(QProcess::nullDevice());
    return true;
}
} // namespace

Session::Session(QObject *parent) : QObject(parent)
{
    timeout.setSingleShot(true);
    timeout.setTimerType(Qt::PreciseTimer);
    connect(&timeout, &QTimer::timeout, this, &Session::fail);
    connect(&child, &QProcess::errorOccurred, this, &Session::fail);
    connect(&child, &QProcess::finished, this, &Session::fail);
    connect(&child, &QProcess::readyReadStandardOutput, this, &Session::readResponse);
    connect(&child, &QProcess::started, this, [this] {
        if (phase != Phase::Starting || deadline.hasExpired() || child.bytesAvailable())
            return fail();
        expected.id = 1;
        expected.profile = 2;
        writeCommand("0 init\n");
    });
}

Session::~Session()
{
    stop();
    child.disconnect(this);
    if (child.state() != QProcess::NotRunning)
        child.waitForFinished(500);
}

void Session::arm()
{
    deadline.setRemainingTime(TimeoutMs, Qt::PreciseTimer);
    timeout.start(TimeoutMs);
}

void Session::start()
{
    if (phase != Phase::New)
        return;
    phase = Phase::Starting;
    if (!configureChild(child))
        return fail();
    arm();
    child.start();
}

bool Session::busy() const
{
    return phase == Phase::Starting || phase == Phase::Waiting || phase == Phase::Delivering;
}

bool Session::prepare(const QString &command, int id, int site, int context)
{
    if (command.size() > MaxCommand || id <= 0 || site < -1 || site > 7 ||
        context < 0 || context > 3 || current.seq == std::numeric_limits<int>::max())
        return false;
    expected = current;
    expected.id = id;
    expected.site = site;
    expected.context = context;
    // The local tab model owns the serial and expected active identity.
    opening = command == QStringLiteral("open %1 %2").arg(site).arg(context);
    if (command == QStringLiteral("navigate %1").arg(site))
        return id == current.id && context == current.context;
    if (opening)
        return id > current.id;
    if (command == QStringLiteral("select %1").arg(id))
        return true;
    const auto words = command.split(u' ');
    if (words.size() != 3)
        return false;
    if (words[0] == u"close")
        return words[1].toInt() > 0 && words[1] == QString::number(words[1].toInt()) &&
               (words[2] == u"0" || words[2] == u"3");
    if (words[0] != u"set" || id != current.id || site != current.site || context != current.context)
        return false;

    // Edits must acknowledge exactly the requested field, even when hidden
    // by a higher-priority override. Resetting the profile selects Balanced.
    static const QStringList levels{QStringLiteral("pause"), QStringLiteral("essential"),
                                    QStringLiteral("balanced"), QStringLiteral("enhanced")};
    const int value = int(levels.indexOf(words[2]));
    if (value == -1 && words[2] != u"reset")
        return false;
    const bool page = site >= 0 && site <= 4;
    if (words[1] == u"tab" && page)
        expected.tabLevel = value;
    else if (words[1] == u"site" && page)
        expected.siteLevel = value;
    else if (words[1] == u"container" && value != 0)
        expected.containerLevel = value;
    else if (words[1] == u"profile" && value != 0)
        expected.profile = value == -1 ? 2 : value;
    else
        return false;
    return true;
}

bool Session::matches(const Snapshot &reply) const
{
    if (reply.seq != current.seq + 1 || reply.id != expected.id || reply.site != expected.site ||
        reply.context != expected.context || reply.profile != expected.profile)
        return false;
    // Settings cannot drift within a known scope. Context 3 is unique to
    // each temporary tab. Only the core knows overrides on other documents.
    const bool sameTab = reply.id == current.id;
    const bool sameContainer = reply.context == current.context && (sameTab || reply.context != 3);
    const bool sameSite = reply.site == current.site;
    if ((sameTab && !sameContainer) ||
        (sameContainer && reply.containerLevel != expected.containerLevel) ||
        (sameContainer && sameSite && reply.siteLevel != expected.siteLevel) ||
        (opening && reply.context == 3 && (reply.siteLevel != -1 || reply.containerLevel != -1)))
        return false;
    if (opening || (sameTab && !sameSite))
        return reply.tabLevel == -1;
    return !sameTab || reply.tabLevel == expected.tabLevel;
}

bool Session::send(const QString &command, int id, int site, int context)
{
    if (phase != Phase::Ready)
        return false;
    if (!prepare(command, id, site, context)) {
        fail();
        return false;
    }
    arm();
    return writeCommand(QByteArray::number(current.seq) + ' ' + command.toLatin1() + '\n');
}

bool Session::writeCommand(const QByteArray &line)
{
    phase = Phase::Waiting;
    if (line.size() > MaxCommand + 1 || child.state() != QProcess::Running ||
        child.bytesAvailable() || child.write(line) != line.size()) {
        fail();
        return false;
    }
    return true;
}

void Session::readResponse()
{
    if (phase != Phase::Waiting || deadline.hasExpired())
        return fail();
    const auto offset = frame.size();
    frame += child.read(MaxResponse + 1 - offset);
    if (frame.size() > MaxResponse || (frame.size() == MaxResponse && !frame.endsWith('\n')) ||
        (offset < HeaderLimit && frame.size() >= HeaderLimit &&
         !QByteArrayView(frame).first(HeaderLimit).contains('#')))
        return fail();
    if (frame.indexOf('\n', offset) < 0)
        return;
    Snapshot reply;
    if (!decode(frame, reply) || !matches(reply))
        return fail();
    frame.clear();
    phase = Phase::Delivering;
    // Do not invoke application code inside QProcess signal handlers.
    QTimer::singleShot(0, this, [this, reply] {
        if (phase != Phase::Delivering)
            return;
        if (deadline.hasExpired() || child.state() != QProcess::Running || child.bytesAvailable())
            return fail();
        timeout.stop();
        phase = Phase::Ready;
        current = reply;
        if (auto notify = received)
            notify(reply);
    });
}

void Session::stop()
{
    phase = Phase::Stopped;
    timeout.stop();
    frame.clear();
    if (child.state() != QProcess::NotRunning)
        child.kill();
}

void Session::fail()
{
    if (phase == Phase::Stopped || phase == Phase::Failed)
        return;
    stop();
    phase = Phase::Failed;
    QTimer::singleShot(0, this, [this] {
        if (phase == Phase::Failed) {
            if (auto notify = lost)
                notify();
        }
    });
}
