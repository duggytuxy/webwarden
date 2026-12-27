# Scoped protection in the local WEBwarden 0.0.1 lab

The [control panel](../ui/app.js) sends one instruction to the [Rust controller](../src/controls.rs) and waits for an authoritative, ordered snapshot. The [network service](../src/network.rs) resolves the settings of the current live document. An active tab displays the winning level and its source. Its site selector also shows the underlying choice when a tab override wins.

The [standalone window](connected-window.md) and the HTML harness share the Rust panel and policy model. The window uses the native service with authenticated loopback media. The HTML harness retains its independent certificate display fixture and offline controls process.

## Try the HTML harness locally

Run [the lab](lab.md) in a private Linux checkout first. The optional interface uses the Fedora Chromium path, a sandboxed disposable profile, Node.js 24 and an existing Playwright 1.62.1 installation on the module search path. Do not fetch browser binaries. From the project root, run the following commands as an ordinary user.

```sh
python3 -I ui/build.py
node ui/security.test.cjs
node ui/test.cjs
node ui/bridge.cjs
```

The last command needs a graphical desktop. Opening the generated HTML by itself cannot start the engine. A top-level reload or closing the window ends the session. No preferences are saved to disk. Renaming a container changes its display label only. DNS choices are fictional. Never use this harness to visit external pages.

1. Select the mail tab, open the container menu and choose Enhanced. The agenda tab shares this container. The journal tab uses another one.
2. On the agenda tab, open NETwarden and pause **This site**. Reopen that site in the same container. Choose Essential for **This tab** to override the inherited pause. Clear the override to see the site choice again.
3. Reopen the agenda in a different container. Verify that the site pause did not follow. Try two isolated containers with matching names.
4. Inspect the icon next to an example address. Open the address picker and try a suspicious site, a blocked site and a forbidden transfer. Inspect the rule and certificate, then return to the last ordinary page or Home.

## Scope and evidence

| Setting | Boundary and lifetime |
| --- | --- |
| Tab | Highest optional preference. Bound to a live tab, exact synthetic origin, mode and container. A same-origin document replacement keeps the setting and invalidates the old document handle. |
| Site | Shared only by the same origin in one mode and container. It survives tab closure in a regular named container for this session. |
| Container | Applies to remaining sites in that mode. The last tab leaving a disposable container erases its record. |
| Profile | Defaults to Balanced. Regular and private modes have separate preferences. The last private tab leaving private mode clears that profile. Only the regular session is exposed in the UI. |

A reset resumes inheritance. Only site and tab can pause. Manual blocks, warning denials, invalid handles and missing rules cannot be waived. Each active level applies the same two network rules in this workload. Four probes model media, tracker, beacon and a manual block. Three are denied when active and one when paused. The two example slots illustrate the cosmetic levels. Essential hides neither, Balanced hides one and Enhanced hides both. These counts describe the current sample, not cumulative traffic.

The broker allows 1,024 concurrent tabs and 256 configured containers per mode. The UI limits each session to 12 concurrent tabs and 64 history entries per tab. Unavailable identities fail closed. Concurrent activity has the existing eight-job limit. A scope change revokes affected jobs, including uncollected results, before publishing a different effective level. Overrides with unchanged effective levels preserve their work. Previously transmitted bytes cannot be recalled.

## Trust boundaries and independent review

- The [bridge](../ui/bridge.cjs) trusts an exact local top-level document in a private checkout. A generation token, a monotonic counter, one outstanding operation, a 64-byte command limit, a 384-byte reply limit and a timeout constrain the pipe. A stale response, lost channel or invalid command cannot result in an automatic retry. The process accepts no URLs, labels, policy snapshots or file paths. UI scripts and styles have content hashes. The temporary browser context is offline. This is a lab harness, not a production IPC boundary for untrusted scripts.
- The [TLS fixture](../ui/tls_fixture.py) verifies eight one-day, exact-name certificates and TLS 1.3 handshakes over anonymous Unix socket pairs. It creates a private test authority without changing system trust. Only allowlisted public fields reach the matching page. Identity evidence comes from this separate fixture at launch. It does not measure a website connection. Missing or expired evidence cannot produce a green indicator.
- Three fixed addresses map to browser-owned warning documents. No blocked page is rendered. The warning takes priority over a verified certificate. There is no bypass in the lab. These cases demonstrate presentation and enforcement with synthetic decisions. They do not constitute a reputation service, content scanner or implemented DLP engine.
- Four specialists cross-reviewed authorization, concurrent revocation, UI and cyberdefense. High-impact risks reviewed include cross-context authorization (CWE-863), a stale grant (CWE-367), UI misrepresentation (CWE-451) and certificate errors (CWE-295 and CWE-297). The review identified inconsistent reply combinations and overbroad certificate forwarding as hardening opportunities. The final implementation rejects contradictory replies and limits certificate metadata to six fields. A malformed response removes controls and displays an error. A missing proof leaves identity unverified.
- Applied [OWASP ASVS 5.0.0 V8](https://raw.githubusercontent.com/OWASP/ASVS/v5.0.0/5.0/en/0x17-V8-Authorization.md) 8.3.1 and 8.3.2 and [V12](https://raw.githubusercontent.com/OWASP/ASVS/v5.0.0/5.0/en/0x21-V12-Secure-Communication.md) 12.1.1, 12.3.2 and 12.3.4 by analogy. Also reviewed [RFC 9525](https://www.rfc-editor.org/rfc/rfc9525.html), [WCAG 2.2 use of color](https://www.w3.org/WAI/WCAG22/Understanding/use-of-color.html), [ANSSI DevSecOps v1.0, February 2024](https://messervices.cyber.gouv.fr/documents-guides/anssi_essentiels_devsecops_v1.0.pdf), [ANSSI secure Rust](https://anssi-fr.github.io/rust-guide/) and the [Rust reference](https://doc.rust-lang.org/reference/unsafety.html). No certification is implied.

## Local verification on 26 December 2026

The base is `034ddd221bc9228d33be81ea14a90f6b88fa68f41ecb9345247daa16720d4a2a`. SHA-256 of the full binary Git diff against that base excluding this file is `c2490335c464e727fa86435349ecb76676b5230dc10d649c89763343c2b523df`. The independently reviewed 31-file implementation delta against the preceding local tree has SHA-256 `9390a4bdced0edea8e0a188355ed862baf433b75656342274d80200815883ca3`. These are local changes, separate from the public roadmap for managed profiles.

| Check | Result and boundary |
| --- | --- |
| Fedora 45 x86_64 | 80 Python checks, 59 root and six native Rust tests in each of debug and release, formatting and Clippy with warnings denied. No new Rust dependencies. |
| Session integrity | An independent shadow model matched 100,000 commands. The controller refused 528 malformed sessions and 30 prohibited warning edits. The UI accepted 1,548 coherent states and rejected 29,412 deliberately inconsistent cases. These additional review exercises were run outside the maintained suite. |
| Network | A separate [21-step scenario](../native/src/controls.rs) used the same panel and the actual isolated Rust TLS transport. The receiver observed 25 exact HTTPS requests out of 71 decisions. All three warnings produced zero exchanges. The interactive UI uses an in-memory transport. |
| Continuity | Five repeated runs retained the earlier 528 decisions, 180 HTTPS deliveries, 348 withheld decisions, 11 boundary exchanges, two rejected certificates, seven observed cancellations, two stale refusals and recovery. Each Chromium reference retained 68 of 72 matches and the [four expected differences](renderer-comparison.md) between a host pause and a tab pause. The pinned NETwarden 0.2.14 extension runs in this separate comparator only. |
| Interface | Chromium 159.0.8154.112 passed 168 view checks and 14 failure sessions. Another 36 warning page layouts covered 320, 720 and 1,280 CSS pixels and four emulated pixel densities. Forced colors, stale generations, focus and expired proofs were exercised. |
| KWin | KWin 6.8.4 with a virtual Wayland output, sandboxed Chromium, software rendering and isolated D-Bus passed 12 certificate inspections, three warnings, both layouts and a scoped pause. No external traffic or surviving browser or control process was observed. This does not qualify a full desktop. |

An initial hash map slowed the modeled lookup. A bounded ordered tab map restored performance. Across 12 alternating pairs of optimized runs, median batch-average p50 for one, ten and fifty tabs changed from 18.79, 19.51 and 18.85 ns to 15.59, 16.12 and 16.59 ns. With periodic updates, median p95 changed from 19.55, 20.36 and 19.71 ns to 16.48, 16.94 and 17.35 ns. Median process peak RSS was 2,290 and 2,306 KiB respectively. The separate TLS fixture took a median 119 ms over ten launches, once per panel launch. The five native runs including TLS setup took 3.75 to 3.83 seconds with launcher peak RSS of 22,400 to 22,480 KiB. These are synthetic timings, not browser frame times.

## Dependencies and remaining limits

Both Cargo lockfiles are unchanged. The review matched all 28 registry entries against cached metadata, 15 Linux archives against lock checksums and 19 applicable RustSec advisory ranges against the locked versions. The other 13 platform archives were not locally built. The existing native stack retains libc, ring with native code and rustls build scripts. No project unsafe Rust, procedural macros or new FFI were introduced. The review included the [rustls-webpki fix](https://rustsec.org/advisories/RUSTSEC-2026-0382.html) in 0.103.16, locked at 0.103.17, and the [Playwright installer fix](https://github.com/advisories/GHSA-7mvr-c777-76hp) in 1.55.1, tested at 1.62.1. No browser installer ran.

The host maintainer should verify distribution backports and repeat tests after patching. The [22 December OpenSSL advisory](https://openssl-library.org/news/secadv/20261222.txt) lists low-severity CVE-2026-95690, CVE-2026-121481 and CVE-2026-120664 relevant to the host Python SSL library 4.0.4, fixed upstream in 4.0.5. Node 24.24.0 reports 3.5.10, in the first and third ranges, fixed upstream in 3.5.11. The documented triggers were not exercised by these small, local TLS 1.3 identities. No DTLS, large external inputs or error-waiving verification callbacks were enabled. No complete toolchain certification or exhaustive vulnerability check is claimed.

Real extension hosting, saved profiles, managed service policies, arbitrary sites, real data transfers, assistive technology and packaged desktop compatibility remain open. Track [site evidence](https://github.com/duggytuxy/webwarden/issues/26) and [desktop qualification](https://github.com/duggytuxy/webwarden/issues/27) separately. Keep the prototype local.
