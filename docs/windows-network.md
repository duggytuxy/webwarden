# WardenCore 0.0.1 on Windows 11 25H2

The x64 network service ran natively on Windows with Winsock and rustls. The receiver observed every expected request in six runs across two guest boots. The test used four synthetic names and one private listener. The service cannot browse arbitrary sites.

## What changed

The [transport](../native/src/transport.rs) registers the socket before connecting. A nonblocking [Winsock connect](https://learn.microsoft.com/en-us/windows/win32/api/winsock2/nf-winsock2-connect) can return WouldBlock. The service checks the socket error and the actual peer before TLS. Both the synchronous and live paths require the exact loopback address and port. Live sockets stay nonblocking on Windows. The service waits outside the admission lock and checks revocation before each send. A cancellation cannot retract bytes already accepted by the kernel.

The trusted controller supplies one ephemeral root over a private pipe. The service restricts TLS to 1.3, validates the requested name and certificate chain before writing HTTP and disables session resumption. It does not import roots, change system settings, use DNS or rely on a UI indicator. A failed negative test must return its precise rustls error category. A generic network failure cannot pass a certificate check.

The [Linux renderer lab](renderer-dispatch.md) needs Unix channels and namespaces. This historical run required both Windows renderer commands to fail closed. The separate [Windows AppContainer lab](windows-renderer.md) now supports synthetic rendering when the complete three-executable fixture is present. The network service's `--render` command still requires the Unix lab. The separate [Edge interface test](desktop-lab.md) loads an HTML prototype in a host tab. Its inner tab strip belongs to the prototype. The [native window](connected-window.md) launches directly. It now receives receipts for its own local TLS exchanges. It cannot consume or replay the historical results below.

## Reproduce in a disposable lab

1. Use a private Linux build directory, a reviewed offline Cargo cache, a Rust toolchain with the `x86_64-pc-windows-gnu` standard library and a MinGW-w64 compiler for both Rust linking and ring. Set the target linker and `CC_x86_64_pc_windows_gnu` to `x86_64-w64-mingw32-gcc`. Use an absolute, private `CARGO_TARGET_DIR`. Run the following in the project root.

```sh
set -eu
export CARGO_BUILD_TARGET=x86_64-pc-windows-gnu
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
export CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc
for m in Cargo.toml native/Cargo.toml; do
    cargo fmt --manifest-path "$m" -- --check
    cargo clippy --frozen --manifest-path "$m" --all-targets -- -D warnings
    for mode in debug release; do
        set --
        if [ "$mode" = release ]; then set -- --release; fi
        cargo test --frozen --manifest-path "$m" --all-targets --no-run "$@" --message-format=json
        cargo build --frozen --manifest-path "$m" --bins "$@"
    done
done
```

2. From a new, empty, user-owned directory with mode 0700 outside the project, run `python3 -I /absolute/path/to/tools/windows_certificates.py` as an ordinary user. Use a CLI supporting explicit validity dates for `req` and `x509`. Only proceed on success. Use a new set after 24 hours or a clock change. Copy only `root.der`, `server.key`, `oracle.txt` and the seven named leaf PEMs under `WWLAB\certs`. Never copy a CA key. Discard the keys with the lab.
3. On a read-only test volume, place the release `wardencore-network.exe` as `WWLAB\network.exe` alongside the two [receiver](../tools/windows_fixture.cjs) and [cancellation](../tools/windows_early.cjs) scripts and verified Windows x64 Node 24.24.0. Check digests before attachment. Also copy the ordinary release build of `render_lab.exe` to `WWLAB` for the missing-supervisor refusal check. Keep `windows_sandbox.exe` and `renderer.exe` out of this directory. Collect the 11 test executables per profile from the Cargo JSON. For the driver tests mirror each built `replay.exe` at its compile-time absolute path relative to the test volume root. Keep the drive current. A path check is an accident guard, never a sandbox.
4. Use a throwaway Windows VM without a NIC, shared folders, clipboard, host drives or forwarding. Verify version, clock, Secure Boot and loopback. Keep the output volume separate. From the exact `WWLAB` directory on drive D through Z, run the tests with `--test-threads=1`. Run `node.exe windows_fixture.cjs` and `node.exe windows_early.cjs` with no additional arguments or Node overrides. Require exit zero and the complete receipts below. Require exit 1 for `render_lab.exe` and `network.exe --render`. Stop on any unexpected receipt, missing control or evidence of broken isolation.
5. Shut down before reading results. Read only expected, size-bounded text files as untrusted data without mounting the guest volumes. Verify the OS, test names, counts, exit codes, certificate labels and exact receipt totals outside the VM. Discard all guest media. Repeat the [Linux checks](lab.md) independently.

## Results on 26 December 2026

Windows 11 Enterprise Evaluation 25H2, build 26200.6584, ran in a local QEMU/KVM VM with four vCPUs, 6 GiB RAM, Secure Boot and a virtual TPM. The [Microsoft image](https://cdn-dynmedia-1.microsoft.com/is/content/microsoftcorp/microsoft/bade/documents/products-and-services/en-us/owned-and-operated/Verify-Download-Win11-Enterprise.pdf) matched SHA-256 `a61adeab895ef5a4db436e0a7011c92a2ff17bb0357f58b13bbc4062e535e7b9`. The guest ran in [audit mode](https://learn.microsoft.com/en-us/windows-hardware/manufacture/desktop/audit-mode-overview?view=windows-11) with the built-in administrator. The host ran the hypervisor unprivileged in isolated namespaces. This older offline image cannot establish patch compliance.

| Control | Observed outcome |
| --- | --- |
| Windows Rust tests per boot | 53 root and 8 native tests passed in both debug and release. Both unsupported renderer commands returned 1. |
| Six main cycles | Each matched the 528 reference decisions and exactly 180 TCP connections and 180 HTTPS requests. The other 348 decisions produced no extra connection. Total 3,168 decisions, 1,080 deliveries and 2,088 withheld. |
| Boundaries per run | 11 exchanges for redirects, response bounds, stale or closed contexts and recovery. The 21-step control scenario produced 25 expected requests with three warnings, followed by another successful run after failures. |
| Certificates per run | The valid control succeeded. Wrong name, unknown issuer, invalid signature with a same-name CA, expired leaf, future leaf and client-only usage each returned the expected category. Zero HTTP requests on all 36 refusals. |
| Transport failures | A TLS 1.2-only peer, malformed root and stalled handshake produced no HTTP. The malformed root caused no connection. |
| Cancellation | 48 interruptions after the complete first ClientHello and 48 after authentication before the first HTTP write. No HTTP reached the receiver for these requests. All 48 recoveries succeeded. Each checkpoint required acknowledgment and closure in under 1,800 ms, below the two-second service deadline. |
| Timing | Cycle wall time including startup and 180 fresh TLS handshakes was 928, 758 and 1,269 ms on boot one, then 859, 1,110 and 867 ms on boot two. Median 897.5 ms. These are batch times in a VM. |
| Memory | Separate runs excluded from the six cycles. The first sampler failed to report usable data. A corrected PowerShell observer collected 158 samples with a maximum [peak working set](https://learn.microsoft.com/en-us/dotnet/api/system.diagnostics.process.peakworkingset64) of 6,619,136 bytes (6.31 MiB) for a process named `network`. Short processes may be missed. This excludes the receiver and does not estimate full browser memory. |
| Linux regression | 80 Python checks and 67 Rust tests per profile. Same 528 decisions, 180 deliveries, 11 boundary exchanges, two distinct certificate refusals, seven renderer cancellations, two stale refusals and successful recovery. Chromium 159 retained [68 of 72 matches and four known scope differences](renderer-comparison.md). The UI passed 168 view checks without external requests. |

The Windows pending-handshake check does not exercise a saturated TCP listen queue. That separate [pending TCP test](early-cancellation.md) remains Linux-only. No packet capture, real website, platform root store, CRL or OCSP policy, enterprise interception, public PKI, browser integration, standard-user session, Windows renderer sandbox or installer was qualified. The timing and memory samples lack a prior Windows baseline. They cannot establish a performance trend.

## Independent review and residual risks

The review used [OWASP ASVS 5.0.0](https://raw.githubusercontent.com/OWASP/ASVS/v5.0.0/5.0/docs_en/OWASP_Application_Security_Verification_Standard_5.0.0_en.json) V8.3.1, V12.1.1, V12.3.1, V12.3.2 and V12.3.4 by analogy, [ANSSI DevSecOps v1.0](https://messervices.cyber.gouv.fr/documents-guides/anssi_essentiels_devsecops_v1.0.pdf), the [ANSSI Rust guide](https://anssi-fr.github.io/rust-guide/) and the [Rust reference](https://doc.rust-lang.org/reference/unsafety.html) as consulted on 26 December 2026. Project Rust forbids unsafe code, retains release overflow checks and introduces no new lint exception. The existing scoped deprecation expectation for the ring provider is restricted to this experiment. No certification is implied.

| Finding and owner | Resolution and evidence |
| --- | --- |
| Medium, networking team. Wrong peer or a generic failure mistaken for a specific TLS refusal. [CWE-295](https://cwe.mitre.org/data/definitions/295.html), [CWE-297](https://cwe.mitre.org/data/definitions/297.html), [CWE-298](https://cwe.mitre.org/data/definitions/298.html) and [CWE-918](https://cwe.mitre.org/data/definitions/918.html). | Require the exact peer in both paths and classify only the six expected certificate errors. A malformed anchor or protocol failure cannot qualify as a certificate verdict. The server checks SNI, exact request bytes and counts independently. |
| Medium, test maintainer. A partial ClientHello or a timeout could pass a cancellation check. [CWE-20](https://cwe.mitre.org/data/definitions/20.html) and [CWE-367](https://cwe.mitre.org/data/definitions/367.html). | Enforce complete record framing, signal order, closure and a monotonic bound. Reject premature acknowledgments, missing closure and unexpected data. Tolerate a peer reset only at the permitted phase. Rechecked simulated truncations and the actual Windows run. |
| Low, test maintainer. Temporary CA material could enter a copied directory. [CWE-459](https://cwe.mitre.org/data/definitions/459.html). | Put private CA material outside the copied directory. Refuse nonempty, shared or in-project staging. Copy an exact allowlist only. Retest invalid staging and remove the disposable media after shutdown. |
| Medium, virtualization maintainer. Replacing missing TPM state could invalidate a resumed test. | The temporary launcher requires existing state on resume, rejects concurrent launches and separates input from output. The software TPM reported a local SHA-1 compatibility setting. This was confined to its process and did not change client TLS. A compromised host, guest administrator or launcher can still falsify results. |

### Dependencies and advisory scope

No new package or lockfile change. The root lockfile has no external crates. The networking team compared both lockfiles with [RustSec at bc59f0e](https://github.com/RustSec/advisory-db/tree/bc59f0e1a3b483937cc168f612e1fee83e0216ec) manually because cargo-audit was unavailable. The comparison covered 28 registry checksums and withdrawal status, 19 active advisory ranges and one withdrawn record. The review checked 17 local archives across the two targets. Eleven unused target packages had metadata checks only. The Windows graph contained 16 external packages including windows-sys and windows-link. The review considered native C and assembly in ring, build scripts, OS interfaces, target-specific flags and possible unsafe dependencies. There were no procedural macros. No exhaustive dependency source audit was performed.

- The locked rustls 0.23.49 includes the [0.23.45 fix for CVE-2026-123613](https://rustsec.org/advisories/RUSTSEC-2026-0285.html) and [0.23.46 fixes](https://rustsec.org/packages/rustls.html) for CVE-2026-123609 through CVE-2026-123612. The locked rustls-webpki 0.103.17 includes the [0.103.16 fix for distrusted intermediates](https://rustsec.org/advisories/RUSTSEC-2026-0382.html). ring 0.17.14 is above the [0.17.12 fix](https://rustsec.org/packages/ring.html). Recheck these before introducing real Internet peers.
- The [Node 24.24.0 fixes](https://nodejs.org/en/blog/release/v24.24.0) include high-severity CVE-2026-143942, CVE-2026-143943 and CVE-2026-143948. The test requires this exact runtime. The [22 December OpenSSL advisory](https://openssl-library.org/news/secadv/20261222.txt) lists low-severity CVE-2026-95690, CVE-2026-121481 and CVE-2026-120664 for the host's 4.0.4 line and the first and third for Node's 3.5.10 line. Upstream identifies 4.0.5 and 3.5.11 as the planned fixed releases. The lab has no DTLS, arbitrary external input or permissive verification callback. The host maintainer must check backports and retest patched tools. WardenCore uses rustls.
- The build used Rust and Cargo 1.100.1, Fedora MinGW-w64 GCC 16.2.1-3.fc45, binutils 2.46.0-2.fc45 and CRT 14.0.0-3.fc45. The service imports nine distinct system DLL names without an additional MinGW runtime. Static imports cannot establish which versions were loaded. The tooling review checked 15 cross-toolchain and 22 virtualization package signatures. Cached Fedora metadata cannot establish complete patch coverage. Recheck compiler, OS and VM advisories before reuse. No deployment approval follows from these tests.

### Evidence identifiers

The base commit is `034ddd221bc9228d33be81ea14a90f6b88fa68f41ecb9345247daa16720d4a2a`. The pre-port local tree is `b2edf087a1be355734fb2abf8514d086e51a5110bf69ff5f520e79abe05f72b1`. The independently reviewed Git delta for `native tools tests src` from that tree has SHA-256 `7e655ceb9dbaf05f3206504ca06c7565d1f8b45302287c26d56b9a19aabf5740`. The full local Git diff against the base, excluding this report, has SHA-256 `fcf7cbee21f7ddda352711a3c26df7a84d9af5f4f909b913e565d1679a1665a2`. Both use `git diff --binary --full-index` with new files visible to Git. The tested service executable had SHA-256 `985746776f815ecc27762c3648d115da08c5ffb89aee29abca38612bb96a9855`. The Windows Node executable matched SHA-256 `48d1892809ac34d21aed7b21b3fbf6d6a4273b34a6637215e02f2d8fcefcb38e`.
