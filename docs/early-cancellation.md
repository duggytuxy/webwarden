# WardenCore 0.0.1 early cancellation

**Local Linux test, 26 December 2026 UTC.** A cancelled connection no longer has to wait for the 100 ms connect timeout. The budget for a legitimate connection stays at 100 ms. On a deliberately full loopback queue, the median interval between cancellation and worker completion fell from 98.356 ms to 0.218 ms. A separate test cancelled at the first application write. The controlled server observed zero readable HTTP bytes from either cancelled operation. Each cycle then delivered one legitimate request.

## Reviewed revision

Base commit `034ddd221bc9228d33be81ea14a90f6b88fa68f41ecb9345247daa16720d4a2a`. SHA-256 of the full working diff excluding this report is `15214d80fcf6d71e9f565a610a537d2fa58592f239893c1144de2c4110758083`. The independently reviewed source and test delta from the prior local tree `ea47f0a7fed9d64616fb97cc8454ddd8c7c166db76d8c535f6c98e7abe651b04` is `95e9b393f6dced0aa96e6b1c25c03e3bf06a293650f577828fbec1ada4ab664d`. From the trusted lab checkout with all additions visible to Git, verify the first digest and run the [offline lab](lab.md).

```sh
git diff --binary --full-index HEAD -- . ':!docs/early-cancellation.md' | sha256sum
sh tools/lab.sh --chromium
```

## What changed

- The [live transport](../native/src/transport.rs) registers a TCP handle before one [nonblocking connect](https://man7.org/linux/man-pages/man2/connect.2.html). It checks the pending error and exact connected peer. A [condition variable](https://doc.rust-lang.org/std/sync/struct.Condvar.html#method.wait_timeout_while) wakes on cancellation. Otherwise probes wait up to 2 ms between attempts, within the original timeout. The synchronous comparison driver remains separate.
- A [revocable permit](../src/network/live.rs) serializes each connection attempt or single [nonblocking send](https://man7.org/linux/man-pages/man2/send.2.html) with cancellation. The guard covers neither TLS computation nor a blocking write. The flag prevents new admissions. Revocation drains an admitted operation before returning, wakes pending work and requests socket shutdown. No socket lock spans shutdown. The existing per-hop limit, redirect checks, eight-job limit and final result validation still apply.
- The [renderer supervisor](../src/render.rs) checks for exit again after 1 ms on the first wait and backs off to 5 ms thereafter. It still verifies EOF and exit status.

Cancellation cannot undo a connection attempt, TLS metadata or bytes already submitted to the kernel. A send admitted just before revocation may still finish while revocation is waiting. The earlier scenario deliberately cancels six jobs per cycle after HTTP is received. Their results are discarded. The new protection narrows the window before transmission. It cannot retroactively prevent those six deliveries.

## How to read the measurements

The [receiver](../tools/early_fixture.py) runs on isolated IPv4 loopback. A control connection fills the [listen queue](https://man7.org/linux/man-pages/man2/listen.2.html). The receiver validates the listener, both ends of the control and a separate SYN_SENT socket in the namespace's [Linux socket table](https://docs.kernel.org/networking/proc_net_tcp.html). It signals cancellation, waits for acknowledgement after the worker joins, then checks that the pending socket is gone and only the control is accepted. The initial sampling delay avoids reading the table during socket insertion. Unexpected duplicate rows remain an error. This deprecated kernel interface is a Linux test dependency. Missing evidence fails the test.

The [controller](../native/src/early.rs) requires the worker still to be pending before cancelling it. The entire TCP check from the start command to the state and queue recheck must take less than 80 ms. The old blocking transport failed this control. The separate prewrite case waits for TLS 1.3 authentication, pauses immediately before an application record can enter the socket and revokes before resuming the writer. It requires the expected server name, no readable HTTP and TCP EOF or reset. A reset can discard incomplete records. Neither this test nor the kernel snapshots constitute a packet capture.

The following intervals are in microseconds, measured from the cancellation signal to the acknowledgement after the worker joined. They exclude the subsequent receiver check. Each row has 200 observations. The two batches ran separately with one synthetic certificate authority per batch on the [same Fedora host](native-network.md). The historical control used an instrumented blocking connect and a longer measurement window to capture the timeout. The current lab rejects that delay.

| Cancellation window | Minimum | Median | p95 | Maximum |
| --- | ---: | ---: | ---: | ---: |
| Blocking connect | 97,635 | 98,356 | 98,933 | 99,051 |
| Revocable connect | 88 | 217.5 | 283 | 651 |
| Before the application write, prior path | 215 | 291 | 312 | 416 |
| Before the application write, guarded path | 198 | 256 | 306 | 329 |

The test harness already prevented readable HTTP during the scheduled prewrite pause on the prior path. The guarded version additionally orders admission against revocation. These measurements do not establish an absolute latency bound or a real-world leak rate.

## Regression and independent review

- All 74 Python tests and 43 Rust cases per debug and release profile passed on x86_64 Linux. The review included formatting, Clippy with warnings denied, locked offline builds, 2,400 additional live-policy test executions and 100 additional write-barrier checks.
- Five paired native and Chromium runs each retained 528 native decisions, 180 delivered requests, 348 withheld decisions, 11 boundary exchanges, two rejected certificates, ten rendered tiles, seven verified closures and two stale document refusals. Chromium 159 with the signed NETwarden 0.2.14 package retained the four expected pause-scope differences in 72 comparisons.
- Maximum signal-to-peer-close times in the original renderer scene were 1,995, 983, 2,323, 1,117 and 872 microseconds. The full native command, including an additional TLS fixture, took 3.76 to 3.80 seconds compared with 3.66 to 3.74 seconds previously. GNU time reported a peak of 22,420 to 22,588 KiB compared with 22,440 to 22,636 KiB. The reference command took 1.80 to 1.88 seconds. Launcher totals cannot measure individual worker memory or browser smoothness.
- Four specialists covered transport, authorization, dependency provenance and receiver evidence. The review applied [OWASP ASVS 5.0.0](https://github.com/OWASP/ASVS/blob/v5.0.0/5.0/docs_en/OWASP_Application_Security_Verification_Standard_5.0.0_en.json) V8.3.1, V15.2.2, V15.2.4 and V15.4.1 through V15.4.3 by analogy, [ANSSI DevSecOps v1.0](https://messervices.cyber.gouv.fr/documents-guides/anssi_essentiels_devsecops_v1.0.pdf), the [ANSSI Rust guide](https://anssi-fr.github.io/rust-guide/) and [Rust reference](https://doc.rust-lang.org/reference/unsafety.html) on the review date. No certification is implied.

| Impact and owner | Finding, correction and follow-up |
| --- | --- |
| High, network maintainer, [CWE-367](https://cwe.mitre.org/data/definitions/367.html) | A permission check separated from the socket operation could become stale. Serialize the final admission and drain a previously admitted call. Verify cancellation before, during and after waits, including later redirects. |
| Medium, lab maintainer, [CWE-20](https://cwe.mitre.org/data/definitions/20.html) | A slow timeout or ambiguous socket state could count as success. Validate both control endpoints, enforce a shorter end-to-end budget and reject misleading aggregate times. The independent recheck rejected 80, 100 and 125 ms samples. |
| Low, fixture maintainer, [CWE-636](https://cwe.mitre.org/data/definitions/636.html) | TLS can retry a buffered record during flush after a failed test barrier. Latch failure until explicit release. Independent tests covered disconnected channels and timeouts. Ten controller EOFs and ten invalid markers at the real TLS boundary yielded no readable HTTP or premature success. |

## Dependency and scope limits

The [root lock](../Cargo.lock) remains dependency-free outside the standard library. The [native lock](../native/Cargo.lock) SHA-256 is `d219e3ce7420aa3c6a443842be8bdeabcc16e0a5ab90132c6322302001532e9d`. The service uses [socket2 0.6.7](https://github.com/rust-lang/socket2/tree/4104b6ab46442f9de31bb8452b2d78143b0cb3ee) without optional features and [libc 0.2.192](https://github.com/rust-lang/libc/tree/898887761a5cc756e40aedf055397feb7a77adce) for Linux constants. The latter was already locked and now uses default and std features. The reviewer compared sources with upstream and examined native socket calls, address construction, close-on-exec, build scripts and linked libraries. No new build script or procedural macro was added. Third-party unsafe code remains outside the project's unsafe-code prohibition. Release overflow checks remain enabled.

The [RustSec archive](https://github.com/RustSec/advisory-db) had the same digest as the [prior audit](native-network.md). An independent range comparison of 19 active entries found no affected version among 28 locked registry packages. All sparse-index checksums and 15 Linux archives matched. Thirteen Windows and WASI entries received metadata checks only. [RUSTSEC-2020-0079](https://rustsec.org/advisories/RUSTSEC-2020-0079.html) covers an old address-layout issue fixed in socket2 0.3.16, including [CVE-2020-35920](https://www.cve.org/CVERecord?id=CVE-2020-35920). The verified Fedora toolchain uses Rust 1.100.1. The [previous host advisory review](renderer-dispatch.md) still applies. The host maintainer should verify distribution fixes for the three [low-severity OpenSSL issues](https://openssl-library.org/news/secadv/20261222.txt) and rerun TLS tests. No host package was modified.

No unresolved high or critical blocker was identified for the fixed local workload. Real sites, other systems, production DNS, real account isolation, extension permissions, restoration, interactive rendering, managed policies and arbitrary traffic remain outside this run. No permission or profile data changes were made.
