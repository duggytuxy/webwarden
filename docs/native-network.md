# WardenCore 0.0.1 native HTTPS experiment

**Local only.** WardenCore now decides whether to open its own TCP connection and sends the allowed request over TLS. The listener saw 180 connections for 528 decisions in each of five final runs. The other 348 decisions produced no extra connection to that listener. This evidence covers synthetic resources on loopback. Keep arbitrary websites disabled.

See the [Windows 11 network report](windows-network.md) for the Winsock port and six distinct certificate refusals.

This historical report covers the synchronous baseline. Its digest and timings predate the [live renderer integration](renderer-dispatch.md). The current native command runs both experiments and the [early cancellation checks](early-cancellation.md).

## Revision and reproduction

The base is `034ddd221bc9228d33be81ea14a90f6b88fa68f41ecb9345247daa16720d4a2a`. The SHA-256 of the full local diff excluding this report is `e27742f77e053c8f929ec1fe7a0147221081855ad8e3d05a2ec3f985e2360cb3`. Make new paths visible to Git and run the following command at that base.

```sh
git diff --binary --full-index HEAD -- . ':!docs/native-network.md' | sha256sum
```

Follow [the lab instructions](lab.md) for the locked Cargo cache. Use `sh tools/lab.sh --native` for the service or `sh tools/lab.sh --chromium` for both. The standalone command retains the original preconnected Python replay as a separate regression check. The [earlier comparison](renderer-comparison.md) used a precomputed Rust plan. The new comparison launches a live Rust process and sends only a phase number after bootstrap.

Fedora 45 x86_64, Linux 7.3.11, Rust 1.100.1, Python 3.15.3, OpenSSL 4.0.4, Bubblewrap 0.13.1 and Chromium 159.0.8154.112 were used. Tests target this host layout. No production software was installed.

## Authority and protocol

- The [service](../src/network.rs) owns its broker. Every dispatch requires a current document handle. Every redirect returns to policy evaluation. The service never accepts a caller's verdict. The exclusive borrow serializes navigation, updates and dispatch. No policy lock is held during network I/O.
- The [launcher](../tools/chromium_lab.py) checks the local executable's owner, mode and path and creates an unprivileged private environment with only loopback, a temporary home and no personal profile. The [controller](../tools/reference_session.py) generates an ephemeral CA and leaf. It discards key files before listening. The controller and local build are trusted. A compromised controller could substitute a trust anchor.
- The [child](../native/src/main.rs) reads an unprivileged port and DER length as two big-endian unsigned 16-bit integers, then 1 to 4,096 certificate bytes. The controller supplies no URL or policy flags. Only phase numbers 1 through 6 in order are valid for comparison. Missing data, out-of-order input, a failed exchange or a malformed reply fails the run.
- The [transport](../native/src/transport.rs) connects only to `127.0.0.1`. Four fixed names under `.test` select SNI and the Host header. No DNS, proxy, cookies, credentials, resumption, client certificate or automatic retry. Each hop uses a fresh TLS 1.3 connection. The first HTTP request follows certificate verification. Only the exact 204 and 302 fixture header formats are supported, within 256 bytes. Connections close after the result. This parser does not inspect any later records or process response bodies.
- A redirect must keep HTTPS, the same port and synthetic path and use a known destination. The initial exchange may be followed by up to three authorized redirects. A two-second I/O budget per hop bounds waiting on a stalled socket. A chain can still delay control changes for about eight seconds plus scheduling. The outer session has a 60-second timeout.

## Observations

The [listener](../tools/native_fixture.py) checks raw accepts, TLS names, HTTP bytes, ordering and duplicates. It compares all 528 rows with an independent Python calculation. The first 16 decisions wait for policy. Of 32 update attempts, 24 succeed and eight incomplete candidates retain the prior revision. Four tabs include a private context and a second container. An active pause permits the listed destinations only within its intended scope.

| Native cycle per run | Observed |
| --- | ---: |
| Accepted media connections | 128 |
| Tracker connections during the explicit pause | 11 |
| Beacon connections allowed by the revision or pause | 41 |
| Manual destination connections | 0 |
| TCP accepts and matching HTTPS receipts | 180 |
| Held or blocked decisions | 348 |

Separate controls verify 11 exchanges covering redirect policy, manual denial during a pause, an allowed follow-up, an unknown redirect, oversized input, a bounded loop and recovery. Stale and closed documents add no connections. An unknown CA and a wrong host each cause a certificate error with no HTTP request. A stalled TLS peer yields no decision flags. An invalid initial phase and an early pipe close yield no connection.

The reference runs use a signed NETwarden 0.2.14 CRX in a new regular Chromium profile. Each run compares 72 resource decisions. Of these, 68 match. A pause on the first Journal tab also pauses the second Journal tab in NETwarden. WardenCore keeps the second tab protected. The four differences are the tracker and beacon in that second tab before and after reload. Studio remains protected. Both paths allow all 18 media requests and reject all 18 manual destinations per run. Each receiver trace has 84 entries covering 12 page loads, 24 unprotected controls, 26 Chromium deliveries and 22 native deliveries. These counts do not measure speculative browser connections.

## Cost on this host

Five runs of each Python launcher were timed with GNU time before and after enabling `TCP_NODELAY` on each Rust client socket. Both batches include the intentional two-second stall and startup for the native run. Chromium runs separately. The timing check for the stalled peer was refined to count from the phase write to avoid a late supervisor wake-up.

| Timed command | Before | With immediate small writes |
| --- | ---: | ---: |
| `python3 -I tools/chromium_lab.py --native` | 10.57 to 10.63 s | 2.62 to 2.66 s |
| `python3 -I tools/chromium_lab.py` | 2.66 to 2.71 s | 1.73 to 1.77 s |

GNU time reported a high-water RSS of 22,052 to 22,184 KiB for the native launcher run. This measurement cannot isolate the Rust process or sum all resident memory. Nine sampled Chromium renderers per run had 1,085,932 to 1,093,468 KiB summed RSS, which double-counts shared pages. They reported seccomp mode 2, no new privileges and zero effective capabilities. These timings do not predict page speed or the memory cost of an installed browser.

## Defense review

Independent reviewers checked the policy lifecycle, transport, fixture, launcher and negative controls. The regression suite covers 53 Python cases and 24 Rust cases per build profile across both manifests. It includes the earlier renderer and replay checks. The references below guide review and do not certify the software.

| Severity if missed | Control and verification |
| --- | --- |
| High, stale or inherited authorization | Check each hop with the current document. Exercise rejected snapshots, navigation, stale handles, manual blocks and pauses. [CWE-862](https://cwe.mitre.org/data/definitions/862.html) and [CWE-367](https://cwe.mitre.org/data/definitions/367.html). |
| High, request sent outside policy | Restrict destinations and reject unrecognized redirects. Verify the TLS name and root before HTTP. [OWASP SSRF prevention](https://cheatsheetseries.owasp.org/cheatsheets/Server_Side_Request_Forgery_Prevention_Cheat_Sheet.html), [CWE-918](https://cwe.mitre.org/data/definitions/918.html) and [CWE-295](https://cwe.mitre.org/data/definitions/295.html). |
| Medium, stalled transport | Check the remaining deadline around I/O, including after the final read. Test the stalled peer and redirect limit. [CWE-770](https://cwe.mitre.org/data/definitions/770.html). |
| Low, misleading evidence | Validate phase flags, session rule presence and positive renderer samples again outside the sandbox. Negative tests reject conflicting results, early EOF and invalid counts. Keep diagnostic output restricted to synthetic fields. [CWE-532](https://cwe.mitre.org/data/definitions/532.html). |

[ANSSI DevSecOps guidance](https://messervices.cyber.gouv.fr/documents-guides/anssi_essentiels_devsecops_v1.0.pdf) informed the isolation, dependency inventory and independent test review. The [native lockfile](../native/Cargo.lock) SHA-256 is `2ed6475656ce4684b6e2d95e63f78875c606aad9a16abdac8de9fbc3a036b9bb`. An independent comparison of 25 registry versions with the [RustSec database](https://github.com/RustSec/advisory-db) found no affected version among the 18 relevant active advisory ranges examined. The archive SHA-256 was `8fe4fa72c6595159b847f42eabf85bf485c91ed20d45918b917763d88edc5f28`. The reviewer verified 14 downloaded Linux archives against Cargo checksums. The remaining 11 Windows and WASI dependencies received version checks only. This was a snapshot comparison. Repeat on updates and before distribution.

The [rustls ring provider](https://docs.rs/rustls/0.23.49/rustls/crypto/ring/fn.default_provider.html) is deprecated for lack of post-quantum support. Its use is scoped to the closed fixture. The narrow compiler expectation must be revisited with the provider. Dependencies include native and unsafe code outside the project's Rust lint boundary. The [host OpenSSL advisory follow-up](renderer-comparison.md) remains open. Check vendor patches before broader tests.

This work adds no extension permissions or profile migration. Private extension access, real identity isolation, backups, DNS, production TLS, connection pooling, concurrent cancellation, media playback, real renderer IPC and non-Linux systems remain unverified. Keep these out of the acceptance claim.
