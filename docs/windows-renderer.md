# Windows 11 renderer isolation lab

The [Windows driver](../tools/windows_render.rs) exercises the broker and the [same Rust worker](../src/bin/renderer.rs) as the [Linux lab](renderer-dispatch.md) for [issue 6](https://github.com/duggytuxy/webwarden/issues/6). Each process paints one synthetic site on an 8 by 8 tile. Local dispatch records authorization decisions without contacting a remote service. The [Windows HTTPS tests](windows-network.md) and [connected desktop](connected-window.md) run separately.

## Reproduce in a disposable guest

Build in a private checkout with an offline Rust toolchain, the Windows GNU x64 standard library and MinGW-w64. Use a fresh private CARGO_TARGET_DIR with an absolute path for this build alone. Keep any diagnostic variants in separate build directories. Review the compiler and library inputs before use.

~~~sh
set -eu
umask 077
export CARGO_BUILD_TARGET=x86_64-pc-windows-gnu
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
export RUSTFLAGS="-Cstrip=symbols -Clink-arg=-Wl,--no-insert-timestamp"
export SOURCE_DATE_EPOCH=0
out="$CARGO_TARGET_DIR/$CARGO_BUILD_TARGET/release"
cargo fmt -- --check
cargo clippy --frozen --all-targets -- -D warnings
cargo test --frozen --no-run --bin renderer --bin render_lab
cargo test --frozen --release --no-run --bin renderer --bin render_lab
cargo build --frozen --release --bin renderer --bin render_lab
x86_64-w64-mingw32-g++ -std=c++17 -O2 -Wall -Wextra -Werror \
    -fstack-protector-strong -static -s -Wl,--no-insert-timestamp \
    -Wl,--dynamicbase,--high-entropy-va,--nxcompat \
    -o "$out/windows_sandbox.exe" tools/windows_sandbox.cpp \
    -luserenv -lbcrypt -ladvapi32 -lole32
for file in render_lab renderer windows_sandbox; do
    sha256sum "$out/$file.exe"
    x86_64-w64-mingw32-objdump -p "$out/$file.exe" | grep 'DLL Name'
done
~~~

1. Use a throwaway Windows 11 x64 VM with a private account, an ordinary local Windows profile and a local NTFS temporary directory. Preserve the account’s standard LOCALAPPDATA, SystemRoot, TEMP and TMP when starting the driver. Leave Windows Firewall enabled. Use its default TCP ephemeral port range, starting at 49152. Do not configure loopback exemptions. Remove network adapters, host shares, clipboard integration and forwarding. Attach a separate output volume.
2. Place only the three verified executables together on read-only input media in a dedicated directory. FAT input is supported because the supervisor creates the worker image and marker on the local ACL-enforcing volume. The launcher trusts the payload directory, its ancestors, the Windows installation, the account environment and the VM operator. Keep other writers out. Never run from a network drive.
3. Run the worker test executables from separate test directories in debug and release. Require all four tests per profile, including the Windows profile layout test. Then run **render_lab.exe** without arguments, with an independent 60-second guard. Capture bounded stdout, stderr and the exit code. The success line must report five AppContainers, zero capabilities, five file denials, ten positive TCP controls, iframe composition, three stale channels, one replacement and five retired channels. The two TCP outcome counts must sum to five. Reject any nonzero exit, timeout, missing control, extra output or evidence of contact.
4. For a missing-supervisor control, run a separate copy of the same driver alone in a second verified directory. Require exit 1 and no success line. Keep that directory separate from the complete fixture. A missing executable never counts as proof of resource isolation.
5. Check for residual WEBwarden.* directories under the account's temporary folder and local Packages folder. The normal supervisor exit checks deletion of the marker, executable, directory and [AppContainer profile](https://learn.microsoft.com/en-us/windows/win32/api/userenv/nf-userenv-createappcontainerprofile). A forced supervisor exit can leave files or profile state. Shut down the guest before reading the bounded results and discard all temporary guest state. Do not publish user paths or raw guest images.

## What the checks establish

- The [supervisor](../tools/windows_sandbox.cpp) stages a fresh image in a random directory. The new [AppContainer](https://learn.microsoft.com/en-us/windows/win32/secauthz/implementing-an-appcontainer) receives read and execute rights there. The host marker has its own protected ACL. A [process attribute list](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-updateprocthreadattribute) limits handle inheritance to one anonymous pipe reader and one writer. Standard error shares the writer, so unexpected diagnostics invalidate the protocol. A [job](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects) limits each worker to one process and 64 MiB of committed process memory. Closing the job terminates its remaining processes. The supervisor verifies membership, AppContainer status, exact package SID, low integrity and zero capabilities on the suspended process before resuming it.
- The worker must receive Windows error 5 when opening the host marker. The supervisor reads the exact marker before the probe, after it and after process exit. The trusted driver connects to its private IPv4 loopback listener before and after the worker attempt. It checks the accepted peer against its own source port and rejects any extra connection. This listener covers only the probe.
- The driver reports a [Winsock access denial](https://learn.microsoft.com/en-us/windows/win32/winsock/windows-sockets-error-codes-2) separately from a full one-second TCP timeout with no contact observed. A [silent packet drop](https://learn.microsoft.com/en-us/windows/security/operating-system-security/network-security/windows-firewall/troubleshooting-uwp-firewall) is possible. The timeout alone cannot identify the cause. The probe must finish and the host controls must succeed in both cases. A refused connection, a successful worker connection or a hung worker fails the run.
- Each private channel is bound to an opaque live top document, tab, frame generation and site. The broker owns the profile, container, pause and policy revision. A six-byte message must match the next serial and three fixed slots. The driver checks malformed, short, oversized, foreign and stale envelopes in memory against that validator. The supervisor checks pipe lengths, silence, liveness and deadlines. These checks cover fixed synthetic data and trusted test binaries. They do not model arbitrary hostile machine code.
- Three concurrent workers represent the page, its cross-site iframe and a same-origin private sibling in another container. The driver composites the two public tiles. During a top-document pause the iframe receives the tracker slot and the sibling stays protected. Manual blocks apply throughout. The supervisor kills the iframe job with a request pending. It requires the expected process status, pipe EOF and failure of a subsequent grant write. The replacement rejects the old request and paints after the pause ends. Navigation revokes both old public channels. The sibling still paints until its own tab closes. The new top site renders in a separate worker.

## Review scope

The initial independent review covered the four implementation files in the full-index Git diff against local tree **25c3aea44e3498f8b669f05cc6ece07d578febab633b9b0c6d8729e1f5599bca**. The initial diff SHA-256 was **9c71265f7b9d7841cceaa9cb34bdc46e4a288ab048f404ffda63fc191c535638**. The first 25H2 run stopped at process creation with [Windows error 203](https://learn.microsoft.com/en-us/windows/win32/debug/system-error-codes--0-499-), indicating a missing environment variable. That code does not identify a particular variable. The corrected supervisor and driver passed the Windows lab with diff SHA-256 **caebafd9f1e5a92d21b39ed5e983e8aba2d499a00f57eebe76a7a5848083868f**. That revision checked the profile in the supervisor only.

The supervisor now checks the [profile location](https://learn.microsoft.com/en-us/windows/win32/api/userenv/nf-userenv-getappcontainerfolderpath) against the fresh package identity. It supplies the account's Local AppData base for Windows profile redirection, the Windows installation root and the package temporary paths in a sorted UTF-16 block. The supervisor captures the Windows error code before constructing the exception. There is no retry with inherited environment, extra permissions or relaxed process restrictions.

### Worker profile check

A separate private diagnostic on Windows 11 25H2 returned the relation code **122212110**. LOCALAPPDATA, TEMP and TMP were absolute drive paths. Windows had lowercased the package name in the final three components of LOCALAPPDATA. Both temporary variables matched its **Temp** subdirectory. The diagnostic emitted only relationship categories. It recorded no account name, package identifier or full path.

The worker now rejects missing or invalid values before reading the port or attempting either canary. LOCALAPPDATA must use an absolute drive path ending in `Packages\<fresh package name>\AC`. The worker compares those three components individually, ignoring ASCII case only. The expected package name comes from the supervisor's fresh staging directory. Empty components, dot segments, parent traversal, a repeated package name and UNC or extended prefixes fail the check. TEMP and TMP must each equal the observed LOCALAPPDATA followed by `\Temp`, allowing one final backslash.

This is a lexical startup check. The worker never uses these environment strings to choose a file, resolve an alias or authorize a read. It opens only the fixed marker in its staging directory. The supervisor's profile and token checks, protected ACLs and separate canaries remain necessary. The diagnostic observation applies to this guest. It cannot verify the behavior of another OS build, account or redirected enterprise profile.

The four-file diff including the worker check and regression test has SHA-256 **067c0e6d7778475200e31fcfe6be8ed56fe49ed375dad9749fe8b9405857cdba**. The command below reproduces that value against the original local tree.

~~~sh
git diff --binary --full-index 25c3aea44e3498f8b669f05cc6ece07d578febab633b9b0c6d8729e1f5599bca \
    -- src/bin/render_lab.rs src/bin/renderer.rs tools/windows_render.rs tools/windows_sandbox.cpp |
    sha256sum
~~~

| Risk and owner | Control or review finding |
| --- | --- |
| Unintended handle inheritance, high impact, platform maintainer. [CWE-403](https://cwe.mitre.org/data/definitions/403.html) | The worker inherits only its two pipe ends. Job membership and token checks precede execution. The parent closes and probes retired channels. |
| Wrong sender, stale authorization or malformed request, high impact, broker maintainer. [CWE-862](https://cwe.mitre.org/data/definitions/862.html) and [CWE-20](https://cwe.mitre.org/data/definitions/20.html) | Only the trusted driver selects a document or slot. Check every dispatch verdict, revision, attempt count and tile. Test replacement, private sibling separation and navigation. |
| Indefinite wait, medium, platform maintainer. [CWE-770](https://cwe.mitre.org/data/definitions/770.html) | Review identified an unbounded controller read if the supervisor stalled. A 64-byte queue and a ten-second deadline per reply now cover supervisor initialization and reads. Independent follow-up checked the fix and exact retired-pipe error codes. Keep the external guard for the complete run. |

The review used [OWASP ASVS 5.0.0](https://owasp.org/www-project-application-security-verification-standard/) V2 and V8 by analogy, [ANSSI DevSecOps v1.0](https://messervices.cyber.gouv.fr/documents-guides/anssi_essentiels_devsecops_v1.0.pdf), the [ANSSI Rust guide](https://anssi-fr.github.io/rust-guide/) and [Rust reference](https://doc.rust-lang.org/reference/unsafety.html). This engineering review confers no certification. No changes to either Cargo lockfile, project unsafe Rust, FFI bindings or crate features were needed. The root package has no third-party Rust dependencies. The new C++ helper directly depends on Windows APIs and the MinGW runtime. Compiler, runtime and OS advisories still require review for the actual installed versions. No package is qualified for distribution by these tests.

The fixture covers one private host file and one host listener per worker. Windows grants standard AppContainer access to some system resources and package storage. This test cannot establish blanket filesystem or network denial, desktop renderer integration, live web content isolation, browser extension policy, intranet security, DLP, managed profiles or protection of private user documents.
