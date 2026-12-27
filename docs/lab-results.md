# WardenCore 0.0.1 initial local evidence

This historical run predates the renderer and Chromium experiments. Its digest and totals refer to the first local candidate. See the [renderer experiment](renderer-comparison.md) and [current network comparison](native-network.md) for later results and limitations.

**Decision. Continue local engineering.** The policy model, HTTPS fixture and Linux probe passed the checks below. Keep arbitrary web content disabled. There is no browser release or certification.

## Baseline and reproduction

- Reviewed against Git revision `034ddd221bc9228d33be81ea14a90f6b88fa68f41ecb9345247daa16720d4a2a`. SHA-256 of the full-index diff excluding this evidence file was `0f27237705c0214376af70374d1476ac138af5b6770726db3e71f271120b0360`.
- Fedora 45, Linux 7.3.11-300.fc45.x86_64, AMD Ryzen 5 5500U. Fedora Rust, Cargo, Clippy and rustfmt 1.100.1 packages were signature-checked and extracted into a private temporary directory. No third-party crates. Python 3.15.3, OpenSSL 4.0.4 in both the CLI and Python, Bubblewrap 0.13.1, Git 2.98.0 and GnuPG 2.4.9.
- Follow the [lab instructions](lab.md). To reproduce the diff digest with the candidate staged against the above base, run the following command at the repository root.

```sh
git diff --cached --binary --full-index HEAD -- . ':!docs/lab-results.md' | sha256sum
```

## Observed results

| Check | Evidence |
| --- | --- |
| Source and package | Formatting, Clippy with warnings denied, ShellCheck, whitespace checks and 29 offline Python tests passed. Offline signature, identity, manifest and staging checks passed for the unchanged NETwarden 0.2.14 bundle. |
| Rust | Eight broker and three driver tests passed in both development and optimized builds. The concurrency checks cover readers and competing writers. They do not exhaust all schedules. |
| Updates | 33 rounds, including a cold start, 24 accepted revisions and 8 rejected candidates. All 528 decisions matched the independent expectations. 16 were held, 128 manually blocked and 204 blocked by tracking rules. |
| HTTPS | 180 expected HTTP requests and 180 exact receipts. They comprise 128 synthetic media requests, 41 beacons and 11 explicitly paused tracker requests. There were 160 ordinary allows and 20 allows due to pause. No unexpected HTTP request or missing segment. |
| Negative controls | The offline comparator rejected an injected tracker receipt, a missing segment, swapped endpoints, duplicates, reordered records, a wrong revision and altered trace data. The driver rejected short, repeated and wrong acknowledgements. |
| Linux | The positive host file and listener checks passed. The confined child saw neither the host marker nor the host listener. Private scratch and binding its own loopback port worked. A sandbox that could not establish trusted executable ownership failed closed. |

## Policy measurements

Five runs of the optimized driver, on an otherwise uncontrolled development laptop. Values are the median of the five reported percentiles for **batch averages**, in nanoseconds per modeled decision. The baseline uses the same policy with no writes. The other run publishes every 256 decisions. No claim of statistical significance or browser performance follows.

| Synthetic tabs | Baseline p50 | Baseline p95 | With updates p50 | With updates p95 |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 19.38 | 20.29 | 19.29 | 20.37 |
| 10 | 20.14 | 20.96 | 20.18 | 20.95 |
| 50 | 19.67 | 20.40 | 19.71 | 20.44 |

The whole measurement process peaked at 2,252 to 2,408 KiB RSS across those five runs. These figures exclude HTTPS, extension execution, rendering and real filter lists. Rebaseline when those exist.

## Independent review

The policy, Linux isolation, threat modeling and cyberdefense assurance specialists cross-checked the implementation. The assurance reviewer checked the broker, launcher, trace, test controls and threat model independently of their authors. The policy specialist also reviewed the replay driver and lab entry point. The live HTTPS and namespace runs were performed by the lead integrator.

| Severity | Finding and change | Regression evidence |
| --- | --- | --- |
| Medium | A receipt could inherit its destination from the sender. Register each bound receiver independently and check its address and Host header. See [CWE-345](https://cwe.mitre.org/data/definitions/345.html). | Five separate loopback IPs. Swapped pairs and wrong destinations rejected on follow-up. |
| Medium | A custom Cargo target could leave stale binaries in the lab path. Build and consume an explicit target triple. | The full lab passed with a conflicting ARM target environment on x86_64. |
| Low | An OS error could expose a local account path. Print only a fixed message or numeric error. See [CWE-532](https://cwe.mitre.org/data/definitions/532.html). | Sentinel path tests passed for both Python launchers. |
| Low | Shell directory search and a failed UID lookup could interfere with guard checks. Clear `CDPATH` and separate the lookup. | Independent guard simulations and a full run with `CDPATH=/` passed. |
| Low | Pause retention and concurrent observations were insufficiently precise. Document same-scope retention and synchronize readers before and after the first write. | Both concurrency tests passed 32 extra runs. Reviewers checked the revised contract. |

See the [threat model](threat-model.md) for OWASP and ANSSI guidance. The dependency sample covers the upstream Bubblewrap [setup](https://github.com/containers/bubblewrap/security/advisories/GHSA-pxhw-h44j-8pfx) and [privileged installation](https://github.com/containers/bubblewrap/security/advisories/GHSA-xq78-7hw4-5jvp) advisories and the [Cargo registry advisory](https://blog.rust-lang.org/2026/05/25/cve-2026-5223/). The host version exceeds both published Bubblewrap fix versions, the launcher refuses setuid executables and the crate has no registry dependencies. This is a targeted review. Full host package, toolchain, kernel and transitive advisory coverage remains open.

## Open questions at the time of this run

- Compare against the actual [pinned extension](netwarden.md). The fixture's tab-scoped pause differs from the extension's hostname scope. Two synthetic modes share the policy. There is no private extension access or storage isolation test yet.
- Implement authenticated renderer and frame channels, enforce rules at the final network dispatch point, then test cross-site navigation, crashes and recovery. No Windows, macOS or real renderer sandbox tests ran.
- Test real media, large rule sets, backups, redirects, DNS, DNS prefetch, speculative connections, service workers and live updates with requests in flight. Preconnected TLS channels and sequential rounds cannot prove these properties.
- Assign named maintainers, select runtime dependencies and complete the [adoption and patch review](components.md) before exposure to untrusted input.
