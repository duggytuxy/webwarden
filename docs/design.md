# Filtering inside the browser

[WEBwarden](../README.md) 0.0.1 tests the first part of the engine design. The [Rust broker](../src/lib.rs) makes decisions in memory. It has no filesystem or network interface. The [native network service](native-network.md) owns a broker. It checks each request and redirect before it opens a new connection to a controlled HTTPS listener.

## WardenCore security architecture

The browser owns the authority to change policy. Web content must never receive it. The [threat model](threat-model.md) assigns each trust boundary to an owner. The [component inventory](components.md) separates present dependencies from candidate libraries.

```text
Target architecture
  Trusted UI and browser broker  <-----  signed updater
     |       |                |
     |       |                +------  extension host with revocable access
     |       +-----------------------  partitioned storage
     +-------------------------------  network service and policy enforcement
     ^
     | authenticated, scoped operations
  Isolated site renderers  ---------->  isolated media and graphics services
```

Renderers must request privileged operations through brokered channels. They cannot choose the principal associated with a channel. The network service must verify the live frame and document at dispatch and repeat the check on redirects. A renderer crash revokes its channels. The [renderer lab](renderer-comparison.md) exercises a small part of this design. Two isolated Rust processes return fixed raster tiles over separate local channels. Each channel has one trusted binding for a synthetic frame and a top-level document. It cannot grant permissions, open files on behalf of content or choose an origin. Full browser services and a production IPC protocol remain design work.

## Rules enforced by the local model

| Event | Decision or transition |
| --- | --- |
| Commit a document | Issue an opaque handle bound to a live tab. Retire the previous handle, even on reload. |
| Choose an active level | Use the first match in tab, site, container and profile order. The profile defaults to Balanced. The panel shows both the effective level and its source. |
| Pause | Only a tab or site may pause optional filtering. A tab override survives only in the same live tab, exact origin, mode and container. A site override is shared by that exact origin in one mode and container. Close before reusing a tab number. |
| Show a warning | Commit a local warning document only. Override decisions cannot authorize its network requests. |
| Evaluate | Reject a stale or foreign handle. Hold requests until the first accepted revision. A manual block outranks a pause. A pause can allow a listed tracker. |
| Install a candidate | Validate a complete fixture outside the lock. Check freshness and publish under one write lock. Leave the last accepted snapshot intact on error. |
| Read | Copy the active revision, rule bit and pause under one read lock. A reader never combines parts from two revisions. A poisoned lock stops processing. |

The [dispatch API](../src/network.rs) accepts a document handle and a typed destination. The caller cannot supply a previous approval. The synchronous reference driver waits for each result. The [live driver](../native/src/scene.rs) accepts requests on private channels and delegates authorized work to [bounded network jobs](../src/network/live.rs). The controller holds the only authority to change policy. It revokes affected jobs before publishing a change. No policy lock spans I/O. Handles stay inside the service. They do not authenticate IPC senders.

The [local lab](lab.md) compares the older Python replay with a Rust transport on separate runs of the same policy cycle. The latter handles only four fixed hosts. The [renderer integration](renderer-dispatch.md) connects fixed raster workers to this transport. Each worker requests a known set of resources. It receives a grant mask only after all results have been checked. Navigation or closure interrupts the old document's requests, including embedded frames. A policy replacement interrupts all jobs. A failed candidate leaves them alone. A production service still needs a general event loop, independent frame lifetimes and authenticated callers for arbitrary content.

The [live transport](early-cancellation.md) registers the socket before the first nonblocking connection attempt. Revocation interrupts the readiness wait and stops further admissions. One short operation that already passed the check may finish before revocation returns. Cancelling a response cannot erase a request that has already left the client.

See the [local controls and precedence checks](scoped-settings.md). There is one synthetic profile per mode. Both modes use one test policy. There are no cookies, caches, sessions, profile databases or extension permissions in this model.

## NETwarden as an extension

The [offline build](netwarden.md) includes the upstream NETwarden CRX and a preinstall policy. The proposed engine must support the Manifest V3 APIs it uses. The browser owns network enforcement and extension isolation. NETwarden supplies filtering rules through those APIs. It must remain removable and receive no privileged component access. An update must preserve the user's profile settings and any prior decision to remove it.

## One decision for each request

Consider a page that loads a video from one host and sends analytics to another. While the player is running, the user allows a third site and a list refresh starts.

1. The browser identifies the top-level site and the browsing context. The page cannot supply its own exception or choose a private profile.
2. WardenCore takes a reference to one complete policy snapshot. It includes manual blocks, exceptions and the current list revision.
3. Before network dispatch, the engine evaluates the destination and request type. Every redirect needs a new decision. An allowed player cannot pass its permission to an unrelated destination.
4. The browser can show the matched rule and source locally. Diagnostic counters should avoid retaining full addresses or request bodies.

The live lab validates a candidate separately. If validation fails, active work continues under the previous policy. For an accepted update the service revokes all outstanding jobs before publication, including allowed media. A production player will need tests for uninterrupted delivery of resources that remain authorized. The current lab does not guarantee playback continuity.

## What to test first

| Boundary | Failure to detect | Evidence to collect |
| --- | --- | --- |
| Network dispatch | A blocked request reaches a controlled host during an update. | Server-side counts and request sequence numbers, alongside the local decisions. |
| Legitimate traffic | An allowed video segment stalls or fails. | Completion counts and latency percentiles compared with the same replay without updates. |
| Site permissions | A redirect, frame or different profile inherits an unrelated exception. | Expected and observed decisions per site, frame and profile. |
| List import | Invalid, oversized or interrupted input replaces a working policy. | Active revision before and after each failed import, plus peak memory. |
| Diagnostics | Private activity survives closing the session or leaves the device. | Storage differences and outbound destinations using synthetic sites. |

## Open questions

- Which browser facilities need explicit handling beyond ordinary HTTP requests, including WebSockets, service workers and speculative loads?
- What limits keep the old and new snapshots within a realistic memory budget on small devices?
- How long can the browser hold protected traffic at startup, and how should the UI explain a missing verified snapshot?

A native implementation also needs a sandbox, an origin model and a secure update path. These require separate design reviews before tests with untrusted websites. The extension remains a separate project with its own [security policy](https://github.com/duggytuxy/netwarden/security/policy).

[Propose a test case](https://github.com/duggytuxy/webwarden/issues/new?template=proposal.yml) · [Back to WEBwarden](../README.md)
