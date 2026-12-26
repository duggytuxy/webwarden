<picture>
  <source media="(prefers-color-scheme: dark)" srcset="branding/orbit/banner-dark.png">
  <img src="branding/orbit/banner-light.png" alt="WEBwarden, a cat in orbit. Your browser. Your rules. Your sovereignty." width="100%">
</picture>

# WEBwarden

[![Plumber Score](https://score.getplumber.io/github.com/duggytuxy/webwarden.svg)](https://score.getplumber.io/github.com/duggytuxy/webwarden)
[![CI on main](https://github.com/duggytuxy/webwarden/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/duggytuxy/webwarden/actions/workflows/ci.yml?query=branch%3Amain)
[![Project version](https://img.shields.io/badge/version-0.0.0-08795b)](VERSION)
[![License](https://img.shields.io/badge/license-MIT-12665c)](LICENSE)
[![Release signing](https://img.shields.io/badge/signing-OpenPGP-143e48)](docs/releases.md)

**WEBwarden** is an open-source browser project built around a proposed new engine, **WardenCore**, with [NETwarden](docs/netwarden.md) bundled as a regular browser extension. The first question is practical. Can a browser keep blocking trackers while its rules change, without interrupting a video or forgetting a site you allowed?

[NETwarden](docs/netwarden.md) · [Platforms](#planned-platforms) · [Design](docs/design.md) · [Roadmap](#roadmap) · [Contribute](CONTRIBUTING.md) · [Security](SECURITY.md) · [Release verification](docs/releases.md)

> [!NOTE]
> **Pre-alpha · 0.0.0**
>
> WEBwarden and WardenCore are working names. The offline build stages the signed NETwarden extension for the future installer. There is no browser build to install yet. For protection in your current browser, [get NETwarden](https://netwarden.eu/).

## How the pieces fit together

| Component | Role | Status |
| --- | --- | --- |
| **WEBwarden** | Let you inspect a blocked request, understand the decision and adjust protection for a site. | Browser design |
| **WardenCore** | Host the extension APIs and enforce one consistent policy before a network request leaves the browser. | Proposed engine |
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

[Explore the proposed request flow and trust boundaries](docs/design.md)

## Roadmap

- [x] **Project setup** · Establish the license, contribution process, automated checks and release signing.
- [x] **Bundled extension** · Authenticate NETwarden offline and stage the preinstall files.
- [ ] **Extension host** · Load the signed package in a regular profile and preserve the user’s choice to disable or remove it.
- [ ] **Filtering prototype** · Replay synthetic requests against a local test server and compare the results with NETwarden.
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

The checks cover the project files, artwork, public keys, extension package and release tools. The second command prepares `build/extensions/netwarden/` without touching your browser profile. Read the [contribution guide](CONTRIBUTING.md) and [code of conduct](CODE_OF_CONDUCT.md) before opening a pull request.

## Release integrity

[VERSION](VERSION) follows `MAJOR.MINOR.PATCH`. For each future release, maintainers will sign the annotated Git tag and a SHA-256 manifest covering the release files and their source revision.

[Verify a release](docs/releases.md) · [Public signing key](keys/webwarden-signing.asc) · [Security policy](SECURITY.md)

## Project

Created by [Laurent Minne](https://github.com/duggytuxy) · [Orbit artwork](branding/README.md) · [MIT License](LICENSE)
