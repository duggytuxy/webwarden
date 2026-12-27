# WEBwarden 0.0.1 connected desktop

The [native window](../desktop/window.cpp) starts a separate [WardenCore process](../native/src/desktop.rs). Open the Journal tab and select the globe next to the address. The drawer identifies the actual TLS peer, the scope of the test and the resources received at the server. A local fixture certificate cannot authenticate the name in the address selector.

This is a fixed workload on IPv4 loopback. The five example pages use a synthetic media catalog. No external URL, DNS lookup, credential, saved profile, arbitrary markup, JavaScript or system trust store is involved. The signed extension comparison and the [isolated Linux renderer](renderer-dispatch.md) are separate experiments. The desktop uses the same Rust grant checks and raster routines in the trusted service process on both systems. It does not host an untrusted site renderer.

## One navigation

1. The window sends one numbered command through its private pipe. The [panel](../src/controls.rs) applies the change to a live tab and document. A command cannot select a peer, change a receipt or name a file.
2. The [network service](../src/network.rs) authorizes each typed destination. The [desktop transport](../native/src/desktop_tls.rs) creates a fresh loopback pair for each allowed exchange. Both endpoint addresses must match. The listener closes before the handshake. A transient accept may wait under the original two-second deadline. No TLS failure causes another connection attempt.
3. The [HTTPS client](../native/src/transport.rs) completes TLS 1.3 chain and name checks before writing a GET. The local server checks SNI, path, sequence, authority and protocol. A joined server task must confirm the same destination. The client requires an exact response and authenticated close. No redirect, ambient proxy, resumption or platform root is accepted.
4. The response from `media.test` contains exactly five fixed scene identifiers. The panel selects the entry for the current site. Rust checks the decision revision, attempt counts and grant mask, verifies the 8 by 8 tile, then [rasterizes](../src/raster.rs) a 350 by 100 scene. The image data is generated locally. The server delivers the catalog, not an image file.
5. The [Qt pipe client](../desktop/session.cpp) accepts only a matching versioned frame. One command is limited to 64 bytes before LF. The WW3 reply is capped at 4,096 bytes including LF. Its first # ends the header within the first 384 bytes. A local view has no payload. An approved scene carries a 64-byte grant tile and a bounded run-length encoding of exactly 35,000 palette indices. Qt checks the sequence, tab, site, context, effective settings, receipts, tile and all color indices. A lost child, contradiction or 3.5-second timeout retires the session. There is no fallback to the old offline controller.

| Selected document | Server evidence | Display |
| --- | --- | --- |
| Home | No request | Local start page without a connection claim |
| Five ordinary pages, Essential, Balanced or Enhanced | One authenticated media request | Checked scene and three denied resources |
| Ordinary page, Pause | Media, tracker and beacon received | Checked scene, one manual block |
| Suspected impersonation, malicious page or data disclosure | No request | Local warning, no inherited scene or TLS receipt |
| Incorrect certificate name | TLS rejected before the HTTP request | Unavailable state without a grant |

## Reproduce in a trusted, isolated lab

Use a private checkout with no other writers, an ordinary user and matching libraries. Build with the [existing Rust prerequisites](lab.md), CMake 3.21 or later, C++17 and Qt 6.12 Core, Gui, Widgets and a platform plugin. The Linux launcher requires Python 3, OpenSSL with the options used by the [certificate generator](../tools/windows_certificates.py) and a private executable temporary directory. The test session must have a trusted local display. Use the existing isolated lab for qualification. The convenience launcher does not isolate a host desktop.

From the Linux project root, with the default Cargo target directory and a single-configuration CMake generator, use a fresh output directory.

```sh
set -eu
umask 077
cargo build --manifest-path native/Cargo.toml --release --frozen
cmake -S desktop -B build/native-check -DCMAKE_BUILD_TYPE=Release -DCMAKE_SKIP_RPATH=ON
cmake --build build/native-check --parallel 3
mkdir -m 700 build/connected
install -m 700 build/native-check/WEBwarden build/connected/
install -m 700 native/target/release/wardencore-network build/connected/WardenCore
python3 -I tools/connected_desktop.py
```

The [launcher](../tools/connected_desktop.py) prepares a fresh private directory for each run. It removes the issuance workspace before starting the application, never installs a CA and removes the remaining material on ordinary exit. Check residual owner-only `/tmp/ww-session-*` directories after a host crash or SIGKILL. Never include a key, certificate or disk image in a release or evidence bundle.

For automated checks, start in a new empty directory outside Git with owner-only permissions. Set `ROOT` to the absolute repository path. Provision before copying the binaries and use an isolated network with loopback only. Keep the application directory read-only during testing and write results to a separate private directory.

```sh
python3 -BI "$ROOT/tools/connected_desktop.py" --stage
```

Place the two matching application binaries and both test programs beside the three generated files. Set `APP` to that directory. Run these checks from a new, empty results directory on a disposable graphical desktop.

```sh
set -eu
umask 077
"$APP/session_test"
"$APP/window_test"
python3 -BI "$ROOT/tools/connected_replay.py" --commands > commands.txt
(cd "$APP" && ./WardenCore) < commands.txt > frames.dat
python3 -BI "$ROOT/tools/connected_replay.py" --check < frames.dat
```

Repeat staging separately with `--stage-wrong-name`. Run that copy of `window_test --expect-rejection`. A missing child or failed initialization does not count as a certificate test. Require a working Home first. The ordinary suite saves five PNG captures and exercises a warning after a successful page.

On Windows x64, cross-build the native manifest for `x86_64-pc-windows-gnu`. Use the [checked Windows kit](windows-runtime.md), a host resource compiler with `--no-zstd` and the CMake target toolchain. Copy the service as `WardenCore.exe`, beside `WEBwarden.exe` and the two test programs. Include the Qt manifest sidecars, verified DLLs, `platforms/qwindows.dll` and local `qt.conf` with `Prefix` and `Plugins` set to `.`. Use a throwaway VM without a NIC, a read-only input volume and a separate results disk. Verify the input before boot and read bounded results only after shutdown. The [network test procedure](windows-network.md) remains separate.

## Format and redraw checks

Each token from 0x20 through 0xff uses the low nibble for a palette index from 0 through 15. Subtract one from the high nibble for a run length from 1 through 14. For 14, add a mandatory second byte minus 0x20. Reject control bytes, adjacent equal colors unless the preceding run contains 237 pixels, expansion overflow, incomplete lines and trailing data. Parse only the first header separator. A # inside the payload is data. The [replay](../tools/connected_replay.py) checks the original WW2 digest after independent expansion. Deploy both executables together. A protocol mismatch ends the session.

The per-window cache holds at most 48 fixed interface icons keyed by glyph and resolved color. A paper color change clears it. Page pixels, addresses, authorization results, receipts and user labels are never cached there. The transport shares only the immutable client configuration for one launch and requires a full handshake before each HTTP request. See the [repeat measurements and review](verification.md).

## Historical review and scope

The measurements below describe the initial uncompressed build. For current Windows prerequisites follow the [reviewed runtime procedure](windows-runtime.md).

The reviewed baseline was local tree `a4d1003e024efd6a0d16362f75b4b6af3e72eb65e47a4018a39855df5a173bbc` on top of `034ddd221bc9228d33be81ea14a90f6b88fa68f41ecb9345247daa16720d4a2a`. SHA-256 of the full-index binary Git diff against that tree for `desktop native src ui tools tests` was `5d35f8c40ae7581481b871d4960c36e4ae0ca685125f9d8604f43f4384a99f8c`. Independent reviewers checked the design and candidate on 26 December 2026.

| Risk and owner | Control and retest |
| --- | --- |
| Wrong destination or certificate, high impact, network team. [CWE-918](https://cwe.mitre.org/data/definitions/918.html), [CWE-295](https://cwe.mitre.org/data/definitions/295.html), [CWE-297](https://cwe.mitre.org/data/definitions/297.html) | The TCP peer, SNI, hostname, protocol, application bytes and server receipt must agree. Wrong name, issuer, signature, validity interval in either direction and key purpose failed on Linux. No arbitrary URL or certificate override. |
| Stale grants or misleading connection status, medium, desktop team. [CWE-20](https://cwe.mitre.org/data/definitions/20.html), [CWE-451](https://cwe.mitre.org/data/definitions/451.html) | Bind the complete reply to the pending command. Independent decoder coverage accepted 6,192 valid combinations and rejected 170,496 corrupt variants. Negative tests cover old protocol, wrong scene, broken grants, extra bytes and lost acknowledgements. A compromised local controller could still fabricate a receipt. |
| Resource exhaustion, medium, runtime team. [CWE-770](https://cwe.mitre.org/data/definitions/770.html) | Fixed record sizes, one outstanding operation, one joined receiver per authorized exchange and absolute deadlines. Rechecked transitions past the 528-command benchmark boundary. The original benchmark bounds still apply in that mode. |
| Loader substitution or credential residue, high impact, packaging team. [CWE-426](https://cwe.mitre.org/data/definitions/426.html), [CWE-459](https://cwe.mitre.org/data/definitions/459.html) | Private trusted staging, no dynamic path argument, no shared write access, no distribution of test material. Linux rejected a symlink and a group-readable key. Verified cleanup on ordinary exit and tested signal cleanup with a stand-in child. Same-user compromise, hostile platform plugins and Windows ACL policy remain outside this lab. |

The review used [OWASP ASVS 5.0.0](https://owasp.org/www-project-application-security-verification-standard/) V8, V12, V13 and V15 by analogy, the [OWASP SSRF prevention guidance](https://cheatsheetseries.owasp.org/cheatsheets/Server_Side_Request_Forgery_Prevention_Cheat_Sheet.html), [ANSSI DevSecOps v1.0](https://messervices.cyber.gouv.fr/documents-guides/anssi_essentiels_devsecops_v1.0.pdf), [ANSSI secure Rust guidance](https://anssi-fr.github.io/rust-guide/) and the [Rust reference](https://doc.rust-lang.org/reference/unsafety.html). No certification is implied. The warning for disclosure is a synthetic denial. No live intranet, corporate policy, private profile, user prompt or extension permission is involved.

No new crate, feature, native library, unsafe Rust, FFI binding, build script or change to either lockfile. Both locked graphs were checked against [RustSec bc59f0e](https://github.com/RustSec/advisory-db/tree/bc59f0e1a3b483937cc168f612e1fee83e0216ec) manually. The root has no third-party crates. The 28 native registry records were checked for hashes and withdrawals. The 19 active advisory ranges examined excluded the locked versions. The existing provider deprecation expectation was repeated only for the matching private test endpoint. The [Rust and build review](windows-network.md) and [Qt and DLL limitations](native-window.md) still apply. In particular, keep distribution blocked pending verified fixes for the Windows zlib and OpenSSL packages and the Qt font issue. Native libraries, OS updates, transitive code and the compiler are not exhaustively audited.

## Verification on Fedora 45 x86_64

Linux ran the window under i3 at 1440 by 900 on private X11 with no external routes. The launcher started a fresh test session and removed its temporary credentials after closing. A sample with a loaded scene showed 58,484 KiB RSS for Qt and 4,272 KiB for WardenCore. The linked binary used CMake 4.3.0, GCC 16.2.1, Qt 6.12.1 and Rust 1.100.1. The Linux service SHA-256 was `c29b29bcf7757eba920757550cd16cf132b5c2622180bb44160220d31554a691`.

The [independent replay](../tools/connected_replay.py) covers 541 commands including 360 scenes, 181 local responses, 540 server receipts, 90 pauses and 90 warnings. It checks every snapshot field, grant pattern, palette, sequence and stable scene identity. The recorded SHA-256 over 12,740,752 bytes was `13335f144fb43a6d42c915619183c865797c69e12dd8ab175c9f8642425f1f9d`. The digest lets another run verify the actual pixels in addition to the structural checks.

Eight alternating graphical runs used a rebuilt copy of the previous offline widget test and the connected build. The same 20 open, navigate and close cycles took a median 1,237.5 ms offline and 1,321.5 ms connected per 60 actions. The observed ranges overlapped, 1,075 to 1,407 ms versus 1,293 to 1,408 ms. The difference between medians was 84 ms per run, or 1.4 ms per action when averaged over this workload. The timers include the test event loop. This does not measure screen presentation latency.

Separate pipe measurements used four runs per configuration, excluding the first 13 commands of each run. Each response was read in full and then compared with the reference. All values below are milliseconds for one connected command including IPC. The offline baseline needed about 0.014 ms for a media command without TLS or pixels.

| Workload | Observations | Median | p95 | Maximum |
| --- | ---: | ---: | ---: | ---: |
| Home or warning | 704 | 0.037 | 0.056 | 0.176 |
| One authorized HTTPS exchange | 1,056 | 2.852 | 3.598 | 4.242 |
| Three authorized HTTPS exchanges | 352 | 8.108 | 9.748 | 12.113 |

The previous [Linux isolation and comparison labs](lab.md) passed, including 528 policy decisions, 180 deliveries, seven cancellations, two stale responses rejected and the four previously documented pause-scope differences in the 72-case Chromium comparison. The separate HTML regression tests checked 168 views without an external request.

## Verification on Windows 11 25H2 x64

The native Windows programs ran inside a disposable KVM guest, Enterprise Evaluation 10.0.26200.6584, eight virtual CPUs, 6 GiB RAM, 1440 by 900, Secure Boot enabled and no network adapter. Setup was interrupted several times before the application tests. It completed after restoring a private installation checkpoint. The guest then shut down and booted from the installed disk with read-only test input and a separate results disk. The guest ran in audit mode as Administrator. This does not cover standard-user deployment, managed desktops, physical hardware or arbitrary sites.

- The Qt session and window suites passed. The widget run covered 20 cycles, 60 actions in 1,585 ms and five captures. A separate incorrect-name run confirmed that the session closed and no stale scene was displayed. The Unix pipe fault tests remain platform-specific.
- Both 541-command replays matched the Linux reference byte for byte, including all 360 scenes and 540 server receipts per run. This comparison covers the WardenCore stream. Operating-system window decoration and font rasterization can differ.
- The Windows Rust suites passed 66 tests per profile in debug and release, across eleven test executables per profile. Linux ran 72 per profile. The separate Unix renderer IPC suite requires a Unix target.
- An ordinary launch of the test executable showed one WardenCore child and no module name matching Edge, WebView, WebEngine or Chromium in the Qt application. A single Home sample reported working sets of 57,901,056 and 5,468,160 bytes for the window and child respectively. Manual tab switching displayed the Journal scene with three blocked resources. The guest was shut down before extraction.
- Windows SHA-256 values were `dc713fad15732eb30a63c0c9a3fac33fc6c7f96a1744d2cb4c946f6d930ca4f5` for the application and `6fa4edca50bedb1d84659f4e47a936facccd9876a0e8348600283d7b003e6f71` for the service.

A second boot compared a rebuild of the offline window against the connected window within one Windows session. Both used the same compiler, plugin, support DLLs and 60-action loop. Eight fresh processes ran in order A B B A B A A B. Each run used a separate empty results directory. A is the offline build. B is the connected build.

| Window | Timed runs in milliseconds | Median |
| --- | --- | ---: |
| Offline | 1,144 / 1,196 / 1,180 / 1,162 | 1,171 |
| Connected | 1,633 / 1,583 / 1,624 / 1,568 | 1,603.5 |

All eight runs passed. Each of the 20 connected captures matched its corresponding initial Windows PNG byte for byte. The measured median cost increased by 432.5 ms per 60 actions, or about 7.2 ms per action when averaged over this workload. The earlier single-run difference of 439 ms was reproduced in magnitude. The ranges do not overlap here. The test includes asynchronous pipe handling, real local TLS, software rendering and test event processing. It cannot attribute the increase to any one component, measure individual frame times or establish performance on physical Windows hardware. Profile those components separately before making a responsiveness claim.
