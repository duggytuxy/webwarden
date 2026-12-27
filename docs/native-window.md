# WEBwarden 0.0.1 native window

For the current build, run and verify the [connected desktop lab](connected-window.md). The window now requires its matching WardenCore service, real loopback TLS and a checked raster. The evidence below documents the earlier, offline baseline. Its executables and connection measurements do not describe the new path.

## Earlier offline implementation

Qt Widgets owned the top-level window, a single tab strip and the address selector. An offline control process evaluated policy in memory for five synthetic pages and three warnings. The experiment established that no host browser was needed. DNS choices were previews. The original [HTML experiment](desktop-lab.md) remains available separately.

## Shared interface checks

- Change theme, language and tab orientation. Open settings with Ctrl+, and dismiss a panel with Escape. Narrow windows collapse the vertical labels or hide the strip while the drawer is open.
- Open a new tab with Ctrl+T. Use Ctrl+L to choose a page. Check back, forward, home and Ctrl+W. A maximum of 12 live tabs and 64 history entries per tab keeps this desktop experiment bounded.
- Open the shield. Change a rule and wait for confirmation. Check the winning scope in order of precedence, from tab to site within a container, then container and profile. A pause preserves the manual deny. A new isolated context has separate settings. Renaming a container changes its label only. Closing the window ends the session.
- Select the three warning fixtures. Confirm the risk, the reason and a safe return. Never infer transport security from an ordinary page icon.

## Offline baseline from 26 December 2026

The local baseline is tree `ed62887d5e4b1f153fec6e98725a948c7bb2a5dccf43b6f911c626ce94e8a645` on top of `034ddd221bc9228d33be81ea14a90f6b88fa68f41ecb9345247daa16720d4a2a`. SHA-256 of the full-index binary Git diff from that tree for `desktop` and `ui` is `e3c277af00b571a7c489af3c3e63b1771d71d491f01d32778fa9494bbae3e71d`. No change to either Rust manifest, lockfile, service or controller.

| Recorded check | Fedora 45 x86_64 | Windows 11 Enterprise Evaluation x64 |
| --- | --- | --- |
| Display | Private i3 on Xvfb, 1440 x 900 | KVM, 25H2 build 26200.6584, 1440 x 900 |
| Application | One managed client, 1436 x 874 | One top-level application window, 1400 x 772 client |
| Child process | One controls process | One controls process |
| Window and child memory snapshot | 56,432 and 2,344 KiB RSS | 58,200,064 and 4,280,320 bytes working set |
| Repeated open, navigate, close | 20 cycles, 60 actions in 1,086 ms | 20 cycles, 60 actions in 1,146 ms |
| Session and widget suites | Both passed, including Unix transport failures | Both passed, integration path only for the session suite |
| Application SHA-256 | `44bc09fa1c4e9e9323ddf5956ac1eee78be8bf97df428f12cd50b83ed1bff44a` | `e35a0ded1ef8ced3e74c77d05b6fd72ac89bf1ac2dc1f61292f70e100d00dd43` |

Times include the test event loop and are single observations. They cannot establish frame latency or a performance comparison. The Windows VM had no network adapter. Secure Boot was checked against the exact registry value and all three exit codes were checked independently. The offline audit desktop used an administrator session and displayed an expired evaluation watermark. The OS version and build came from the guest registry and version command. The process snapshot found no Edge, WebView, WebEngine or Chromium module in the GUI. Linux had no external route and no host browser process in its private display session. These checks cover one launch per platform, with the controller as the only observed application child.

The [session suite](../desktop/session_test.cpp) tests the real child. On Unix it also injects failed startup and transport cases using a disposable test sibling. The [widget suite](../desktop/window_test.cpp) covers both layouts, language switching, themes, tab limits, scoped choices, warning recovery, renaming and DNS choices. The corrected drawer sequence also passed at 760 x 720 offscreen. Independent geometry checks exercised nine widths from 700 to 1440, both languages and both orientations.

## Defensive review and release conditions

The desktop and controller reviewers used [OWASP ASVS 5.0.0](https://owasp.org/www-project-application-security-verification-standard/) V8, V13 and V15 by analogy, [ANSSI DevSecOps v1.0](https://messervices.cyber.gouv.fr/documents-guides/anssi_essentiels_devsecops_v1.0.pdf), [ANSSI Rust guidance](https://anssi-fr.github.io/rust-guide/) and the [Rust reference](https://doc.rust-lang.org/reference/unsafety.html) as consulted on 26 December 2026. No certification is implied.

- **Decision integrity, medium, fixed.** The GUI now disables pending actions and displays a changed choice only after a coherent reply. The pipe client checks command grammar, sequence, tab, site, context and derived policy. One request may be outstanding. The command limit is 64 bytes, the original reply limit was 384 bytes and the timer is 3.5 seconds. A mismatch, timeout or lost child clears the previous view. The independent decoder check accepted 1,548 valid frames and rejected 18,576 mutations. The follow-up review covered stale scope, delayed acknowledgement and malformed replies. See [CWE-20](https://cwe.mitre.org/data/definitions/20.html), [CWE-451](https://cwe.mitre.org/data/definitions/451.html) and [CWE-770](https://cwe.mitre.org/data/definitions/770.html). The trusted controller is a prerequisite. Frame checks do not sandbox a hostile binary or bound all OS and Qt buffers.
- **Loader trust, high if the installation is writable by another principal.** Use an absolute verified sibling path, no command shell, a restricted child environment and trusted plugins. Linux rejects group or world write access to the immediate application directory or controller. The OS can load libraries before main. Files can change between checks and execution. Packaging must enforce ownership, ACLs and signed components before deployment. See [Qt process launch](https://doc.qt.io/qt-6/qprocess.html), [Qt plugins](https://doc.qt.io/qt-6/deployment-plugins.html), [CWE-78](https://cwe.mitre.org/data/definitions/78.html), [CWE-426](https://cwe.mitre.org/data/definitions/426.html) and [CWE-367](https://cwe.mitre.org/data/definitions/367.html).
- **Display and privacy, low, fixed within the tested layouts.** Rechecked centering, container labels, selection acknowledgement, provider choice and narrow drawers. The UI uses embedded translations and artwork. Container labels stay in the window. No site payload, user account, prompt or profile is needed. Use synthetic data for captured screens. See [CWE-532](https://cwe.mitre.org/data/definitions/532.html). Live transfers, managed policy, private browsing and extension permissions are outside this path.

### Dependency review

The desktop team owns the runtime update and retest. Both builds used Qt 6.12.1, CMake 4.3.0 and GCC 16.2.1 with C++ compiler warnings treated as errors. Windows CMake configuration emitted warnings about deployment helpers and cross-toolchain configuration. The lab selected tool paths explicitly, used the host resource compiler with `--no-zstd` for the target Qt kit and did not invoke automatic deployment. Rust and Cargo 1.100.1 produced the controller. Linux used PIE, RELRO and immediate binding. Windows used MinGW-w64, ASLR, high entropy and NX. See the [toolchain and RustSec review](windows-network.md) for both locked graphs. The root controller has no external crates. The separate network graph was checked against [RustSec bc59f0e](https://github.com/RustSec/advisory-db/tree/bc59f0e1a3b483937cc168f612e1fee83e0216ec) manually. No new Rust unsafe code, FFI, build script or macro was added. C++ and native Qt remain memory-unsafe dependencies. Signed packages and checked hashes only establish provenance for the components inspected.

| Component | Evidence and remaining work before distribution |
| --- | --- |
| Windows zlib 1.3.2-2 | **High, release blocked.** [CVE-2026-85091](https://github.com/madler/zlib/releases/tag/v1.4) concerns repeated `gz*` writes after an underlying write failure. No matching direct import was observed, and no backport was established. Replace with a verified fixed build such as 1.4 and retest. The distinct [GDAL issue CVE-2026-4738](https://github.com/OSGeo/gdal/pull/12244) involves an absent component. |
| Windows libcrypto 3.2.4-5 | [Unsupported upstream line](https://openssl-library.org/post/2025-11-25-eol-32/). [CVE-2025-9230 and 9231](https://openssl-library.org/news/vulnerabilities-3.2/) are moderate, 9232 is low. Upstream fixes are in 3.2.6. No CMS decryption, ARM64 SM2 or OpenSSL HTTP client path is used here. Replace with a supported runtime and retest. The Linux host's 4.0.4 advisory limits are recorded in the [network review](windows-network.md). |
| Qt 6.12.1 | [CVE-2026-124650](https://www.qt.io/security-advisories?search=CVE-2026-124650), medium, font parsing and stack exhaustion. Use trusted host fonts only. Verify a patched kit before release. [Qt advisories](https://wiki.qt.io/List_of_known_vulnerabilities_in_Qt_products) for CVE-2026-101201, 105924, 116337 and 131915 exclude this version or involve the unused Qt Network path. |
| Other libraries | Expat 2.11.0 is outside the [CVE-2026-124317 range through 2.10.0](https://github.com/libexpat/libexpat/pull/1492). MinGW FreeType 2.14.3-3 and libstdc++ 16.2.1-3 package records indicate fixes for [CVE-2026-95512](https://access.redhat.com/errata/RHSA-2026:74952) and [CVE-2026-125709](https://access.redhat.com/errata/RHSA-2026:100125), both medium. Verify host backports separately. |

Coverage of transitive native libraries, build tools, Windows system DLLs, platform plugins and distribution backports is incomplete. Release engineering must recheck advisories and [Qt distribution terms](https://doc.qt.io/qt-6/licensing.html) before packaging. Repeat with patched dependencies, standard Windows accounts, real hardware, Wayland, assistive technology, mixed scaling, failure injection on Windows and installation or upgrade tests. Keep desktop qualification open.
