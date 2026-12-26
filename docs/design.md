# Filtering inside the browser

[WEBwarden](../README.md) is in the design phase. The first milestone is a local experiment that can fail in a measurable way. No browser process, rendering engine or network interceptor ships in this revision.

## NETwarden as an extension

The [offline build](netwarden.md) includes the upstream NETwarden CRX and a preinstall policy. The proposed engine must support the Manifest V3 APIs it uses. The browser owns network enforcement and extension isolation. NETwarden supplies filtering rules through those APIs. It must remain removable and receive no privileged component access. An update must preserve the user's profile settings and any prior decision to remove it.

## One decision for each request

Consider a page that loads a video from one host and sends analytics to another. While the player is running, the user allows a third site and a list refresh starts.

1. The browser identifies the top-level site and the browsing context. The page cannot supply its own exception or choose a private profile.
2. WardenCore takes a reference to one complete policy snapshot. It includes manual blocks, exceptions and the current list revision.
3. Before network dispatch, the engine evaluates the destination and request type. Every redirect needs a new decision. An allowed player cannot pass its permission to an unrelated destination.
4. The browser can show the matched rule and source locally. Diagnostic counters should avoid retaining full addresses or request bodies.

The proposed update path builds a candidate snapshot separately, validates it and swaps it into service in one operation. Requests already under evaluation finish with their original snapshot. A failed refresh leaves the previous snapshot in place. Readers release the old snapshot when they finish.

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
- Which policy should apply before the first valid snapshot is available on a fresh install?

A native implementation also needs a sandbox, an origin model and a secure update path. These require separate design reviews before tests with untrusted websites. The extension remains a separate project with its own [security policy](https://github.com/duggytuxy/netwarden/security/policy).

[Propose a test case](https://github.com/duggytuxy/webwarden/issues/new?template=proposal.yml) · [Back to WEBwarden](../README.md)
