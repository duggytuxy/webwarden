# WardenCore 0.0.1 renderer and filtering experiments

**Decision. Keep the build local.** Chromium ran the signed NETwarden 0.2.14 package. WardenCore evaluated the corresponding Rust rules in a separate process. Both kept manual blocks and allowed media requests. Pausing the first Journal tab also paused the second Journal tab in NETwarden. Only the first tab paused in WardenCore. The difference matters when a user expects the other tab to stay protected.

This report records the earlier controller-based run. The [native network experiment](native-network.md) supersedes its Python transport for the Chromium comparison. The [renderer dispatch report](renderer-dispatch.md) covers the later end-to-end cancellation tests. The following digest refers to the earlier files only.

## Historical procedure

From a trusted checkout on the [tested Linux layout](lab.md), run `sh tools/lab.sh --chromium`. The standalone command `sh tools/lab.sh` omits the Chromium phase. The optional phase needs Fedora Chromium at `/usr/lib64/chromium-browser/chromium-browser` and NSS `/usr/bin/certutil`. Use an ordinary account. Stop if a prerequisite fails. Never disable browser sandboxing or certificate verification to obtain a result.

The reviewed base is `034ddd221bc9228d33be81ea14a90f6b88fa68f41ecb9345247daa16720d4a2a`. The complete local candidate excluding this report has SHA-256 `b0db44ed03d90e8db4eb7157b267f23a6d97193efcfc3ff692ea0fb330099b1b`. With new files visible to Git, reproduce it from the root using the following command.

```sh
git diff --binary --full-index HEAD -- . ':!docs/renderer-comparison.md' | sha256sum
```

The run used Fedora 45 x86_64, Linux 7.3.11, Rust 1.100.1, Python 3.15.3, OpenSSL 4.0.4, Bubblewrap 0.13.1, NSS tools 3.135.0 and [Chromium 159.0.8154.112](https://packages.fedoraproject.org/pkgs/chromium/chromium/fedora-45-updates.html). No additional Rust crates. The signed bundle, keys, workflows and release tooling did not change.

## Synthetic rendering

The [broker driver](../src/bin/render_lab.rs) starts one [raster worker](../src/bin/renderer.rs) for the page and another for a cross-site frame. Each receives only one unnamed local Unix stream for input and output. The [launcher](../tools/render_sandbox.py) checks that binding and closes other inherited access. Each worker uses private Linux namespaces, a read-only root, individual runtime files and a 1 MiB scratch mount. Limits cover CPU time, address space, output file size and core dumps. Both workers simultaneously reserve the same path and loopback port in separate namespaces.

The trusted side binds each channel to the live top document, frame generation and site. A six-byte request includes a sequence and three fixed resource slots. Each grant comes from one revision of the model. The driver validates every row of each 8 by 8 tile before compositing a 4 by 4 region. It rejects stale or out-of-sequence requests. Extra stream bytes can be detected on a subsequent read. This fixed protocol has no general message decoder.

Each run started four processes over the scenario. It composed the first two tiles, simulated an exit between frames, replaced only the child frame, rejected the old generation, then rejected both previous channels after a cross-origin commit. The new page regained normal filtering. Unit tests cover truncated and fragmented tiles, grant validation, sequence limits and document replacement. A separate positive-control experiment verifies host file and listener denial using the same mount and namespace policy.

These are fixed raster operations. No arbitrary HTML or JavaScript runs in the Rust workers. The experiment demonstrates neither a general syscall filter nor a process-tree quota. The [browser isolation design](https://www.chromium.org/developers/design-documents/site-isolation/) still needs navigation races, nested frame lifetimes, hostile content boundaries and crash recovery during actual rendering.

## Chromium comparison

The [launcher](../tools/chromium_lab.py) verifies the signed package and supplies it to the [Linux external installation mechanism](https://developer.chrome.com/docs/extensions/how-to/distribute/install-extensions) inside a temporary filesystem. Startup requires the expected worker, extension ID and manifest version. The browser has its own PID and network namespaces, only loopback, a disposable home and an ephemeral [NSS trust database](https://chromium.googlesource.com/chromium/src/+/main/docs/linux/cert_management.md). DevTools uses inherited pipes. No personal profile or system trust store is mounted. WEBwarden has not implemented an independent CRX3 signature verifier.

The [session](../tools/reference_session.py) uses the real extension options page to import two local tracker hosts, enable listed mode with resource filtering and add a manual block. It opens two Journal tabs and one Studio tab. Each tab requests media, a tracker, a beacon and the manual destination. Checks run immediately after each settings change and after a browser reload with the same URL and a new document loader. The extension reported 20 dynamic rules and no session rules while active, with 21 dynamic and one session rule during the pause. Counts cannot identify an individual matched rule.

For each fetch, the browser must return HTTP 204 or a correlated `net::ERR_BLOCKED_BY_CLIENT`. A separate invalid certificate name must produce a certificate error with zero parsed HTTP requests. Check the browser request origin, destination, sequence and final ordered server receipts. The Rust [reference plan](../src/bin/replay.rs) drives a trusted Python TLS client on the same fixtures. This run predates the native WardenCore network service.

| Phase per run | Chromium delivered | Rust plan delivered | Differing decisions |
| --- | ---: | ---: | ---: |
| Enable | 3 | 3 | 0 |
| Reload | 3 | 3 | 0 |
| Pause on the first Journal tab | 7 | 5 | 2 |
| Reload while paused | 7 | 5 | 2 |
| Resume | 3 | 3 | 0 |
| Reload after resume | 3 | 3 | 0 |
| **72 comparisons** | **26** | **22** | **4** |

Each run recorded 84 HTTP requests. These comprise 12 page loads, 24 unprotected fetch controls, 26 protected browser deliveries and 22 model-driven deliveries. The four expected differences are the tracker and beacon in the second Journal tab before and after reload. Studio remained protected. The runner fails on any other result, missing control, duplicate or wrong destination. Extending NETwarden with a browser-owned, permission-limited tab override requires a separate design. Keep the current site-wide action clearly identified.

## Repeated results and scope

Five fresh sessions gave 340 agreements in 360 comparisons. All 120 unprotected controls succeeded. Both paths delivered 90 of 90 media requests and blocked 90 of 90 manual requests each. The 20 differences were confined to the second tab during the pause. No result here establishes parity for cosmetic filtering, navigation rules, subdomains, real video, live rule updates, unrelated extensions, private profiles, backup restore, Windows or macOS.

The five renderer exercises took 0.11 to 0.12 seconds each. GNU time reported a maximum resident set of 15,648 to 15,700 KiB for the timed command and its descendants. This is a per-process high-water measurement, not their sum. The entire reference command took 1.68 to 1.74 seconds per run, including startup and teardown. At the end of each run, nine sampled Chromium renderer processes showed seccomp mode 2, no new privileges and zero effective capabilities. Summed RSS ranged from 1,082,460 to 1,092,384 KiB and double-counts shared pages. This snapshot cannot attribute RAM to NETwarden or assign a particular site to a PID. Do not compare these memory figures as if they were equivalent workloads.

## Review and outstanding checks

The standalone regression suite passed 40 Python tests and 16 Rust tests in each Rust build profile, with rustfmt, Clippy, ShellCheck, offline bundle verification and the previous 528-decision HTTPS workload. The lead integrator ran the live experiments. Independent Rust, Linux, Chromium and cyberdefense reviewers checked the design and fixes using the [threat model](threat-model.md), including OWASP, ANSSI and applicable CWE guidance.

| Severity | Observation | Follow-up |
| --- | --- | --- |
| Medium | A direct helper launch could use a host profile path. | Reject direct execution before opening a profile or creating trust. Test the guard and browser flags. |
| Low | Same-origin navigation could be mistaken for reload. | Require a changed loader, unchanged URL and a completed document on every reload. |
| Low | A rejected HTTP path could be absent from the certificate control's receipt list. | Count parsed requests before routing. Require zero on the negative listener. |
| Low | Unvalidated controller output or stale worker state could weaken evidence. | Restrict output to the tested format. Exercise deliberate exit, stale channels, boundary sequences and malformed records. |

The [OpenSSL security advisory](https://openssl-library.org/news/secadv/20261222.txt) recommends 4.0.5 for the 4.0 branch. The local package identifies as 4.0.4. The three low-severity issues cover DTLS reassembly, extremely large encoding inputs and a specific error-waiving certificate callback. The lab uses bounded TLS fixtures and no such callback. Check vendor fixes or backports before expanding the workload. No OS update was performed. The review does not certify the operating system, dependencies or browser. No release is authorized by these results.
