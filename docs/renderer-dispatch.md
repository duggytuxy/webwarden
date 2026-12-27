# WardenCore 0.0.1 renderer dispatch and cancellation

**Local Linux experiment, 26 December 2026 UTC.** Nine isolated raster processes sent resource requests through the native service. In each of five timed runs the receiver observed all seven expected socket closures. Ten frames rendered, two obsolete document handles failed before dispatch and a replacement worker rendered successfully. Continue local testing with synthetic pages only.

This report records the first integrated run. Its connection limit, dependencies, digest and measurements predate [early cancellation](early-cancellation.md). The current live path can interrupt a pending TCP connection.

## Reproduce the result

Use the [private lab setup](lab.md) on the Fedora 45 x86_64 layout. Run `sh tools/lab.sh --native` or `sh tools/lab.sh --chromium` to include the signed NETwarden comparison. No external website, DNS resolver, user profile or installed trust anchor is needed. The trusted controller creates a fresh certificate authority for the scene.

The base commit is `034ddd221bc9228d33be81ea14a90f6b88fa68f41ecb9345247daa16720d4a2a`. The SHA-256 of the full working diff excluding this report is `0ac5922230312c6fd6c77b8c079e38d8bb5d177a5cb8049f96b0e8f32df0c18e`. The source and test delta from the prior local tree `a3ccca8ef4619801b8f686917575cb270c8154ddd5efd103ca7d4e867a819c30` was reviewed as `663e7d6902d470cadc5bb6b76719b71accd78909d928f3ace7993624bb746f9c`. To verify the first digest with all new paths visible to Git, run

```sh
git diff --binary --full-index HEAD -- . ':!docs/renderer-dispatch.md' | sha256sum
```

## What the service enforces

1. The [supervisor](../src/render.rs) starts one worker per fixed frame with an anonymous Unix stream. It binds the tab, top-level document, frame origin and generation. A six-byte request must match the next sequence and all three predefined slots. A renderer cannot choose a URL, socket, rule revision or grant. Each worker accepts up to sixteen frames, one at a time.
2. The [controller](../native/src/scene.rs) holds the pending frame while the [network service](../src/network/live.rs) evaluates the document and destination. It admits at most eight asynchronous jobs per service, including completed or cancelled work awaiting collection. A preflight denial starts no thread. Each allowed hop needs a current policy decision and an unrevoked permit. A manual block still applies during a pause.
3. The [HTTPS transport](../native/src/transport.rs) registers a duplicate TCP handle immediately after connecting. Revocation interrupts both directions through [TcpStream shutdown](https://doc.rust-lang.org/std/net/struct.TcpStream.html#method.shutdown). No policy or socket mutex spans network I/O. The transport checks cancellation during the handshake and request. Each redirect requires a new authorization, with at most three redirects.
4. Only the trusted owner can consume a result. It checks request identity, revocation, document and policy again. The entire tile requires three consistent outcomes and a live channel. A late cancellation also invalidates a completed result awaiting collection. Dropping a request abandons its result. Dropping the service revokes and joins the workers.
5. The host verifies the [runtime](../tools/isolation.py) before creating the outer namespace. Host root can appear as an unmapped owner inside it. The [nested launcher](../tools/render_sandbox.py) checks file identity, mode and SHA-256 against a read-only inventory. Workers have separate PID and network namespaces and receive no fixture socket. Keep the checkout private and free of concurrent writers. The inventory does not protect against a compromised host.

## Evidence at the receiver

The [listener](../tools/scene_fixture.py) checks TLS 1.3, the expected server name, exact HTTP bytes and ordering. One run has 20 TCP accepts, 19 HTTPS requests and one withheld handshake. The 17 frame attempts include one authorized redirect and two tracker requests during an explicit pause. No manual target reached the server.

| Event | Sockets interrupted | Required observation |
| --- | ---: | --- |
| Navigation with three requests in flight | 2 | The old page and embedded frame retire together. The same-origin private tab still receives its reply and paints. |
| Tab closure during TLS | 1 | The receiver sees a valid ClientHello, then closure before HTTP. |
| Controlled renderer exit during a request | 1 | The channel reaches EOF and the worker exits. The replacement renders with a new binding. |
| Accepted policy replacement | 1 | The server sends a partial HTTP header. No tile is granted. A separate rejected update preserves a valid request. |
| Explicit stop | 1 | Only the specified job is retired. The private sibling still renders. |
| End of a site pause | 1 | An unfinished tracker and the completed media result are discarded together. |

Six timing signals cover seven closures. The receiver rejects a connection that is already closed before the signal, extra bytes, unexpected connections or a late shutdown. The controller checks grants and tile content separately. It requires TCP EOF or reset. A TLS close notification or a broken pipe alone cannot pass. It allows less than one second after the signal and less than 1.75 seconds for the entire hold, below the two-second per-hop budget. The partial-header test verifies transmission by the server, not consumption by the client.

**Six cancelled requests per run had already reached the server.** Cancellation stops further work and withholds the result. It cannot retrieve bytes already sent. The initial connect has a 100 ms timeout for live loopback work and cannot be interrupted until a handle exists. Cancellation during that interval was not timed. No hard end-to-end deadline is established. During an active wait the controller sleeps for 1 ms between checks. A trusted fixture read can delay liveness detection. The scene and outer session have independent 15 s and 60 s guards. A general event loop and arbitrary worker failures remain open.

## Regression and performance checks

- The full run passed 65 offline Python tests and 37 Rust cases in each of debug and release across both manifests. Formatting, Clippy with warnings denied, ShellCheck, the host isolation probe, the original compositor and the signed package checks passed. Eight concurrency cases passed 50 additional rounds per profile, 800 mock executions in total.
- The [synchronous baseline](native-network.md) still recorded 528 decisions, 180 HTTPS deliveries and 348 held or blocked results. The 11 boundary exchanges and two certificate rejections passed. The separate Chromium 159.0.8154.112 reference retained 68 matches out of 72 with NETwarden 0.2.14. The four expected differences concern the scope of a pause on a second same-origin tab.
- The maximum signal-to-observed-close intervals per timed run were 3,217, 3,357, 3,533, 3,806 and 6,048 microseconds. A separate full regression run measured a maximum of 6,223 microseconds. The combined native launcher took 3.66 to 3.74 seconds and GNU time reported 22,440 to 22,636 KiB peak RSS. The former 2.62 to 2.66 second baseline omitted this entire scene. The separate reference took 1.78 to 1.85 seconds. These times include process and fixture setup. They cannot establish interactive frame rate or attribute memory to individual workers.

## Independent review and residual risks

The policy, renderer IPC, receiver and transport specialists cross-reviewed changes and negative tests. The review applied [OWASP ASVS 5.0.0](https://github.com/OWASP/ASVS/blob/master/5.0/docs_en/OWASP_Application_Security_Verification_Standard_5.0.0_en.json) controls 2.2.1, 2.2.2, 2.3.1 and 8.3.1 by analogy to broker authorization, [ANSSI DevSecOps v1.0](https://messervices.cyber.gouv.fr/documents-guides/anssi_essentiels_devsecops_v1.0.pdf), the [ANSSI Rust guide](https://anssi-fr.github.io/rust-guide/) and the [Rust reference](https://doc.rust-lang.org/reference/unsafety.html) as consulted on the test date. This is a scoped engineering review, not certification.

| Risk and owner | Resolution and retest |
| --- | --- |
| High, stale authority, policy maintainer, [CWE-367](https://cwe.mitre.org/data/definitions/367.html) and [CWE-862](https://cwe.mitre.org/data/definitions/862.html) | Revoke before publication, pin each job to its revision and reject a foreign or uncollected result after changes. Repeated tests cover late responses, redirected requests, unchanged pauses and failed updates. |
| High, wrong worker or inherited descriptor, isolation maintainer, [CWE-403](https://cwe.mitre.org/data/definitions/403.html) | Verify the runtime before and after namespace entry. Close spare descriptors. Reject a changed binary, symlink, extra interface or unexpected channel. Check live isolation and rendering. |
| Medium, excessive outstanding work, network maintainer, [CWE-770](https://cwe.mitre.org/data/definitions/770.html) | Count cancelled tasks until joined. Verify refusal at capacity, cleanup, timeout and recovery. |
| Medium, misleading closure evidence, test maintainer, [CWE-20](https://cwe.mitre.org/data/definitions/20.html) | Recheck raw TCP termination after TLS EOF or a broken pipe. Reject a stalled peer, extra payload and altered aggregate reports. Repeat on real loopback sockets. |

## Dependency status on the test date

The [component inventory](components.md) and both lockfiles are unchanged. The root lock has no registry packages. The native lock still selects rustls 0.23.49 with std and ring. Project unsafe code remains forbidden and release overflow checks stay enabled. The existing provider deprecation exception remains limited to this TLS 1.3 lab. The ring build and native code are outside the project lint boundary. No new FFI, procedural macro, build script or dependency was added.

The reviewer repeated the [RustSec archive comparison](native-network.md) against the same archive digest. No affected version appeared among 18 applicable ranges for 25 locked packages. Fourteen Linux archives were checked against Cargo checksums. Eleven Windows and WASI entries received only version checks. This snapshot does not constitute a full transitive source audit. Cached Fedora metadata showed no newer security RPM for the 20 scoped names. This cannot exclude pending advisories or prove a backport.

- The build maintainer checked the signed Rust 1.100.1 toolchain against the [Cargo 1.96 fixes](https://blog.rust-lang.org/2026/05/28/Rust-1.96.0/) for CVE-2026-5222 and CVE-2026-5223. Builds ran offline.
- The isolation maintainer checked non-setuid Bubblewrap 0.13.1 against [CVE-2026-87766](https://github.com/containers/bubblewrap/security/advisories/GHSA-pxhw-h44j-8pfx) and [CVE-2026-41163](https://github.com/containers/bubblewrap/security/advisories/GHSA-xq78-7hw4-5jvp), fixed in 0.12.0 and 0.11.2 respectively. Python 3.15.3 is beyond the affected 3.15 range for [CVE-2026-19445](https://www.cve.org/CVERecord?id=CVE-2026-19445).
- The host maintainer should verify distribution fixes for [three low-severity OpenSSL advisories](https://openssl-library.org/news/secadv/20261222.txt) and rerun the TLS tests after patching. The Python fixture uses OpenSSL 4.0.4. Upstream targets 4.0.5 for CVE-2026-95690, CVE-2026-121481 and CVE-2026-120664. The lab uses no DTLS, giant encoding input or certificate callback that accepts errors. No system package was changed.

No unresolved high or critical blocker was identified for this workload. Keep untrusted sites disabled. The workers paint synthetic tiles, without HTML, scripts or response bodies. Real users, managed profiles, browser storage, backup recovery, extension messaging in private browsing, intranet access, DLP, fingerprinting and AI transfers are outside this run. No permissions changed. Windows, macOS and mixed synchronous and asynchronous throughput remain unverified.
