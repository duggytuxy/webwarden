# WEBwarden 0.0.1 threat model

**Local laboratory only.** Protect the host, the integrity of each policy decision and the accuracy of the test record. Use a private checkout, a trusted toolchain and an unprivileged account on a controlled host. A compromised kernel, local account or build can falsify the experiment. Keep real profiles, signing material and external destinations out of the lab.

The [native window](native-window.md) also trusts the installation tree, OS loader, system fonts and Qt platform plugin. A same-account writer can replace files between inspection and launch. Keep the directory private. Never load an untrusted document into this process.

The [connected desktop](connected-window.md) additionally trusts the test issuer and a private staging directory. A receipt authenticates a fixed local test exchange. It cannot authorize another tab or identify a public website. A failed command retires the entire session. Displaying untrusted media will require a separately confined decoder and renderer.

## What crosses a boundary

```text
Fixed synthetic actions and rule candidates
    -> Rust policy model (live documents, scoped settings, active revision)
    -> Python replay client -> loopback HTTPS fixture -> received sequence
Independent expectations ---------------------------------> comparison

Separate trusted offline controls
    Local file in a temporary Chromium profile -> top document binding
        -> bounded pipe -> Rust panel -> network service with in-memory delivery
    Ephemeral TLS peers on socket pairs -> public certificate fields only
    Independent scripted replay -> Rust panel -> isolated HTTPS receiver

Native desktop window on Linux and Windows
    Trusted Qt widgets -> fixed commands -> sibling Rust controller over pipes
    Policy -> verified TCP pair -> TLS 1.3 fixture -> closed media catalog
    Matching receipt and revision -> checked raster -> fixed palette in Qt
    No arbitrary content, extension host, public certificate or DNS resolver

Separate Linux experiment
    Host launcher with a test file and loopback listener
        -> Bubblewrap namespaces -> fixed probe -> test result
    Rust broker -> two private channels -> isolated page and frame workers
        -> bounded tiles -> trusted compositor

Live Linux renderer test
    Private per-frame channel -> trusted controller -> revocable native job
    Isolated loopback listener -> timing signal -> controller lifecycle transition
    Checked grant mask -> renderer -> validated tile, or no grant on cancellation

Separate Windows 11 experiment
    Trusted read-only tools -> fixed pipe bootstrap -> native Winsock and rustls
    Offline VM -> loopback TLS receiver -> bounded synthetic receipts
    Separate output disk -> shutdown -> host validates expected results as data

Separate reference environment
    Verified CRX -> temporary Chromium profile -> local HTTPS server
    Trusted controller -> phase number -> Rust policy and native TLS -> same server
    Receiver records and browser outcomes -> comparison
```

In the original standalone replay, the Python client has the authority to send requests. The model cannot force it to obey a decision. A local peer can also contact the listener. Treat network input as untrusted and discard a contaminated run. A successful replay measures this workload only. It demonstrates neither media playback nor enforcement by the [bundled extension](netwarden.md).

In the [Windows experiment](windows-network.md), the VM replaces the Linux network namespace. The guest has no network adapter, shared folder or clipboard. A malicious guest administrator or tampered fixture could falsify the results. Reject unexpected interfaces, paths, peers, trust input, request bytes or extra receipts. Validate exit codes and guest evidence outside the VM. Never treat a success message from the UI or a directory name as proof of TLS or isolation.

The [native path](native-network.md) gives the Rust service sole control of its own dispatch. Its trusted launcher creates an isolated network namespace. The controller sets the fixture port and ephemeral trust root. Neither a real site nor a renderer may supply those values. An executable path check alone cannot establish confinement. Browser and service share a fixture namespace in the comparison. They are trusted test peers. The comparison cannot demonstrate containment of hostile content.

## Lab acceptance criteria

Severity describes the impact of a failed control. Record actual results separately for each run.

| Risk | Responsible role | Required evidence |
| --- | --- | --- |
| High. A page chooses the scope of another document. | Browser maintainer | Bind one trusted file, main frame and generation. Only Rust chooses the current document. Reject stale commands, malformed replies, conflicting fields and retries. No page, extension or renderer may use this lab control endpoint in production. |
| High. A setting survives an identity change. | Policy maintainer | Check same-site peers, reset, override precedence, last-private-tab closure, temporary container cleanup and tab ID reuse. Never derive authority from a label. |
| High. A trusted connection hides a blocked destination. | Browser and network maintainers | Verify the hostname and expiry independently. Give the warning precedence over transport and reject every dispatch on warning documents. See [local evidence and limits](scoped-settings.md). |
| High. A stale sender changes another tab's policy. | Policy maintainer | Resolve the current document from broker state. Reject stale handles after navigation or close. Pause one tab and check a second tab on the same origin and another site. Keep manual blocks active throughout. |
| High. An old request still grants a tile or cancels an unrelated job. | Renderer and network maintainers | Bind the frame to its own channel and the current document. Revoke before changing authority. Reject foreign job handles and stale completions. Confirm actual peer closure and delivery to an unaffected tab. |
| High. A revoked request starts a new connection or emits a new record. | Network maintainer | Register before connecting. Serialize one nonblocking connect or send with revocation. Verify pending socket disappearance and no observable HTTP at the controlled receiver for early cancellations. Test a stalled or disconnected test controller. Already admitted or transmitted data cannot be recalled. |
| Medium. Abandoned jobs exhaust resources. | Network maintainer | Count unfinished and uncollected work against the eight-job budget. Bound connection time and redirects. Stop, join and test reuse after cancellation. |
| High. A refresh briefly permits a blocked request. | Policy maintainer | Hold requests before the first valid revision. Publish only a complete, newer, accepted snapshot. Reject invalid candidates without changing the last good revision. Check the changing beacon decision against its own revision and verify persistent blocks. |
| High. Traffic escapes the fixture or a false result passes. | Test maintainer | Use fixed loopback destinations and per-run TLS trust without proxies or external name lookup. Only the native redirect fixture may use exact, bounded redirects. Authorize every hop independently. Bound input and runtime. Compare exact ordered receipts, including duplicates. Require the checker to reject a deliberately leaked tracker and a missing allowed segment. |
| High. A process reaches host resources. | Isolation maintainer | Verify the host can read the marker and reach the listener. Keep both live. Require the confined probe to fail both accesses while its own scratch space works. Stop on launch failure, timeout or ambiguous output. Never retry unconfined. |
| High. Evidence discloses private data. | Test maintainer | Retain synthetic labels, sequence numbers, revisions and counts only for request traces. Check failure output too. Keep keys temporary. Exclude credentials, profile data, URLs and request bodies from reports. |

The [Bubblewrap](https://github.com/containers/bubblewrap/blob/main/README.md) tests confine a fixed probe and two synthetic rendering roles. A private network namespace can still create sockets. The standalone tests run separately from the [combined renderer and network experiment](renderer-dispatch.md). The latter gives each worker a separate network namespace inside the fixture. The launcher compares file identity, mode and digest to a read-only inventory after the outer user namespace changes the apparent owner. The inventory depends on a trusted host and a private checkout. The renderer never receives the service's network socket. A closure cannot retract a request the peer already received.

The [Windows AppContainer test](windows-renderer.md) exercises the broker, renderer and fixed dispatch decisions separately from the [Windows TLS service](windows-network.md). It distinguishes observed denial from a connection timeout. Neither test allows an untrusted site to load in the desktop.

### Additional boundaries

| Risk | Mitigation and verification |
| --- | --- |
| High. A frame claims another channel or reuses an obsolete grant. | Bind an anonymous Unix stream to a broker-owned top document and frame generation. Check the exact request, sequence and live document before authorizing a tile. Revoke both channels on navigation. No ambient descriptor transfer. See [CWE-403](https://cwe.mitre.org/data/definitions/403.html). |
| High. A worker exhausts the host. | Limit frames, message sizes, response times, CPU, address space and scratch files. The limits apply per process. Process-tree controls and a syscall policy remain open. See [CWE-770](https://cwe.mitre.org/data/definitions/770.html). |
| High. The reference browser changes a personal profile or reaches external hosts. | Use a separate root, private network, private home, disposable trust and pipe-only debugging. Reject an unconfined invocation. Verify the signed package before launch and the runtime identity afterward. |
| Medium. A DNS, certificate or fetch failure appears as a successful block. | Correlate each client block with the request and browser session. Verify positive controls, a rejected certificate name, request initiators and ordered server receipts. |

## Required browser boundaries

The following process split is a design constraint for future work. Each service owner must provide independent evidence before enabling its privileges.

| Process and owner | Least privilege and tests still required |
| --- | --- |
| Browser and broker, desktop team | Own trusted UI, navigation, permissions and document identity. Authenticate the sending channel and authorize each operation against live frame, origin, profile, private session and container state. Reject malformed, stale and replayed messages, including after a crash. |
| Renderer, isolation team | Treat web content and even a compromised renderer as hostile. Separate unrelated sites, including embedded frames. Deny direct host files and sockets. Exercise navigation, renderer termination and recovery on every target OS. |
| Extension host, integration team | Give NETwarden ordinary revocable permissions. Validate sender, action and parameters. Keep private access off by default. Compare against the pinned extension in an isolated compatible browser. Test disable, removal and upgrade. |
| Network service, networking team | Enforce policy before dispatch, including each redirect, worker and speculative request. Revoke a pause before leaving its exact top origin. Check TLS failures, DNS isolation, cold start and live updates with continuous playback. |
| Storage service, privacy team | Partition data and caches by browser-owned context and site. Test deletion, private worker isolation and restore. Reject malformed or oversized backups atomically. Require consent before contacting restored subscriptions. |
| GPU and media services, graphics team | Validate resource handles, buffers and quotas in isolated processes. Test cross-site surface reuse, invalid input and exhaustion. Deny profile and network access. |
| Updater, release team | Verify [signed artifacts](releases.md), identity, version and freshness before installation. Test substitution, rollback and interrupted recovery. Keep private signing keys outside CI. |

### Privileged messages and outstanding risks

| Boundary and severity | Authorization, failure behavior and residual test |
| --- | --- |
| Broker to storage, high | Bind each read, write, restore or deletion to a live profile, site, private context and storage partition. Reject a mismatched handle without looking up another partition. Crash recovery and backup migration could reintroduce deleted state. Test an interrupted restore, denied cross-profile read and private-session teardown before enabling storage. |
| Broker to media and GPU, high | Accept a bounded buffer descriptor for one live surface generation and decoder. Reject stale ownership or invalid dimensions and discard output on worker death. Driver memory reuse could expose a prior frame. Test quotas, surface recycling across origins and forced decoder reset before enabling shared surfaces. |
| Update service to installer, critical | Authorize only an independently verified artifact identity, digest and increasing version. Never pass the signing key to the browser. Preserve the last known good installation on failure. Compromised distribution or interrupted writes could cause rollback. Reject substituted artifacts, revoked keys and older versions, then prove recovery after interrupted installation. |
| NETwarden host to broker, high | Accept a policy change only from an authenticated extension channel in the current scope and revision. Reject stale updates and invalidate grants on revocation. Test late messages after removal and attempts to edit a different profile before enabling the host. |

The browser services in this table remain design constraints. The synthetic tests do not attest a production browser.

## Review and stop conditions

Apply [OWASP threat modeling](https://cheatsheetseries.owasp.org/cheatsheets/Threat_Modeling_Cheat_Sheet.html), [extension safeguards](https://cheatsheetseries.owasp.org/cheatsheets/Browser_Extension_Vulnerabilities_Cheat_Sheet.html) and [ANSSI DevSecOps guidance](https://messervices.cyber.gouv.fr/documents-guides/anssi_essentiels_devsecops_v1.0.pdf) on privilege mapping, dependency review, automated isolation tests and release integrity. These references confer no certification.

Record the revision or diff, environment, independent reviewer, severity, reproduction, observed result, fix, regression test, follow-up review and remaining gaps. Classify missing authorization under [CWE-862](https://cwe.mitre.org/data/definitions/862.html), sensitive logging under [CWE-532](https://cwe.mitre.org/data/definitions/532.html) within [CWE-200](https://cwe.mitre.org/data/definitions/200.html), and unchecked code downloads under [CWE-494](https://cwe.mitre.org/data/definitions/494.html).

Keep untrusted browsing disabled while any critical boundary lacks evidence. A skipped probe leaves isolation unverified. Block release on unresolved high or critical findings, privacy leaks, failed recovery or continuity failures. Review the [sole-maintainer continuity risk](components.md#maintenance-coverage), check dependency advisories and measure latency and peak memory on representative workloads before widening access. [Report findings privately](../SECURITY.md).
