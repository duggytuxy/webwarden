# WardenCore local lab

Run this experiment in a trusted, private checkout on x86_64 Linux with glibc. Use an ordinary account with no concurrent writers. Keep system security controls enabled. A missing prerequisite or unavailable namespace leaves the check unverified. Never retry the probe without its sandbox.

For Windows, follow the separate [offline Windows 11 procedure](windows-network.md). The Linux renderer launcher cannot run in that environment.

To test the local desktop application directly, follow the [connected window procedure](connected-window.md). The checks below exercise the engine and the earlier browser comparison separately.

## Run the standalone checks

Use Git, GnuPG 2.4, Python 3.11 or later with SSL support, `/usr/bin/openssl` 3 or later, a system-owned non-setuid `/usr/bin/bwrap` with unprivileged user namespaces, a C linker, Rust 1.85 or later, Cargo, rustfmt and Clippy. See the [tested environment and results](lab-results.md). The manifest minimum is a compatibility target. Only the recorded versions have been exercised.

From the project root, run the [lab script](../tools/lab.sh). New files must be visible to `git ls-files` for the repository checks.

```sh
sh tools/lab.sh
```

The script stops on any error. It checks project files and runs offline Python tests. It verifies and stages the [signed NETwarden package](netwarden.md) under `build/`, runs the Rust checks in debug and release, builds the debug binaries under `target/`, launches the confinement probe and synthetic renderers, exercises HTTPS and measures policy decisions. Cargo uses the lockfile offline. No user browser, browser profile, system trust store or global extension registry is involved.

## Exercise the native network service

The policy crate still has no third-party dependencies. The [native crate](../native/Cargo.toml) has its own reviewed lockfile. On the tested Fedora layout, prepare a trusted Cargo cache and a C compiler for ring. Only the first command below may need registry access. The lab itself runs offline.

```sh
cargo fetch --manifest-path native/Cargo.toml --locked --target x86_64-unknown-linux-gnu
sh tools/lab.sh --native
```

This includes the standalone suite. A separate Bubblewrap session runs the [Rust service](../native/src/main.rs) with loopback only. The controller supplies an ephemeral port and trust anchor. The service creates its own decisions and connections. Compare its trace, TCP accept count, TLS names and ordered HTTP receipts against the independent model. The [native report](native-network.md) describes the synchronous failure cases.

The same command then runs the [renderer dispatch scenario](renderer-dispatch.md) under a fresh fixture CA. The host checks the renderer runtime before the outer namespace starts. Each worker needs nested Bubblewrap support. There is no unconfined fallback. Require ten rendered tiles, seven cancellations, two rejected stale handles, twenty TCP accepts, nineteen HTTPS requests and seven observed peer closures. The last field measures the longest interval in microseconds from a controller signal to the receiver observing closure. A missing or malformed report fails the run.

The final [early cancellation check](early-cancellation.md) uses the isolated Linux network namespace and its own loopback listener. It verifies a pending TCP connection through a bounded read of the namespace's socket table, then cancels a second job at the first post-handshake write. Require zero readable HTTP bytes from either cancelled job and a successful recovery request. The two timing fields measure microseconds from the signal to the acknowledgement after the worker joined. The entire first check must finish before 80 ms, including socket state verification. If the required queue or socket state is unavailable, the test fails. Do not retry on a host interface.

## Add the Chromium comparison

On the tested Fedora x86_64 layout, use the distribution Chromium and NSS tools with the [local reference launcher](../tools/chromium_lab.py). The optional run needs an ordinary user able to create network, PID and nested user namespaces. Keep the system security policy unchanged. Unsupported hosts must leave the comparison unverified.

```sh
sh tools/lab.sh --chromium
```

This includes the native checks and needs the same Cargo cache. A separate Bubblewrap environment runs the signed CRX and a synthetic TLS server. Its disposable home, NSS database and Chromium profile exist only inside the private mount namespace. No external network or personal profile is available. The [native comparison](native-network.md) runs six phases. Only a phase number enters the service after bootstrap. The service returns twelve outcomes after each phase. Never launch the private session module directly.

## Exercise the local controls

After building the debug tools, follow the [scoped settings walkthrough](scoped-settings.md). The optional UI uses a trusted local document, a fresh Chromium profile and a private pipe. The native run also replays 21 panel commands against an isolated receiver. The Python checks require Linux anonymous file descriptors under `/proc`, anonymous Unix sockets and OpenSSL with the `req -CA` option (4.0.4 tested).

## Isolate a failing check

```sh
export CARGO_TARGET_DIR="$PWD/target"
cargo test --target x86_64-unknown-linux-gnu --locked --offline --all-targets
cargo build --target x86_64-unknown-linux-gnu --locked --offline --bins
python3 -I tools/isolation.py
/usr/bin/timeout --kill-after=2s 15s target/x86_64-unknown-linux-gnu/debug/render_lab
python3 -I tools/replay.py
cargo build --target x86_64-unknown-linux-gnu --locked --offline --release --bin replay
/usr/bin/time -f 'max_rss_kib=%M' target/x86_64-unknown-linux-gnu/release/replay --measure
```

The Linux [launcher](../tools/isolation.py) positively checks a disposable host marker and a loopback listener. It runs one fixed dynamically linked [probe](../src/bin/isolation_probe.rs) with a read-only root, individual runtime files and a 1 MiB scratch mount. It clears inherited variables and tolerates only `PWD=/`. The child must be PID 1, miss the host marker, write a private copy and fail to reach the host listener. Binding the same port inside the new network namespace must work. Private sockets are possible. The separate [rendering experiment](renderer-comparison.md) uses the same mounts and namespaces with additional process limits. The default flow does not run Chromium.

## What the standalone Python HTTPS replay checks

The [driver](../src/bin/replay.rs) starts with four documents. Two regular tabs share Journal. Studio has one regular and one private tab in a different container from Journal. All use one synthetic policy. Each round tests media, a tracker, a changing beacon and a manual block for each tab.

1. Round zero has no valid snapshot. All 16 decisions must hold.
2. Rounds 1 to 32 accept 24 complete updates. Every fourth attempt supplies an invalid partial fixture and must preserve the prior revision. Odd revisions block beacons. All revisions block trackers except during an explicit pause in the second tab. A pause never overrides the manual block.
3. The [controller](../tools/replay.py) compares each 16-row frame with independently calculated expectations before sending any request from that round. A mismatched frame stops the run. The next revision waits for the current round's acknowledgement. Tests separately exercise concurrent decisions and publication.
4. Five fixed IPv4 loopback addresses use temporary listeners and an ephemeral certificate trusted only in this client. Each peer is checked before TLS. The listener then closes. The controller sends fixed HTTP requests over the resulting TLS channels. There are no DNS names, proxies, redirects or user input. The temporary key files are removed before the connections open.
5. The receiver identifies each endpoint from its bound address. Compare sequence, endpoint, revision, order and count. A fixed HTTP 204 response confirms delivery. [Negative controls](../tests/test_replay.py) corrupt simulated receipts and trace rows to verify the comparator rejects them.

All five TLS connections are established in advance, including the manual-block fixture. This measures HTTP dispatch after policy checks. It cannot demonstrate blocked DNS, TCP or TLS handshakes, video decoding, concurrent network updates or host-wide network confinement. The replay controller is trusted. The Rust broker cannot stop a caller that ignores a decision.

## Measure only the model

`target/x86_64-unknown-linux-gnu/debug/replay` prints only synthetic rows, in the order round, tab, destination, revision, verdict and send bit. Revision zero encodes a hold. `--step` is reserved for the controller. `--measure` runs a single-threaded workload with 1, 10 and 50 simulated tabs. It reports p50 and p95 of **batch averages**, in nanoseconds per decision, over 200 batches of 4,096 decisions after 10 warmups. The update variant publishes once per 256 decisions. Setup, HTTPS and rendering are excluded. Compare like builds and record machine load, peak RSS and repetitions.

See [architecture](design.md), [threat model](threat-model.md) and [remaining browser tests](netwarden.md).
