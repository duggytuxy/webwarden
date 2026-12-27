# WEBwarden 0.0.1 component inventory

WEBwarden owns the policy model, test protocols and launch checks under the [MIT License](../LICENSE). Upstream terms apply to reused code. This inventory covers local tools and browser candidates. Track CI actions in the [workflows](https://github.com/duggytuxy/webwarden/tree/main/.github/workflows) and record host versions and advisories with each test run.

## Maintenance coverage

[Laurent Minne](https://github.com/duggytuxy) is the sole maintainer of WEBwarden. He is responsible for every role in this inventory and the [threat model](threat-model.md), including security response, engineering, dependency updates, testing, packaging, signing and release decisions. Team names identify areas of work. They do not delegate access or signing authority.

For the [0.0.1 lab milestone](https://github.com/duggytuxy/webwarden/milestone/1), no backup is designated. If the maintainer is unavailable, triage, fixes and publication may be delayed. Reassess coverage before widening access. Independent security review and follow-up verification after fixes remain required. Report concerns through the [private reporting process](../SECURITY.md).

## Components in use

For the isolated Windows desktop use the pinned [patched runtime](windows-runtime.md) and its license and dependency checks. The [renderer isolation lab](windows-renderer.md) uses a separate Windows supervisor and the Rust worker. Neither kit is an installer.

| Scope and responsible role | Component and upstream terms | What to verify after an update |
| --- | --- | --- |
| Policy and probes, policy maintainer | [Rust standard library](https://rust-lang.org/policies/licenses/) under MIT or Apache-2.0 with component exceptions. The [lockfile](../Cargo.lock) lists no third-party crates. | Keep unsafe Rust forbidden. Rebuild offline with the lockfile and rerun policy, replay and isolation checks after toolchain changes. |
| Local HTTPS only, networking team | [Native lockfile](../native/Cargo.lock) with [rustls](https://docs.rs/rustls/0.23.49/rustls/) 0.23.49 (Apache-2.0, ISC or MIT), rustls-webpki 0.103.17 (ISC) and ring 0.17.14 (Apache-2.0 and ISC). | Review the [provider limitations and dependency audit](native-network.md). Recheck feature selection, build scripts, native code and all transitive licenses and advisories. Repeat negative TLS and redirect controls. |
| Linux live dispatch, networking team | [socket2 0.6.7](https://docs.rs/socket2/0.6.7/socket2/) and [libc 0.2.192](https://docs.rs/libc/0.2.192/libc/) under MIT or Apache-2.0. | Check socket ownership, nonblocking flags, target-specific constants, native calls and [advisories](early-cancellation.md). Retest pending connections, cancellation during writes and recovery. |
| Windows live dispatch, networking team | socket2 with [windows-sys 0.61.2](https://docs.rs/windows-sys/0.61.2/windows_sys/) and [windows-link 0.2.1](https://docs.rs/windows-link/0.2.1/windows_link/) under MIT or Apache-2.0, using system Winsock. | Review linked DLLs, platform errors, revocation and the [Windows TLS controls](windows-network.md). |
| Windows receiver, test maintainer | [Node.js 24.24.0](https://github.com/nodejs/node/blob/v24.24.0/LICENSE) with bundled OpenSSL, on disposable Microsoft evaluation media. | Verify media and executable digests, guest isolation, runtime advisories and fixture version. Never distribute guest images, certificates or keys. |
| Lab and repository tools, test maintainer | Host [Python](https://docs.python.org/3/license.html) under PSF terms. The HTTPS fixture uses [OpenSSL](https://openssl-library.org/source/license/) on the host. Apache-2.0 applies from OpenSSL 3.0. | Check both Python's linked library and the command-line tool. Verify temporary trust, exact loopback receipts and rejection of altered results. |
| Linux lab, isolation maintainer | Host [Bubblewrap](https://github.com/containers/bubblewrap/blob/main/COPYING) under LGPL terms. Before packaging the x86_64 probe, review terms for the system loader, glibc and libgcc_s. | Repeat the host file and listener checks after kernel, runtime or sandbox changes. Stop if confinement fails. The probe and fixed raster workers use the same namespace and mount policy. |
| Native window, desktop team | [Qt 6.12.1](https://doc.qt.io/qt-6/licensing.html) Core, Gui, Widgets and platform plugins, dynamically linked. CMake, GCC and MinGW-w64 build the C++17 client. The [connected test](connected-window.md) reuses the native Rust service, Python and the system OpenSSL command to prepare short-lived test material. | Review module terms, runtime dependencies, trusted loader paths and [release blockers](native-window.md). Repeat session and window tests on both targets. |
| Release tools, release maintainer | Host [Git](https://github.com/git/git/blob/master/COPYING) under GPLv2 and [GnuPG](https://github.com/gpg/gnupg/blob/master/g10/gpg.c) under GPLv3 or later. | Verify the expected signer and revision. Reject modified artifacts and unexpected keys. |
| Bundled package, integration team | [NETwarden 0.2.14](netwarden.md), a pinned [MIT](../bundled/netwarden/LICENSE) extension staged offline. Tested as a local external CRX in a disposable Chromium profile. | Review signature, digests, identity and permission changes. Verify CRX3 before installation. Test ordinary permissions, removal and private access disabled by default. |

## Optional local controls

The lab maintainer uses an existing [Node.js](https://nodejs.org/en/about/previous-releases) and [Playwright](https://github.com/microsoft/playwright/blob/main/LICENSE) installation to launch the distribution browser without downloading runtimes. Check both tools and the Chromium build before reuse. No scripting dependency enters the Rust crates. The UI bundles a pinned [Plus Jakarta Sans](../ui/OFL-plusjakartasans.txt) font under SIL OFL 1.1. The isolated socket-pair check uses Python, the host SSL library and OpenSSL CLI. Review these independently from the native Rust transport. See the [security and test record](scoped-settings.md).

## Reference browser

The test maintainer owns the optional Fedora Chromium and NSS tools fixture. Review the [Chromium license](https://chromium.googlesource.com/chromium/src/+/main/LICENSE), its third-party notices and the [MPL 2.0](https://www.mozilla.org/en-US/MPL/2.0/) terms identified by the NSS RPMs against the distribution packages. These are host test tools. Do not bundle them with WardenCore. Recheck browser updates, extension policy, sandbox posture and the certificate rejection case before accepting new [reference data](renderer-comparison.md).

## Browser candidates

All choices remain open. Compare maintained implementations against the same workload and [process boundaries](threat-model.md) on each target OS.

| Capability and responsible role | Alternatives and license review | Required evidence |
| --- | --- | --- |
| JavaScript, isolation team | [V8](https://github.com/v8/v8/blob/main/LICENSE) with BSD terms and exceptions, or [SpiderMonkey](https://spidermonkey.dev/) with [Mozilla licensing](https://www.mozilla.org/en-US/foundation/licensing/). | Test cross-site separation, executable memory restrictions and recovery from renderer crashes. |
| Production TLS, networking team | Platform TLS or [rustls](https://github.com/rustls/rustls/blob/main/rustls/Cargo.toml) under Apache-2.0, ISC or MIT. Review the provider separately. | Reject invalid names, chains and expired certificates. Keep fixture trust out of production. |
| Fonts, graphics team | Platform text services or [HarfBuzz](https://github.com/harfbuzz/harfbuzz/blob/main/COPYING) shaping (Old MIT with exceptions) with [FreeType](https://freetype.org/license.html) rasterization (FTL or GPLv2). Check font rights separately. | Isolate downloaded fonts, bound parsing costs and test multilingual shaping. |
| Media, graphics team | Platform decoders or [FFmpeg](https://ffmpeg.org/legal.html). Check LGPL, GPL and redistribution restrictions for the exact build and codecs. | Isolate decoders. Test malformed streams, memory limits and uninterrupted playback during updates. |
| Graphics, graphics team | Platform drawing APIs or [Skia](https://github.com/google/skia/blob/main/LICENSE) under BSD terms. Check backend licenses. | Validate buffer ownership, cross-site reuse, GPU resets and frame times. |

### Memory safety and patch ownership

The browser choices above remain deferred. The isolation team must treat native JavaScript engines and JIT output as untrusted process inputs even when the calling code is safe Rust. The network team must inventory platform trust and native FFI for both the OS backend and rustls provider. A safe Rust API cannot eliminate unsafe provider or assembly code. The graphics team owns font shaping, decoding, media and GPU surfaces. The C and C++ libraries and platform drivers in these paths require bounded buffers, explicit handle lifetimes, isolated workers, prompt OS or upstream fixes and repeat tests. WEBwarden currently accepts no downloaded fonts, codecs or JavaScript. Reassess the exact maintained versions, feature flags, licenses and memory mitigations before any such capability is enabled.

## Adoption and patch decisions

1. Record the exact source, version, digest, build flags, transitive dependencies, notices and support window. Review platform terms, redistribution and source obligations for each artifact.
2. Assign responsibility for upstream and distribution advisories. Verify affected versions and backports. Authenticate bundled updates and preserve upstream signatures. Rebuild and sign WEBwarden. For host dependencies, require a patched package and retest.
3. Block release on unsupported components, unresolved high or critical findings, unclear distribution rights or failed regressions. Record the fix, independent review and remaining gaps with the [release evidence](releases.md).
