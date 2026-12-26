<picture>
  <source media="(prefers-color-scheme: dark)" srcset="branding/orbit/banner-dark.png">
  <img src="branding/orbit/banner-light.png" alt="WEBwarden, a cat in orbit. Your browser. Your rules. Your sovereignty." width="100%">
</picture>

# WEBwarden

[![CI on main](https://github.com/duggytuxy/webwarden/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/duggytuxy/webwarden/actions/workflows/ci.yml?query=branch%3Amain)
[![Project version](https://img.shields.io/badge/version-0.0.0-08795b)](VERSION)
[![License](https://img.shields.io/badge/license-MIT-12665c)](LICENSE)
[![Release signing](https://img.shields.io/badge/signing-OpenPGP-143e48)](docs/releases.md)

**WEBwarden** is an open-source browser project exploring how to build [NETwarden](https://github.com/duggytuxy/netwarden) filtering into a new browser engine, **WardenCore**. The first question is practical. Can a browser keep blocking trackers while its rules change, without interrupting a video or forgetting a site you allowed?

[Design](docs/design.md) · [Roadmap](#roadmap) · [Contribute](CONTRIBUTING.md) · [Security](SECURITY.md) · [Release verification](docs/releases.md)

> [!NOTE]
> **Pre-alpha · 0.0.0**
>
> WEBwarden and WardenCore are working names. This repository contains the design and release tools. There is no browser build to install yet. For protection in your current browser, [get NETwarden](https://netwarden.eu/).

## How the pieces fit together

| Component | Role | Status |
| --- | --- | --- |
| **WEBwarden** | Let you inspect a blocked request, understand the decision and adjust protection for a site. | Browser design |
| **WardenCore** | Evaluate each request against a consistent set of rules before it leaves the browser. | Proposed engine |
| **[NETwarden](https://github.com/duggytuxy/netwarden)** | Provide the filtering model, site exceptions and real-world cases for comparison. | Available separately as a browser extension |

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
```

The checks cover the project files, artwork, public key and release tools. Read the [contribution guide](CONTRIBUTING.md) and [code of conduct](CODE_OF_CONDUCT.md) before opening a pull request.

## Release integrity

[VERSION](VERSION) follows `MAJOR.MINOR.PATCH`. For each future release, maintainers will sign the annotated Git tag and a SHA-256 manifest covering the release files and their source revision.

[Verify a release](docs/releases.md) · [Public signing key](keys/webwarden-signing.asc) · [Security policy](SECURITY.md)

## Project

Created by [Laurent Minne](https://github.com/duggytuxy) · [Orbit artwork](branding/README.md) · [MIT License](LICENSE)
