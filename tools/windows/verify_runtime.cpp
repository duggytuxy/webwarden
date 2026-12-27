#include <QtCore/QByteArray>
#include <QtCore/QCryptographicHash>
#include <QtGui/QImage>
#include <QtWidgets/QApplication>
#include <windows.h>
#include <zlib.h>
#include <cstdio>
#include <cstring>
#include <string>
#ifdef HAVE_LOCAL_CRYPTO
#include <openssl/crypto.h>
#endif

static bool sibling(const wchar_t *leaf, const wchar_t *subdir = L"")
{
    wchar_t current[32768], path[32768];
    const auto mod = GetModuleHandleW(leaf);
    const auto used = GetModuleFileNameW(nullptr, current, 32768);
    if (!mod || used == 0 || used == 32768) return false;
    const auto count = GetModuleFileNameW(mod, path, 32768);
    if (count == 0 || count == 32768) return false;
    const std::wstring exe(current, used);
    const auto slash = exe.rfind(L'\\');
    if (slash == std::wstring::npos) return false;
    const auto expected = exe.substr(0, slash + 1) + subdir + leaf;
    return CompareStringOrdinal(expected.c_str(), -1, path, -1, TRUE) == CSTR_EQUAL;
}

int main(int argc, char **argv)
{
    QApplication app(argc, argv);
    if (argc != 1 || std::strcmp(qVersion(), "6.12.1") != 0 ||
        std::strcmp(zlibVersion(), "1.4") != 0) return 1;
    if (!sibling(L"Qt6Core.dll") || !sibling(L"Qt6Gui.dll") || !sibling(L"Qt6Widgets.dll")
        || !sibling(L"zlib1.dll") || !sibling(L"qwindows.dll", L"platforms\\")) return 2;
    const QByteArray text("abc");
    if (QCryptographicHash::hash(text, QCryptographicHash::Sha256).toHex()
        != "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad") return 3;
    if (qUncompress(qCompress(text)) != text) return 4;
    QImage img(16, 16, QImage::Format_ARGB32);
    if (img.isNull()) return 5;
    img.fill(Qt::blue);
    if (img.pixel(5, 5) != 0xff0000ffu) return 6;
    if (GetModuleHandleW(L"Qt6Network.dll") || GetModuleHandleW(L"libssl-3-x64.dll")) return 7;
#ifdef HAVE_LOCAL_CRYPTO
    if (!sibling(L"libcrypto-3-x64.dll") || OPENSSL_version_major() != 3 ||
        OPENSSL_version_minor() != 5 || OPENSSL_version_patch() != 10) return 8;
    std::puts("Qt 6.12.1, qwindows, zlib 1.4, libcrypto 3.5.10, SHA-256 and compression passed.");
#else
    if (GetModuleHandleW(L"libcrypto-3-x64.dll")) return 9;
    std::puts("Qt 6.12.1, qwindows, zlib 1.4, SHA-256 and compression passed. No libcrypto-3-x64.");
#endif
    return 0;
}
