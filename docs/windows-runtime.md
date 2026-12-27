# Windows x64 runtime for the connected desktop

Use this procedure for the local WEBwarden 0.0.1 lab. Keep the experiment off the release path. The earlier [desktop measurements](connected-window.md) used different DLLs. Rebuild both sides of any comparison with the same kit.

## Check the recorded runtime before copying it

Use the trusted Linux checkout as an ordinary user. Set `RUNTIME` to the canonical absolute path of the private directory containing **only** the 17 DLLs, `qt.conf` and `verify-runtime.exe`. The only subdirectory is `platforms`, containing `qwindows.dll`. Keep the application, service, test executables, sidecar manifests and disposable TLS fixture separate until this check succeeds.

```sh
python3 -BI tools/windows_runtime.py "$RUNTIME"
```

The [read-only verifier](../tools/windows_runtime.py) checks exact case, byte lengths and SHA-256 values pinned outside the runtime. It rejects extra entries, special files, links, group or other access and non-owner files. It walks each path component without following symlinks, hashes in bounded chunks and reopens the inventory to detect changes. Use a short path without a trailing slash. The recorded manifest digest over the 19 lines in the [inventory test](../tests/test_windows_runtime.py) is `4b4b37815495799910cd63fcf6cd641c04bb67e4898a91a87878c9c821ff3ac5`.

The checkout, build tools, user account, mount namespace and directory ancestors must be trusted. Detection of concurrent in-place writes depends on filesystem timestamp precision. Require exclusive access throughout staging. A same-user writer could replace files after inspection. Verify the complete, final read-only input volume against a separately retained manifest before boot, including every executable, plugin, sidecar and fixture. Do not copy deployment helpers, a second Qt directory or an alternate crypto provider into the image.

## Rebuild the dependencies

Use a fresh private directory outside the checkout on Fedora 45 x86_64. The commands below use Bash, a full path `ROOT` to the checkout and a full path `KIT` to that directory. Work with an empty home and no inherited compiler, Qt or loader overrides. Keep the original artifacts and the rebuild separate. PE timestamps, paths and different package builds can change the bytes. A new kit needs fresh provenance checks, target tests, reviewed new pins and a new inventory test digest. The verifier has no bypass or automatic pin update. A local repeat with the recorded PE timestamps reproduced zlib and the probe byte for byte. Relinking the original Qt object files with the original relative output paths reproduced QtCore. QtGui, QtWidgets and qwindows each differed at two byte positions in the PE checksum and export timestamp. No artifacts were edited to force matches.

The recorded build used Fedora 45 release and updates, CMake 4.3.0-7, Ninja 1.13.2-6, GCC and MinGW GCC 16.2.1-3, binutils 2.46.0-2, MinGW-w64 CRT 14.0.0-3 and headers 14.0.0-2. Host Qt tools and the initial MinGW SDK were 6.12.1-1. Key target dependencies were FreeType 2.14.3-3, HarfBuzz 15.0.0-1, GLib 2.90.2-1, libpng 1.6.59-1 and PCRE2 10.49-1.

Use only the official Fedora repositories. In the recorded lab all 94 downloaded RPMs, including separate fallback build tools, passed signature and payload checks. The Fedora 45 signer fingerprint was `4F50A6114CD5C6976A7F1179655A4B02F577861E`. Verify it against an independently trusted Fedora 45 keyring. DNF resolves against the installed host packages, so the exact download count can differ. This example uses a disposable Fedora build environment with standard development tools already present.

```bash
set -euo pipefail
umask 077
cd "$KIT"
mkdir home tmp rpms root sources fixed fixed/bin fixed/lib fixed/include
export HOME=$KIT/home TMPDIR=$KIT/tmp
dnf --repo=fedora --repo=updates --setopt=install_weak_deps=False \
    download --destdir=rpms --resolve --together mingw64-gcc-c++ mingw64-qt6-qtbase \
    qt6-qtbase-devel.x86_64 qt6-qtbase.x86_64 qt6-qtbase-gui.x86_64 \
    gcc-c++.x86_64 cmake.x86_64 ninja-build.x86_64 rhash.x86_64
for rpm in rpms/*.rpm; do
    report=$(LC_ALL=C rpmkeys --checksig -v "$rpm")
    grep -Eq 'Header OpenPGP .+ signature, key fingerprint: 4f50a6114cd5c6976a7f1179655a4b02f577861e: OK' <<<"$report"
    grep -q 'Payload SHA256 digest: OK' <<<"$report"
    rpm2cpio "$rpm" | (cd root && cpio --quiet --no-absolute-filenames -idm)
done
export HOST=$KIT/root/usr
export TARGET=$HOST/x86_64-w64-mingw32/sys-root/mingw
export PATH=$HOST/bin:/usr/bin LD_LIBRARY_PATH=$HOST/lib64
export PKG_CONFIG_LIBDIR=$TARGET/lib/pkgconfig PKG_CONFIG_SYSROOT_DIR=$KIT/root
```

Fetch the [zlib 1.4 archive](https://zlib.net/), [QtBase 6.12.1 archive](https://download.qt.io/official_releases/qt/6.12/6.12.1/submodules/qtbase-everywhere-src-6.12.1.tar.xz.mirrorlist) and [Qt 6.12 security patch](https://download.qt.io/official_releases/qt/6.12/CVE-2026-124650-qtbase-6.12.diff.mirrorlist) over HTTPS. Verify the publisher hashes before extracting or applying anything. These are upstream hash checks. They do not establish an independent code-signing identity.

```bash
cd "$KIT/sources"
curl --fail --location --proto '=https' --proto-redir '=https' --fail-early \
    -O https://zlib.net/zlib-1.4.tar.xz \
    -O https://download.qt.io/official_releases/qt/6.12/6.12.1/submodules/qtbase-everywhere-src-6.12.1.tar.xz \
    -O https://download.qt.io/official_releases/qt/6.12/CVE-2026-124650-qtbase-6.12.diff
sha256sum --check - <<'HASHES'
4f11c512053d7bab8d9e9b89bde3575add3e4c50a383b42ef6cb837035fc5a7c  zlib-1.4.tar.xz
cd837bb9fd631e20439a04eaa0c2f252f19ad92fdf5adf10229d0fbc2fab2d53  qtbase-everywhere-src-6.12.1.tar.xz
812f1e21def071abf5289fb6a117c055bafcbece00c1b7a16426d5a32cae1e40  CVE-2026-124650-qtbase-6.12.diff
HASHES
tar -xf zlib-1.4.tar.xz
tar -xf qtbase-everywhere-src-6.12.1.tar.xz
cd zlib-1.4
SOURCE_DATE_EPOCH=1798325840 make -j5 -f win32/Makefile.gcc PREFIX=x86_64-w64-mingw32- \
    LOC="-fstack-protector-strong -fno-strict-overflow" \
    LDFLAGS="-Wl,--dynamicbase,--high-entropy-va,--nxcompat" zlib1.dll
cp zlib.h zconf.h "$KIT/fixed/include/"
cp libz.dll.a "$KIT/fixed/lib/"
cp zlib1.dll "$KIT/fixed/bin/"
cd ../qtbase-everywhere-src-6.12.1
patch=../CVE-2026-124650-qtbase-6.12.diff
git apply --check --include='src/*' "$patch"
git apply --include='src/*' "$patch"
git apply --reverse --check --include='src/*' "$patch"
```

The production filter applies all five FreeType, DirectWrite and shared font-engine source changes from upstream commit `277022d93a3323e280e18713b718f88034f108b5`. The Qt test hunks did not match the archive and the binary test fixture lacked a full index line. No malformed-font regression test was run.

## Build Qt and the desktop

```bash
cd "$KIT"
cat >mingw.cmake <<'CMAKE'
set(CMAKE_SYSTEM_NAME Windows)
set(CMAKE_SYSTEM_PROCESSOR x86_64)
set(CMAKE_C_COMPILER "$ENV{HOST}/bin/x86_64-w64-mingw32-gcc")
set(CMAKE_CXX_COMPILER "$ENV{HOST}/bin/x86_64-w64-mingw32-g++")
set(CMAKE_RC_COMPILER "$ENV{HOST}/bin/x86_64-w64-mingw32-windres")
set(CMAKE_FIND_ROOT_PATH "$ENV{TARGET}")
set(CMAKE_FIND_ROOT_PATH_MODE_PROGRAM NEVER)
set(CMAKE_FIND_ROOT_PATH_MODE_LIBRARY ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_INCLUDE ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_PACKAGE ONLY)
CMAKE
cmake -S sources/qtbase-everywhere-src-6.12.1 -B qt-cross -GNinja \
    -DCMAKE_TOOLCHAIN_FILE="$KIT/mingw.cmake" -DQT_QMAKE_TARGET_MKSPEC=win32-g++ \
    -DQT_HOST_PATH="$HOST" -DQT_HOST_PATH_CMAKE_DIR="$HOST/lib64/cmake" \
    -DQT_BUILD_EXAMPLES=OFF -DQT_BUILD_TESTS=OFF -DQT_BUILD_TOOLS_BY_DEFAULT=OFF \
    -DQT_UNITY_BUILD=ON -DQT_UNITY_BUILD_BATCH_SIZE=6 -DFEATURE_precompile_header=ON \
    -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX="$KIT/qt-win" \
    -DCMAKE_CXX_FLAGS="-fstack-protector-strong -fno-strict-overflow" \
    -DCMAKE_C_FLAGS="-fstack-protector-strong -fno-strict-overflow" \
    -DCMAKE_SHARED_LINKER_FLAGS="-Wl,--dynamicbase,--high-entropy-va,--nxcompat" \
    -DFEATURE_openssl=OFF -DFEATURE_system_zlib=ON -DFEATURE_system_png=ON \
    -DZLIB_INCLUDE_DIR="$KIT/fixed/include" -DZLIB_LIBRARY="$KIT/fixed/lib/libz.dll.a" \
    -DFEATURE_system_freetype=ON -DFEATURE_system_harfbuzz=ON -DFEATURE_system_pcre2=ON
SOURCE_DATE_EPOCH=1798326217 ninja -C qt-cross -j8 Core
SOURCE_DATE_EPOCH=1798326392 ninja -C qt-cross -j8 Gui
SOURCE_DATE_EPOCH=1798326565 ninja -C qt-cross -j8 Widgets EntryPointImplementation
SOURCE_DATE_EPOCH=1798326580 ninja -C qt-cross -j8 QWindowsIntegrationPlugin
cmake -S "$ROOT/desktop" -B desktop -GNinja -DCMAKE_BUILD_TYPE=Release -DCMAKE_SKIP_RPATH=ON \
    -DCMAKE_TOOLCHAIN_FILE="$KIT/qt-cross/lib/cmake/Qt6/qt.toolchain.cmake" \
    -DQT_CHAINLOAD_TOOLCHAIN_FILE="$KIT/mingw.cmake" -DQT_HOST_PATH="$HOST" \
    -DQT_HOST_PATH_CMAKE_DIR="$HOST/lib64/cmake" -DCMAKE_PREFIX_PATH="$KIT/qt-cross" \
    -DCMAKE_CXX_FLAGS=-Werror -DCMAKE_AUTORCC_EXECUTABLE="$HOST/lib64/qt6/libexec/rcc" \
    -DCMAKE_AUTORCC_OPTIONS=--no-zstd
cmake --build desktop --parallel 3
```

Stage only the modules used by this build in a new directory. The [probe](../tools/windows/verify_runtime.cpp) is compiled against the same headers and libraries. Leave its optional fallback macro undefined.

```bash
mkdir patched patched/platforms
cp qt-cross/bin/Qt6{Core,Gui,Widgets}.dll fixed/bin/zlib1.dll patched/
cp qt-cross/plugins/platforms/qwindows.dll patched/platforms/
for lib in iconv libbz2-1 libfreetype-6 libgcc_s_seh-1 libglib-2.0-0 libharfbuzz-0 \
    libintl-8 libpcre2-16-0 libpcre2-8-0 libpng16-16 libstdc++-6 libwinpthread-1; do
    install -m 600 "$TARGET/bin/$lib.dll" patched/
done
printf '[Paths]\nPrefix=.\nPlugins=.\n' >patched/qt.conf
cp "$ROOT/tools/windows/verify_runtime.cpp" verify-runtime.cpp
headers=$KIT/qt-cross/include
SOURCE_DATE_EPOCH=1798326586 x86_64-w64-mingw32-g++ -std=c++17 -Wall -Wextra -Wpedantic -Werror -O2 \
    -fstack-protector-strong -fno-strict-overflow -Wl,--dynamicbase,--high-entropy-va,--nxcompat \
    -I"$KIT/fixed/include" -I"$headers" -I"$headers/QtCore" -I"$headers/QtGui" \
    -I"$headers/QtWidgets" -DQT_CORE_LIB -DQT_GUI_LIB -DQT_WIDGETS_LIB verify-runtime.cpp \
    -L"$KIT/fixed/lib" -L"$KIT/qt-cross/lib" -lQt6Widgets -lQt6Gui -lQt6Core -lz \
    -o patched/verify-runtime.exe
LC_ALL=C
export LC_ALL
sha256sum patched/*.dll patched/platforms/*.dll patched/verify-runtime.exe patched/qt.conf >runtime.sha256
sha256sum --check runtime.sha256
sha256sum runtime.sha256
```

## Verification and release limits

Inspect `x86_64-w64-mingw32-objdump -p` on all three desktop executables, the probe and every DLL, including the plugin. Require PE x64, `DYNAMIC_BASE`, `HIGH_ENTROPY_VA` and `NX_COMPAT`. Match every named local import against the corresponding export table. Review the system imports separately. The recorded kit smoke build resolved 6,283 named imports over 52 local dependencies, counting each importing and exporting pair once. This count can change with the application. Reject missing symbols, unreviewed dependencies and extra modules. Confirm all three application manifests have `asInvoker` and `uiAccess="false"`.

Follow the [isolated guest procedure](connected-window.md). Run `verify-runtime.exe` without arguments beside the modules in a clean environment. Require exit status zero. It checks paths of selected modules after loading, Qt and zlib versions, a SHA-256 test vector, compression roundtrip, a small image and the expected absence of selected networking DLLs. It cannot attest a different process or exclude transient loads. Repeat the connected tests on the same input.

- **zlib, high.** [zlib 1.4](https://zlib.net/) fixes CVE-2026-85091. No direct `gz*` import appeared in the inspected callers. Recheck all ABI assumptions, including older third-party DLLs, before distribution.
- **OpenSSL.** Qt uses its built-in hash implementation. The recorded PE graph has no libcrypto, libssl or Qt Network module. OpenSSL headers were detectable at configuration time. No Qt TLS plugin is staged. WardenCore still handles TLS through its locked Rust stack. A separate OpenSSL 3.5.10 experiment applied upstream fixes for [CVE-2026-120664](https://github.com/openssl/openssl/commit/7b8b76968ed09e0d9b9e4a920f269c4b639953f9) and [CVE-2026-95690](https://github.com/openssl/openssl/commit/efa1372d949a1ceb61063aa4cd9fb89caeca1257) to the source. Only libcrypto was rebuilt after patching. Neither library belongs to this kit. See the [OpenSSL December bulletin](https://openssl-library.org/news/secadv/20261222.txt).
- **Qt, medium.** [CVE-2026-124650](https://www.qt.io/blog/security-advisory-cve-2026-124650-qt) affects the original QtGui. The patched Windows build contains the depth guard diagnostic in the FreeType object and QtGui DLL. The default limit is 100. DirectWrite 3 is enabled. DirectWrite COLRv1 is unavailable in this MinGW configuration. ICU and Fontconfig are disabled. No backport was verified in the Linux Fedora 6.12.1 package. [CVE-2026-131915](https://www.qt.io/blog/security-advisory-cve-2026-131915-qt) was fixed upstream in 6.12.1.
- **Build warnings and coverage.** The desktop used compiler warnings as errors. Upstream Qt emitted six GCC string operation warnings in the message authentication code path, one linkage warning in QTextFormatPrivate and an array bounds warning in the foreign-window path. The application does not directly invoke the message authentication or foreign-window APIs. Investigate these warnings before release. CMake reported missing deployment helpers, a C++/WinRT feature limitation, an unused precompile_header option and an SBOM policy warning. No automatic deployment was used. The native dependency, platform, compiler and system DLL review remains incomplete.

The desktop team owns the runtime retest and remaining upstream checks. The design review applies [OWASP ASVS 5.0.0](https://owasp.org/www-project-application-security-verification-standard/) V15 by analogy, [ANSSI DevSecOps v1.0](https://messervices.cyber.gouv.fr/documents-guides/anssi_essentiels_devsecops_v1.0.pdf), [CWE-426](https://cwe.mitre.org/data/definitions/426.html), [CWE-494](https://cwe.mitre.org/data/definitions/494.html), [CWE-367](https://cwe.mitre.org/data/definitions/367.html) and [CWE-674](https://cwe.mitre.org/data/definitions/674.html). Keep distribution blocked pending Linux remediation, independent target qualification and review of the remaining warnings. No certification is implied.
