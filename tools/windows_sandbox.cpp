// Windows 11 helper for the private renderer lab. One fresh AppContainer and
// one job per frame. The trusted parent owns the protocol and all authority.
#define _WIN32_WINNT 0x0A00
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <bcrypt.h>
#include <objbase.h>
#include <sddl.h>
#include <userenv.h>

#include <cstdio>
#include <string>
#include <vector>

namespace {
using std::wstring;
struct Failure {
    const char *stage;
    DWORD error;
};

void require(bool ok, const char *stage)
{
    if (!ok) {
        const DWORD code = GetLastError();
        throw Failure{stage, code};
    }
}

struct Handle {
    HANDLE value = nullptr;
    Handle() = default;
    Handle(const Handle &) = delete;
    Handle &operator=(const Handle &) = delete;
    ~Handle() { reset(); }
    void reset() {
        if (value && value != INVALID_HANDLE_VALUE) CloseHandle(value);
        value = nullptr;
    }
};

struct Descriptor {
    SECURITY_ATTRIBUTES attributes{sizeof(SECURITY_ATTRIBUTES), nullptr, FALSE};
    explicit Descriptor(const wstring &sddl) {
        require(ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    sddl.c_str(), SDDL_REVISION_1, &attributes.lpSecurityDescriptor, nullptr),
                "security descriptor");
    }
    ~Descriptor() { LocalFree(attributes.lpSecurityDescriptor); }
};

wstring sidText(PSID sid)
{
    LPWSTR text = nullptr;
    require(ConvertSidToStringSidW(sid, &text), "SID text");
    wstring result(text);
    LocalFree(text);
    return result;
}

wstring ownerSid()
{
    Handle token;
    require(OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &token.value), "parent token");
    alignas(TOKEN_USER) BYTE user[sizeof(TOKEN_USER) + SECURITY_MAX_SID_SIZE]{};
    DWORD size = 0;
    require(GetTokenInformation(token.value, TokenUser, user, sizeof(user), &size), "parent user");
    return sidText(reinterpret_cast<TOKEN_USER *>(user)->User.Sid);
}

wstring uniqueName()
{
    BYTE random[16]{};
    require(BCryptGenRandom(nullptr, random, sizeof(random),
                            BCRYPT_USE_SYSTEM_PREFERRED_RNG) == 0, "random name");
    wstring name = L"WEBwarden.";
    for (BYTE value : random) {
        constexpr wchar_t hex[] = L"0123456789abcdef";
        name += hex[value >> 4];
        name += hex[value & 15];
    }
    return name;
}

// Run from a verified read-only payload. The child image is copied to a
// separate private directory on a local volume enforcing persistent ACLs.
wstring sourceImage()
{
    wchar_t file[MAX_PATH]{};
    const DWORD n = GetModuleFileNameW(nullptr, file, MAX_PATH);
    require(n > 3 && n < MAX_PATH && file[1] == L':' && file[2] == L'\\', "payload path");
    wstring base(file);
    base.resize(base.rfind(L'\\') + 1);
    const auto drive = GetDriveTypeW(base.substr(0, 3).c_str());
    require(drive == DRIVE_FIXED || drive == DRIVE_REMOVABLE || drive == DRIVE_CDROM, "payload drive");
    return base + L"renderer.exe";
}

wstring scratchRoot()
{
    wchar_t temp[MAX_PATH]{};
    const DWORD n = GetTempPathW(MAX_PATH, temp);
    require(n > 3 && n < MAX_PATH - 60 && temp[1] == L':' && temp[2] == L'\\', "temp path");
    const wstring root(temp);
    const auto drive = root.substr(0, 3);
    DWORD flags = 0;
    require(GetDriveTypeW(drive.c_str()) == DRIVE_FIXED &&
            GetVolumeInformationW(drive.c_str(), nullptr, 0, nullptr, nullptr, &flags, nullptr, 0) &&
            (flags & FILE_PERSISTENT_ACLS), "private volume");
    for (size_t i = 3; i < root.size(); ++i) {
        if (root[i] != L'\\') continue;
        const DWORD attr = GetFileAttributesW(root.substr(0, i).c_str());
        require(attr != INVALID_FILE_ATTRIBUTES && (attr & FILE_ATTRIBUTE_DIRECTORY) &&
                !(attr & FILE_ATTRIBUTE_REPARSE_POINT), "temp directory");
    }
    return root;
}

void writeBytes(HANDLE handle, const void *data, DWORD size)
{
    DWORD written = 0;
    require(WriteFile(handle, data, size, &written, nullptr) && written == size, "write");
}

struct Fixture {
    const wstring name = uniqueName();
    const wstring directory = scratchRoot() + name;
    const wstring image = directory + L"\\renderer.exe";
    const wstring marker = directory + L"\\marker";
    PSID sid = nullptr;
    bool created = false;

    bool clean() {
        bool ok = true;
        if (created) {
            for (const auto *file : {&image, &marker}) {
                if (!DeleteFileW(file->c_str()) && GetLastError() != ERROR_FILE_NOT_FOUND) ok = false;
            }
            if (RemoveDirectoryW(directory.c_str())) created = false;
            else ok = false;
        }
        if (sid) {
            if (DeleteAppContainerProfile(name.c_str()) == S_OK) {
                FreeSid(sid);
                sid = nullptr;
            } else ok = false;
        }
        return ok;
    }
    ~Fixture() {
        clean();
        if (sid) FreeSid(sid);
    }

    void stage() {
        PSID fresh = nullptr;
        const HRESULT result = CreateAppContainerProfile(
            name.c_str(), name.c_str(), L"WEBwarden synthetic renderer", nullptr, 0, &fresh);
        if (result != S_OK) throw Failure{"profile creation", static_cast<DWORD>(result)};
        sid = fresh;
        const auto package = sidText(sid);
        const auto owner = L"(A;;FA;;;" + ownerSid() + L")";
        Descriptor executable(L"D:P" + owner + L"(A;;GRGX;;;" + package + L")");
        Descriptor privateFile(L"D:P(D;;FA;;;" + package + L")" + owner);
        require(CreateDirectoryW(directory.c_str(), &executable.attributes), "directory creation");
        created = true;

        Handle input, output, canary;
        input.value = CreateFileW(sourceImage().c_str(), GENERIC_READ, FILE_SHARE_READ,
                                  nullptr, OPEN_EXISTING, FILE_FLAG_OPEN_REPARSE_POINT, nullptr);
        BY_HANDLE_FILE_INFORMATION info{};
        require(input.value != INVALID_HANDLE_VALUE && GetFileInformationByHandle(input.value, &info) &&
                !(info.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT)) &&
                info.nFileSizeHigh == 0 && info.nFileSizeLow > 0 &&
                info.nFileSizeLow <= 8 * 1024 * 1024, "renderer source");
        output.value = CreateFileW(image.c_str(), GENERIC_WRITE, 0, &executable.attributes,
                                   CREATE_NEW, FILE_ATTRIBUTE_NORMAL, nullptr);
        require(output.value != INVALID_HANDLE_VALUE, "renderer staging");
        BYTE buffer[16384];
        DWORD copied = 0;
        while (copied < info.nFileSizeLow) {
            DWORD n = 0;
            require(ReadFile(input.value, buffer, sizeof(buffer), &n, nullptr) &&
                    n > 0 && n <= info.nFileSizeLow - copied, "renderer copy");
            writeBytes(output.value, buffer, n);
            copied += n;
        }
        require(FlushFileBuffers(output.value), "renderer flush");
        canary.value = CreateFileW(marker.c_str(), GENERIC_WRITE, 0, &privateFile.attributes,
                                   CREATE_NEW, FILE_ATTRIBUTE_NORMAL, nullptr);
        require(canary.value != INVALID_HANDLE_VALUE, "marker creation");
        writeBytes(canary.value, "host", 4);
    }

    void verifyMarker() const {
        Handle canary;
        canary.value = CreateFileW(marker.c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr,
                                   OPEN_EXISTING, FILE_FLAG_OPEN_REPARSE_POINT, nullptr);
        char data[5]{};
        DWORD n = 0;
        require(canary.value != INVALID_HANDLE_VALUE &&
                ReadFile(canary.value, data, sizeof(data), &n, nullptr) &&
                n == 4 && std::string(data, n) == "host", "marker read");
    }
};

// Windows resolves the package against the caller's Local AppData root
// when constructing the child environment. Never inherit the whole block.
wstring workerEnvironment(const Fixture &fixture)
{
    wchar_t root[MAX_PATH]{}, local[MAX_PATH]{};
    const DWORD n = GetSystemWindowsDirectoryW(root, MAX_PATH);
    require(n > 0 && n < MAX_PATH, "Windows directory");
    const DWORD length = GetEnvironmentVariableW(L"LOCALAPPDATA", local, MAX_PATH);
    require(length > 3 && length < MAX_PATH - 64 &&
            local[1] == L':' && local[2] == L'\\' &&
            GetDriveTypeW(wstring(local, 3).c_str()) == DRIVE_FIXED, "local app data");
    PWSTR folder = nullptr;
    const HRESULT status = GetAppContainerFolderPath(sidText(fixture.sid).c_str(), &folder);
    if (status != S_OK) throw Failure{"profile location", static_cast<DWORD>(status)};
    const wstring profile(folder);
    CoTaskMemFree(folder);
    const auto expected = wstring(local) + L"\\Packages\\" + fixture.name + L"\\AC";
    if (CompareStringOrdinal(expected.c_str(), -1, profile.c_str(), -1, TRUE) != CSTR_EQUAL)
        throw Failure{"profile binding", ERROR_INVALID_DATA};
    const auto attributes = GetFileAttributesW(profile.c_str());
    require(attributes != INVALID_FILE_ATTRIBUTES, "profile directory");
    if (!(attributes & FILE_ATTRIBUTE_DIRECTORY) || (attributes & FILE_ATTRIBUTE_REPARSE_POINT))
        throw Failure{"profile type", ERROR_INVALID_DATA};

    // Pass the base once. Windows redirects LOCALAPPDATA to this package's AC
    // folder. Supplying the redirected value as the base would nest Packages.
    const auto temp = profile + L"\\Temp";
    wstring block = wstring(L"LOCALAPPDATA=") + local + L'\0';
    block += wstring(L"SystemRoot=") + root + L'\0';
    block += L"TEMP=" + temp + L'\0';
    block += L"TMP=" + temp + L'\0';
    // The string terminator supplies the second NUL.
    return block;
}

struct Attributes {
    std::vector<BYTE> bytes;
    LPPROC_THREAD_ATTRIBUTE_LIST list = nullptr;
    Attributes() {
        SIZE_T n = 0;
        InitializeProcThreadAttributeList(nullptr, 3, 0, &n);
        require(n > 0 && n <= 65536, "attribute size");
        bytes.resize(n);
        list = reinterpret_cast<LPPROC_THREAD_ATTRIBUTE_LIST>(bytes.data());
        require(InitializeProcThreadAttributeList(list, 3, 0, &n), "attribute list");
    }
    ~Attributes() { DeleteProcThreadAttributeList(list); }
    template<class T> void add(DWORD_PTR key, T &value) {
        require(UpdateProcThreadAttribute(list, 0, key, &value, sizeof(value), nullptr, nullptr),
                "process attribute");
    }
};

void attest(HANDLE process, HANDLE job, PSID expected)
{
    BOOL assigned = FALSE;
    require(IsProcessInJob(process, job, &assigned) && assigned, "job membership");
    Handle token;
    require(OpenProcessToken(process, TOKEN_QUERY, &token.value), "renderer token");
    DWORD isApp = 0, size = 0;
    require(GetTokenInformation(token.value, TokenIsAppContainer, &isApp, sizeof(isApp), &size) &&
            isApp == 1, "AppContainer token");
    alignas(TOKEN_APPCONTAINER_INFORMATION) BYTE identity[
        sizeof(TOKEN_APPCONTAINER_INFORMATION) + SECURITY_MAX_SID_SIZE]{};
    require(GetTokenInformation(token.value, TokenAppContainerSid, identity, sizeof(identity), &size),
            "package identity");
    auto *actual = reinterpret_cast<TOKEN_APPCONTAINER_INFORMATION *>(identity)->TokenAppContainer;
    require(actual && EqualSid(actual, expected), "package SID");
    TOKEN_GROUPS capabilities{};
    require(GetTokenInformation(token.value, TokenCapabilities, &capabilities,
                                sizeof(capabilities), &size) &&
            capabilities.GroupCount == 0, "capability count");
    alignas(TOKEN_MANDATORY_LABEL) BYTE label[
        sizeof(TOKEN_MANDATORY_LABEL) + SECURITY_MAX_SID_SIZE]{};
    require(GetTokenInformation(token.value, TokenIntegrityLevel, label, sizeof(label), &size) &&
            IsWellKnownSid(reinterpret_cast<TOKEN_MANDATORY_LABEL *>(label)->Label.Sid,
                           WinLowLabelSid), "integrity level");
}

struct Worker {
    Handle input, output, job, process;
    DWORD pid = 0;
    ~Worker() {
        job.reset();
        if (process.value) WaitForSingleObject(process.value, 3000);
    }
    void start(const Fixture &fixture) {
        job.value = CreateJobObjectW(nullptr, nullptr);
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION policy{};
        policy.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE |
            JOB_OBJECT_LIMIT_ACTIVE_PROCESS | JOB_OBJECT_LIMIT_PROCESS_MEMORY;
        policy.BasicLimitInformation.ActiveProcessLimit = 1;
        policy.ProcessMemoryLimit = 64 * 1024 * 1024;
        require(job.value && SetInformationJobObject(job.value, JobObjectExtendedLimitInformation,
                                                     &policy, sizeof(policy)), "job policy");

        Handle reader, writer;
        SECURITY_ATTRIBUTES inherited{sizeof(SECURITY_ATTRIBUTES), nullptr, TRUE};
        require(CreatePipe(&reader.value, &input.value, &inherited, 4096) &&
                CreatePipe(&output.value, &writer.value, &inherited, 4096) &&
                SetHandleInformation(input.value, HANDLE_FLAG_INHERIT, 0) &&
                SetHandleInformation(output.value, HANDLE_FLAG_INHERIT, 0), "worker pipes");
        HANDLE handles[] = {reader.value, writer.value};
        SECURITY_CAPABILITIES caps{};
        caps.AppContainerSid = fixture.sid;
        Attributes attrs;
        attrs.add(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, handles);
        attrs.add(PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, caps);
        attrs.add(PROC_THREAD_ATTRIBUTE_JOB_LIST, job.value);

        STARTUPINFOEXW startup{};
        startup.StartupInfo.cb = sizeof(startup);
        startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        startup.StartupInfo.hStdInput = reader.value;
        startup.StartupInfo.hStdOutput = writer.value;
        startup.StartupInfo.hStdError = writer.value;
        startup.lpAttributeList = attrs.list;
        wstring environment = workerEnvironment(fixture);
        wstring command = L"\"" + fixture.image + L"\"";
        PROCESS_INFORMATION child{};
        SetLastError(ERROR_SUCCESS);
        const BOOL started = CreateProcessW(
            fixture.image.c_str(), command.data(), nullptr, nullptr, TRUE,
            CREATE_NO_WINDOW | CREATE_SUSPENDED | CREATE_UNICODE_ENVIRONMENT |
            EXTENDED_STARTUPINFO_PRESENT, environment.data(), fixture.directory.c_str(),
            &startup.StartupInfo, &child);
        if (!started) {
            const DWORD code = GetLastError();
            throw Failure{"renderer creation", code};
        }
        Handle thread;
        process.value = child.hProcess;
        thread.value = child.hThread;
        pid = child.dwProcessId;
        attest(process.value, job.value, fixture.sid);
        require(ResumeThread(thread.value) == 1, "renderer resume");
    }

    void live() const {
        const auto status = WaitForSingleObject(process.value, 0);
        if (status == WAIT_OBJECT_0) {
            DWORD code = 0;
            GetExitCodeProcess(process.value, &code);
            throw Failure{"unexpected worker exit", code};
        }
        require(status == WAIT_TIMEOUT, "process wait");
    }
    void quiet() const {
        live();
        DWORD available = 0;
        require(PeekNamedPipe(output.value, nullptr, 0, nullptr, &available, nullptr) &&
                available == 0, "unsolicited output");
    }

    // One reader per pipe. Only read data already present, and reject surplus
    // bytes before forwarding any complete response or sending a grant.
    void readExact(HANDLE pipe, BYTE *data, DWORD size) const {
        const auto start = GetTickCount64();
        const auto limit = pipe == output.value ? 5000 : 20000;
        for (;;) {
            live();
            require(GetTickCount64() - start < static_cast<ULONGLONG>(limit), "pipe deadline");
            DWORD available = 0;
            require(PeekNamedPipe(pipe, nullptr, 0, nullptr, &available, nullptr) &&
                    available <= size, "pipe framing");
            if (available == size) break;
            Sleep(1);
        }
        DWORD n = 0;
        require(ReadFile(pipe, data, size, &n, nullptr) && n == size, "pipe read");
        quiet();
    }
    void reap(DWORD expected) const {
        DWORD code = 0;
        require(WaitForSingleObject(process.value, 3000) == WAIT_OBJECT_0 &&
                GetExitCodeProcess(process.value, &code) && code == expected, "renderer exit");
        DWORD n = 0;
        BYTE grant = 3;
        require(!ReadFile(output.value, &grant, 1, &n, nullptr) &&
                GetLastError() == ERROR_BROKEN_PIPE, "pipe EOF");
        require(!WriteFile(input.value, &grant, 1, &n, nullptr) &&
                (GetLastError() == ERROR_NO_DATA || GetLastError() == ERROR_BROKEN_PIPE),
                "retired grant");
    }

    void relay(const Fixture &fixture, HANDLE owner, HANDLE reply) const {
        BYTE hello[4]{};
        readExact(owner, hello, sizeof(hello));
        require((hello[0] | hello[1] << 8) >= 49152 && hello[2] &&
                (hello[3] == 'J' || hello[3] == 'S'), "owner binding");
        writeBytes(input.value, hello, sizeof(hello));
        BYTE evidence = 0;
        readExact(output.value, &evidence, 1);
        require(evidence == 'D' || evidence == 'T', "canary response");
        fixture.verifyMarker();
        writeBytes(reply, &pid, sizeof(pid));
        writeBytes(reply, &evidence, 1);

        // At most 4 + 16 * 2 + 1 command bytes ever enter the 4096-byte pipe.
        for (BYTE next = 1; next <= 17; ++next) {
            BYTE command = 0;
            readExact(owner, &command, 1);
            if (!command) {
                writeBytes(input.value, &command, 1);
                return reap(0);
            }
            require(command == next && next <= 16, "serial");
            writeBytes(input.value, &command, 1);
            BYTE request[6]{};
            readExact(output.value, request, sizeof(request));
            writeBytes(reply, request, sizeof(request));
            BYTE action = 0;
            readExact(owner, &action, 1);
            if (action == 255) {
                require(TerminateJobObject(job.value, 42), "renderer termination");
                return reap(42);
            }
            require(action == 0 || action == 1 || action == 3, "grant mask");
            writeBytes(input.value, &action, 1);
            if (!action) return reap(1);
            BYTE tile[64]{};
            readExact(output.value, tile, sizeof(tile));
            writeBytes(reply, tile, sizeof(tile));
        }
    }
};
} // namespace

int main(int argc, char **)
{
    try {
        const auto input = GetStdHandle(STD_INPUT_HANDLE);
        const auto output = GetStdHandle(STD_OUTPUT_HANDLE);
        require(argc == 1 && GetFileType(input) == FILE_TYPE_PIPE &&
                GetFileType(output) == FILE_TYPE_PIPE, "controller pipes");
        Fixture fixture;
        fixture.stage();
        fixture.verifyMarker();
        {
            Worker worker;
            worker.start(fixture);
            worker.relay(fixture, input, output);
        }
        fixture.verifyMarker();
        require(fixture.clean(), "cleanup");
        return 0;
    } catch (const Failure &failure) {
        std::fprintf(stderr, "Renderer isolation failed at %s (%lu)\n", failure.stage, failure.error);
    } catch (...) {
        std::fputs("Renderer isolation failed\n", stderr);
    }
    return 1;
}
