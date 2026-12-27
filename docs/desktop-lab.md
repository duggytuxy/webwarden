# WEBwarden 0.0.1 desktop checks

For the standalone executable, see the [connected window tests](connected-window.md). The desktop matrix below covers the earlier HTML interface only.

This local experiment covers the [control panel](scoped-settings.md) connected to WardenCore. Chromium 159.0.8154.112 on Fedora 45 x86_64 and Edge 140.0.3485.66 on Windows 11 25H2 display the trusted offline interface. The browser does not open real sites. Its network and policy checks use synthetic destinations. [Desktop qualification](https://github.com/duggytuxy/webwarden/issues/27) remains open.

## Desktop evidence, 26 December 2026

| Environment | Display path | Browser client in CSS pixels | Result |
| --- | --- | --- | --- |
| GNOME Shell 51.2 with Mutter | Private Wayland output | 1256 x 748 | Passed |
| KWin 6.8.4 | Private Wayland output | 1248 x 731 | Passed |
| COSMIC compositor, Fedora package 1.12.0-2 | Native Wayland client on a nested compositor inside virtual KWin | 852 x 445 | Passed |
| i3 4.25.1 | Xvfb, single window | 1436 x 847 | Passed |
| i3 4.25.1 | Xvfb, split with an independent window | 716 x 847 | Passed |
| LXDE, LXSession 0.5.7 and Openbox 3.6.1 | Xvfb with lxpanel and PCManFM | 1272 x 769 | Passed |
| Xfce, xfce4-session 4.20.4 and xfwm4 4.20.0 | Xvfb with panel and desktop | 1236 x 729 | Passed |
| Windows 11 Enterprise Evaluation 25H2, build 26200.6584 | KVM, Edge with a Windows x64 Rust controller | 1272 x 674 | Offline interface passed |

Each of the seven Linux runs used the [same headed test](../ui/desktop.test.cjs) with the actual compositor or window manager. Each checked 12 TLS 1.3 inspections across eight distinct local certificates, three warnings, both tab orientations, three theme choices, two languages and tab, site and container overrides. A paused example retained its mandatory protection. A tab in another container kept its own settings. The seven runs produced 84 certificate inspections and 21 warning displays. No unexpected page requests, script errors or surviving Chromium or Rust control processes were observed. Each run checked all three renderer IDs reported at the sample, including Seccomp mode 2 and NoNewPrivs.

GNOME ran without login, camera, geolocation, system bus or settings services. KWin and COSMIC were compositor exercises. No full Plasma or COSMIC login session was tested. All displays were virtual with software rendering. No host session, physical GPU, screen reader, live extension host or installer is qualified by these results.

## Regressions covered

| Observation before the fix | Change | Evidence |
| --- | --- | --- |
| An absolutely positioned announcement after the application added one pixel to the document and a second scrollbar. | Anchor the announcement at the viewport origin. Keep its status role. | Document height matches the client height without suppressing valid scrolling inside panels. |
| At 320 pixels the vertical address field gave a 98-pixel test hostname 69 pixels. Back, Forward and Home disappeared. | Give the address its own row up to 465 pixels. Keep navigation controls in both tab orientations. | The complete synthetic hostname and all navigation buttons fit. These examples do not establish safe display of arbitrary internationalized addresses. |
| On the 852 x 445 client, the safe action received focus below the warning viewport. Resizing a French address warning to 320 x 790 also clipped both actions. | Use compact warnings in short or narrow windows, show the actions earlier when needed and restore visibility on keyboard focus. | Both action centers are checked before automation can scroll the page. Return, inspection and Escape are tested separately. The destination, explanation and policy remain available. |

The [security test](../ui/security.test.cjs) exercises 36 original checks plus 672 live resize checks across 14 sizes, four scale factors, three alerts, both tab layouts and both languages. The [general interface test](../ui/test.cjs) covers 168 views and 14 failure cases. Additional temporary probes on COSMIC checked 1,128 combinations of 47 sizes, two languages, two layouts, three risks and two contrast settings. Independent KWin probes at 125% checked 288 initial layouts, 432 live resizes and 40 keyboard journeys. These counts overlap in purpose. They do not measure market coverage.

## Interface workload

The two documents ran with the same bridge, TLS fixture and Rust binary in disposable Chromium contexts on virtual KWin. Two runs each used eight alternating pairs per size. Each context warmed up for three cycles, then measured 24 cycles of seven actions. Each cycle switched tabs, opened and closed protection settings, switched back, opened the address picker, selected the transfer warning and returned. Each version contributed 5,376 timed actions across both sizes.

| CSS viewport | Median before and after | 95th percentile before and after | Median retained JS heap before and after |
| --- | --- | --- | --- |
| 852 x 445 | 6.4 to 6.5 ms | 9.7 to 9.6 ms | 2,268,016 to 2,268,592 bytes |
| 1280 x 800 | 6.7 to 6.6 ms | 9.9 to 10.1 ms | 2,261,940 to 2,262,534 bytes |

Timings pool programmatic clicks through the next UI redraw and synchronous layout read. The heap sample followed forced collection and both variants retained a median 342 DOM nodes. The small differences run in both directions for latency. The median JS heap increased by 576 and 594 bytes. These measurements do not cover total process memory, GPU presentation, input latency or physical frame rate.

## Running the checks

1. Prepare the [Linux lab](lab.md) and run `sh tools/lab.sh --chromium`. Build the interface with `python3 -I ui/build.py`. Run `node ui/security.test.cjs` and `node ui/test.cjs` with the local [Playwright setup](scoped-settings.md). These two checks do not require a login session.
2. For the optional headed test, start a clean, unprivileged Linux sandbox with private PID, network, mount and IPC namespaces, an empty `/tmp/home`, a private runtime directory and a private session bus. Drop capabilities. Mount a private `/proc`, allow only loopback, use no host display socket or persistent browser profile and keep Chromium sandboxing enabled. The test checks preconditions. It does not create the sandbox.
3. Bind `ui/bridge.cjs`, `ui/tls_fixture.py`, `build/WEBwarden.html` and `target/x86_64-unknown-linux-gnu/debug/controls` read-only at the same relative paths under `/app`. Bind the headed test at `/probe/control.cjs`. Provide the distribution Chromium path, Python, Node and existing Playwright modules. Optional screenshots require an empty private writable `/shots` with `WW_SHOTS=/shots`.
4. Start and identify the compositor or window manager independently of the test name. For Wayland, check the socket and compositor protocols. For X11, start a private Xvfb with cookie authentication and TCP disabled, verify anonymous access fails and check the manager and session processes. Set `WW_BACKEND` to `wayland` or `x11` and `WW_DESKTOP` to the matching label in the test. Inside the sandbox run `node /probe/control.cjs` with a bounded timeout. Destroy the disposable session after each run. Keep identifiers, profiles and captures outside Git.

## Linux review and boundaries

The local base is `034ddd221bc9228d33be81ea14a90f6b88fa68f41ecb9345247daa16720d4a2a`. Before the Windows lab, SHA-256 of the full binary Git diff against the base excluding this report was `4376e7df58b56b7d9978c713cac59de0d59d25fd483a76b8de2ee9a2a619cd6e`. The independently reviewed four-file interface and test delta from the preceding local tree has SHA-256 `01f8d031dd18dedb93080ada69a3b6dd6a684ded793ffad5b38147d9eb458efe`. The original Linux document had SHA-256 `aab87bd476b0cb4c062ef76c5ea1f7aac84dd929ad797607f1cd88eb9e689350`.

- The UI review treated incomplete origin display and obscured recovery as moderate usability risks for security decisions, related to [CWE-451](https://cwe.mitre.org/data/definitions/451.html). The extra scrollbar was a minor presentation defect. Follow-up checks covered [WCAG 2.2 reflow](https://www.w3.org/WAI/WCAG22/Understanding/reflow.html) and [unobscured keyboard focus](https://www.w3.org/WAI/WCAG22/Understanding/focus-not-obscured-minimum.html). No filtering bypass was observed.
- Four specialists covered Wayland, X11, COSMIC and independent defensive review. The [ANSSI DevSecOps v1.0 guidance](https://messervices.cyber.gouv.fr/documents-guides/anssi_essentiels_devsecops_v1.0.pdf) informed isolation and independent retesting. [OWASP ASVS 5.0.0 V8.3.1](https://raw.githubusercontent.com/OWASP/ASVS/v5.0.0/5.0/en/0x17-V8-Authorization.md) applies by analogy. The Rust service retains authority. A display change cannot grant a policy exception. No changes were made to Rust, the bridge, permissions, storage, network inputs, DLP, private browsing or either lockfile.
- The [dependency review](scoped-settings.md#dependencies-and-remaining-limits) remains applicable. An independent check compared 19 active advisories in [RustSec](https://github.com/RustSec/advisory-db/tree/bc59f0e1a3b483937cc168f612e1fee83e0216ec) with 28 locked registry entries and verified 15 Linux archives. The other 13 entries received metadata checks only. The lab used signed distribution packages. Check distribution backports for the three previously recorded low-severity OpenSSL advisories and repeat after host updates. No new high or critical issue was identified within this scope. This review is neither exhaustive nor a certification.

## Windows 11 25H2 virtual machine

The first Windows run used the original Linux HTML. The final Windows and Linux runs used the same revised document. The [Microsoft evaluation image](https://cdn-dynmedia-1.microsoft.com/is/content/microsoftcorp/microsoft/bade/documents/products-and-services/en-us/owned-and-operated/Verify-Download-Win11-Enterprise.pdf) matched SHA-256 `a61adeab895ef5a4db436e0a7011c92a2ff17bb0357f58b13bbc4062e535e7b9`. The VM used four KVM vCPUs, 6 GiB RAM, a new 80 GiB virtual disk, UEFI with Secure Boot enabled and an emulated TPM 2.0. No NIC, host directory, physical disk or personal account was exposed to the guest. The deployment used [Microsoft Audit mode](https://learn.microsoft.com/en-us/windows-hardware/manufacture/desktop/audit-mode-overview?view=windows-11) with the guest's built-in administrator. The offline evaluation desktop displayed a license expiration warning. No activation was attempted.

1. Cross-compile the dependency-free root package with Rust 1.100.1 and MinGW for [Windows x64 GNU](https://doc.rust-lang.org/rustc/platform-support/windows-gnu.html). Use `cargo build --offline --locked --release --target x86_64-pc-windows-gnu --bin controls`, then build library and controller tests for that target. Two isolated builds of the stripped controller with normalized paths and timestamps matched SHA-256 `8ca3f6eabc1731b2007c98694d61a53c666a98eaa86290f71971eb8aa7396c16`.
2. Place the reviewed HTML, Windows controller, tests, [Node 24.24.0](https://nodejs.org/en/blog/release/v24.24.0) and Playwright with Playwright Core 1.62.1 on a read-only test volume. Run the laboratory [bridge](../ui/bridge.cjs) from a trusted local volume with the executable in its Cargo target directory. Do not use a network drive, including a mapped drive. The bridge selects the Windows executable, preserves the local document and generation checks and returns no TLS evidence because the Linux peer fixture is unavailable. Use a disposable [Microsoft Edge session](https://playwright.dev/docs/browsers#google-chrome--microsoft-edge) with a private pipe, browser sandbox enabled, downloads rejected and offline routing restricted to the test document.
3. Use `node ui/test.cjs` for the shared regression suite and `node ui/bridge.cjs` for manual inspection. Check the Windows build, input hashes, both Rust suites, the headed browser and the general interface suite separately. Require a neutral indicator and no certificate fields for a site without evidence. Verify warning actions before automation can scroll them. Exercise both tab orientations, both languages, standard and forced colors, window resizing, keyboard return, protection scopes, recovery and an independent tab during a pause. Save only synthetic results on a dedicated output volume. Read that volume after shutdown without mounting it on the host.

### Results from the corrected launcher

| Check | Evidence |
| --- | --- |
| Rust on Windows x64 | 20 policy and network model tests plus two controller tests passed. These are selected tests from the root package. |
| Edge with a visible window | 744 warning layouts, 48 keyboard journeys and four rejection checks for a token from a previous document passed. No unexpected page requests or script errors were observed. |
| Shared suite in headless Edge | 168 interface views and 14 failure scenarios passed. Tests include scoped rules, container renaming, tab closure and isolation. |
| Local workload | 168 actions per size. Medians were 20 and 21 ms. The 95th percentile was 26 ms at 852 x 445 and 25 ms at 1280 x 800. The collected JS heap held 2,265,572 and 2,253,716 bytes, respectively, with 342 nodes each. |

Before the contrast adjustment, all eight automated PNGs were byte-identical to the earlier successful run of the temporary adapter on the uppercase drive. A manual launch of the corrected bridge also worked from that drive. Maximizing and snapping Edge to the left kept the address and protection controls visible. The tab strip scrolled and shortened titles at half width. A process listing after closing the window showed no remaining `controls.exe`.

The window client at 100% measured 1272 x 674. At browser-emulated scale factors of 125%, 150% and 200%, the test used ten viewport sizes from 320 x 320 to 1280 x 800. Each configuration combined three warnings, both languages, both tab orientations and both standard and forced colors. Browser emulation does not change Windows desktop DPI. The workload followed the Linux action sequence with three warm-up cycles per size. Each timing stops after a synchronous geometry read. Before the CSS change, the medians were 20 and 20 ms and the 95th percentiles were 23 and 24 ms. Both heap samples and both node counts remained identical. One run per configuration cannot establish a performance trend or rule out a small slowdown. Heap figures exclude Windows and process memory.

### Drive-letter discrepancy and review

The first temporary adapter worked from `E:\` but failed from `e:\`. An unbound, deliberately aborted request confirmed that Edge capitalized only the drive letter. [Windows drive letters](https://learn.microsoft.com/en-us/windows/win32/fileio/naming-a-file) are case-insensitive. Node retained the original case when building the trusted file URL. The exact route check consequently refused a legitimate document. This was a low-severity availability issue in the lab related to [CWE-178](https://cwe.mitre.org/data/definitions/178.html). The bridge now canonicalizes only its own local drive before deriving the trusted URL. Other path components, browser-supplied URLs and session checks remain exact. Windows path syntax alone cannot establish that the volume is local.

The corrected headed run started from a lowercase drive and the shared suite from an explicitly uppercase script path. The bridge rejected a query, fragment and alternate drive case. An independent reviewer exercised 21 additional checks with simulated paths and channels, including nonlocal paths, a foreign frame, stale credentials and a retired session. The Linux rerun passed 80 Python tests, 130 Rust test executions across debug and release, 36 security inspections, 672 resize checks and 168 UI views. Of 72 comparison cases, 68 matched and four had the [expected difference in pause scope](renderer-comparison.md). The policy, Rust sources, network permissions and both Cargo lockfiles stayed unchanged.

The two-script launcher and general test delta from the pre-Windows tree has SHA-256 `fb2db031e9bd264c1e54a33c5311b9da79d9ddcf95d2aae0fcc90837ac5b37eb`. The full binary Git diff against the same base as the Linux review, excluding this report, has SHA-256 `2b18e2cd83f17bda527e62e49258e9cbd8a56172f6233ecf2ed8490e027fba9e`. Independent UI and cyberdefense reviews applied the same least-privilege and authority checks as the Linux lab. The [Playwright installer advisory](https://github.com/advisories/GHSA-7mvr-c777-76hp) was fixed in 1.55.1. No browser installer ran. The host review used cached Fedora advisories. This does not establish current patch coverage of Windows, Edge or the cross-toolchain. The test owner must use fully updated, isolated systems before any connected work.

### Forced-color warning icons

The first Windows capture showed a low-contrast warning triangle. In the simulated light contrast palette, the dark application theme kept its amber stroke on a white system background. The sample measured 1.59:1. This was a low-severity visual risk related to CWE-451. The full warning text, destination and recovery actions remained legible. The UI now [inherits the system foreground](https://www.w3.org/TR/css-color-adjust-1/#forced-color-adjust-prop) for warning SVGs only in forced colors. It preserves the different shapes and accessible labels. The [WCAG 2.2 non-text contrast guidance](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html) informed a 3:1 design target for the icons.

The regression check initially failed at 320 x 520 in Chromium. The revised test verifies palette activation and the actual SVG path stroke against the parent foreground at the active tab, address and warning. In Edge the foreground checks also covered the security panel. They reported black in the forced light palette and white in the forced dark palette for all three warnings. The Windows PNG at 320 x 790 CSS pixels and 125% scale changed from 1.59:1 to 21:1 for the solid strokes of the three triangles against white. The other seven automated PNGs remained byte-identical.

SHA-256 of the CSS and regression test delta is `f2443131f8dbd0e3611c48204585593a03b7a7b033ef80b73d36d9ae6dc3a2d8`. The final self-contained HTML has SHA-256 `ab35044be70ccc3741b9e1c45f211ded00a618501612d28b77ce5df52ed8cda6`.

## Remaining qualification

The [QEMU security guidance](https://www.qemu.org/docs/master/system/security.html) informed separation of the VM process, its private management socket and temporary storage. The operating system and bundled Edge came from an older offline image. Use a patched guest for subsequent connected testing. Browser command-line checks establish the requested sandbox configuration only. No Windows token audit, arbitrary web content, live network filtering, real certificate verification, native installer, automatic update, multi-monitor scaling or physical GPU was tested. The [subsequent Windows TLS test](windows-network.md) exercises the native service separately from this UI. See the later [Windows AppContainer lab](windows-renderer.md) for a separate renderer test. The UI evidence does not establish a Windows browser release.

Repeat with a standard user, native DPI changes across monitors, Windows contrast themes, Narrator, additional snap layouts, suspend and resume, install, upgrade and removal. Repeat hardware, accessibility and lifecycle tests on full Linux sessions before marking the desktop milestone complete.
