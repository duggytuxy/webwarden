<picture>
  <source media="(prefers-color-scheme: dark)" srcset="branding/orbit/banner-dark.png">
  <img src="branding/orbit/banner-light.png" alt="WEBwarden, a cat in orbit. Your browser. Your rules. Your sovereignty." width="100%">
</picture>

# WEBwarden

[![Plumber Score](https://score.getplumber.io/github.com/duggytuxy/webwarden.svg)](https://score.getplumber.io/github.com/duggytuxy/webwarden)
[![CI on main](https://github.com/duggytuxy/webwarden/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/duggytuxy/webwarden/actions/workflows/ci.yml?query=branch%3Amain)
[![Project version](https://img.shields.io/badge/version-0.0.1-08795b)](VERSION)
[![License](https://img.shields.io/badge/license-MIT-12665c)](LICENSE)
[![Release signing](https://img.shields.io/badge/signing-OpenPGP-143e48)](docs/releases.md)

**WEBwarden** is an open-source browser project building a new engine, **WardenCore**, with [NETwarden](docs/netwarden.md) bundled as a regular browser extension. The first question is practical. Can a browser keep blocking trackers while its rules change, without interrupting a video or forgetting a site you allowed?

[NETwarden](docs/netwarden.md) · [Platforms](#planned-platforms) · [Design](docs/design.md) · [Roadmap](#roadmap) · [Contribute](CONTRIBUTING.md) · [Security](SECURITY.md) · [Release verification](docs/releases.md)

> [!NOTE]
> **Pre-alpha · 0.0.1 · WardenCore security lab**
>
> WEBwarden and WardenCore are working names. The [local lab](docs/lab.md) connects [isolated renderers to a cancellable network service](docs/renderer-dispatch.md) and [compares native HTTPS filtering](docs/native-network.md) with the signed NETwarden extension in Chromium. The [native desktop window](docs/connected-window.md) displays scenes rendered by WardenCore after local HTTPS checks. It runs on Linux and Windows 11 without a host browser and cannot open public sites. There is no browser build to install yet. For protection in your current browser, [get NETwarden](https://netwarden.eu/).

[Release notes](docs/0.0.1.md) · [Reproduce the 0.0.1 checks](docs/verification.md) · [Threat model](docs/threat-model.md) · [Windows renderer lab](docs/windows-renderer.md)

## How the pieces fit together

| Component | Role | Status |
| --- | --- | --- |
| **WEBwarden** | Let you inspect a blocked request, understand the decision and adjust protection for a site. | Browser design |
| **WardenCore** | Host the extension APIs and enforce one consistent policy before a network request leaves the browser. | Rust policy model, fixed raster workers and local HTTPS service |
| **[NETwarden](https://github.com/duggytuxy/netwarden)** | Supply local filtering, site exceptions and protection controls as a removable extension. | [Signed 0.2.14 package](docs/netwarden.md) included. Runtime pending |

## Planned platforms

| Platform | Initial package targets | Availability |
| --- | --- | --- |
| **Windows 11 25H2 and later** | `.exe` installer and `.msi` for managed deployment | First wave |
| **Linux** | `.deb` and `.rpm` | First wave |
| **macOS** | Format to be confirmed | No earlier than April 2027 |

These are development targets. Supported distributions and architectures will be listed once installation, updates and removal have been tested.

## WEBwarden Professional

A planned edition for businesses and public services will offer **volume licensing** and **custom enterprise extension development**. Teams could preview a policy before rollout, limit sensitive transfers to approved services and deploy signed internal extensions.

The MIT browser will remain independent of enrollment. A dedicated relay outside GitHub will handle license management separately from browsing. Optional features will load on demand, with startup, memory and latency checks before rollout.

[Explore the Professional roadmap](docs/professional.md)

## What should happen when you browse?

Imagine watching a live stream when a filter update arrives. The next video segment should load, the next blocked tracker should stay blocked, and the player should keep its place. These are the first behaviors the prototype needs to demonstrate.

| Goal | How we plan to check it |
| --- | --- |
| **Continuous filtering** | Count requests received by a test server before, during and after a rule change. Repeat with a rejected update. |
| **Predictable exceptions** | Pause filtering for one site. Check that another tab on a different site keeps its protection. |
| **Private decisions** | Inspect outgoing traffic and storage to see whether a rule match discloses a visited URL. |
| **Responsive browsing** | Compare request latency, frame times and peak memory against the same workload without filtering. |

[Security architecture](docs/design.md) · [Threat model](docs/threat-model.md) · [Component inventory](docs/components.md) · [Run the lab](docs/lab.md)

## Roadmap

- [x] **Project setup** · Establish the license, contribution process, automated checks and release signing.
- [x] **Bundled extension** · Authenticate NETwarden offline and stage the preinstall files.
- [x] **Local policy lab** · Check decisions and receipts across revisions with synthetic traffic and probe two Linux isolation boundaries.
- [x] **Linux rendering experiment** · Compose two synthetic sites, replace an interrupted worker and reject stale channels.
- [x] **Native HTTPS lab** · Authorize each connection and redirect in Rust, then check what reached the listener.
- [x] **In-flight cancellation lab** · Interrupt active connections on navigation, close or renderer exit. Verify that a sibling tab still renders.
- [x] **[Early cancellation lab](docs/early-cancellation.md)** · Interrupt a pending TCP connection and check for HTTP bytes when a request is cancelled just before transmission.
- [x] **[Local control panel](docs/scoped-settings.md)** · Apply NETwarden levels to synthetic tabs, sites and containers. Check controlled TLS identities and three warning pages.
- [x] **[Native window lab](docs/connected-window.md)** · Follow one decision from the Qt window through Rust, TLS 1.3 and the test receiver to a checked scene. Compare Linux with Windows 11 25H2.
- [x] **[Windows renderer lab](docs/windows-renderer.md)** · Check isolated workers, file and network access, stale messages and recovery in AppContainers.
- [ ] **Browser isolation** · Verify arbitrary content, nested frames, network dispatch and crash recovery on each platform.
- [ ] **Extension host** · Load the signed package in a regular profile and preserve the user’s choice to disable or remove it.
- [x] **Resource filtering comparison** · Compare fixed HTTPS fetches with the signed extension in a temporary Chromium profile.
- [ ] **[Work accounts](https://github.com/duggytuxy/webwarden/issues/18)** · Authenticate each user and keep their profiles, data and protection settings separate.
- [ ] **[Named containers](https://github.com/duggytuxy/webwarden/issues/23)** · Rename a container from either tab layout without changing the user or session.
- [ ] **[Tab and site protection](https://github.com/duggytuxy/webwarden/issues/24)** · Show which NETwarden setting applies and distinguish a temporary override from a saved site choice.
- [ ] **[Site security](https://github.com/duggytuxy/webwarden/issues/26)** · Inspect real connection evidence and warn before unsafe navigation or disclosure.
- [ ] **[Desktop qualification](https://github.com/duggytuxy/webwarden/issues/27)** · Review the [native window](docs/connected-window.md) separately from the [HTML interface tests](docs/desktop-lab.md) on GNOME, KWin, i3, LXDE, Xfce, COSMIC and a Windows 11 25H2 VM. See the [Windows TLS results](docs/windows-network.md) for the native network service. Verify standard user sessions, accessibility, renderer isolation and packages.
- [ ] **[DNS settings](https://github.com/duggytuxy/webwarden/issues/25)** · Start with system DNS and let the user choose a compatible resolver for DoH, DoT or DoQ.
- [ ] **Engine integration** · Exercise redirects, subresources, site exceptions and rule updates under load.
- [ ] **Browser preview** · Demonstrate the controls and publish compatibility, privacy and performance results before inviting users to test.

## Contribute

A useful first contribution is a small browsing scenario with an expected outcome. For example, describe which requests a video player needs and which should be blocked. Use synthetic data and leave personal browsing details out of public reports.

[Propose a design](https://github.com/duggytuxy/webwarden/issues/new?template=proposal.yml) · [Report a bug](https://github.com/duggytuxy/webwarden/issues/new?template=bug_report.yml) · [Report a vulnerability privately](https://github.com/duggytuxy/webwarden/security/advisories/new)

To check the repository, use Git, Python 3.11 or later and GnuPG 2.4 on Linux.

```sh
git clone https://github.com/duggytuxy/webwarden.git
cd webwarden
python3 -I tools/check.py
python3 -I tools/netwarden.py
```

These commands cover the project files, artwork, public keys, extension package and offline Python tests. Run the [Rust and HTTPS checks](docs/lab.md) separately. The second command prepares `build/extensions/netwarden/` without touching your browser profile. Read the [contribution guide](CONTRIBUTING.md) and [code of conduct](CODE_OF_CONDUCT.md) before opening a pull request.

## Release integrity

[VERSION](VERSION) follows `MAJOR.MINOR.PATCH`. The maintainer signs the annotated Git tag and a SHA-256 manifest covering the maintainer archive and its source revision.

[Verify a release](docs/releases.md) · [Public signing key](keys/webwarden-signing.asc) · [Security policy](SECURITY.md)

## Project

Maintained by [Laurent Minne](https://github.com/duggytuxy) · [Responsibilities](docs/components.md#maintenance-coverage) · [Orbit artwork](branding/README.md) · [MIT License](LICENSE)
