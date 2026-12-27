# Security policy

[Report a vulnerability privately on GitHub](https://github.com/duggytuxy/webwarden/security/advisories/new).
Keep details out of public issues, pull requests, comments and workflow logs.

## Supported versions

WEBwarden `0.0.1` is a pre-alpha source release of a local security lab.
There is no supported browser, WEBwarden installer or stable release branch. Please report concerns about the current
repository, including its workflows, tooling, bundled extension and release process.

Review the [threat model](docs/threat-model.md) before running the lab. Keep
the checkout private and use an ordinary, unprivileged account. The test tools
handle fixed synthetic inputs only. Never use the probe to open untrusted
pages or run arbitrary programs. A failed isolation check stops the lab.
Run the [native HTTPS service](docs/native-network.md) and Chromium
comparison only through the isolated launcher. Keep the network service
restricted to synthetic loopback traffic. Run the [renderer integration](docs/renderer-dispatch.md)
with nested namespaces. Reject a changed runtime inventory. Never give the
worker the receiver socket, TLS credentials or authority to choose a URL. Review the separate native
lockfile and TLS provider before changing any dependency. Run [early connection checks](docs/early-cancellation.md) only within the private
network namespace. Local test cancellation cannot recall transmitted data.
Never install a fixture certificate, extension preference
or test profile into a personal environment. Do not disable Chromium security
checks to make a run pass.

The [NETwarden package](docs/netwarden.md) is verified offline during staging.
Changes to the upstream manifest, permissions, signer or extension ID require
review. For a vulnerability in the extension itself, use [NETwarden’s private
reporting channel](https://github.com/duggytuxy/netwarden/security/advisories/new).

## What to include

- Identify the affected commit, file or workflow and any relevant environment.
- Describe the expected behavior, what happened and who could be affected.
- Include minimal reproduction steps using synthetic data on systems you own
  or have permission to test.

Keep credentials, private keys, cookies, browsing history and personal data out
of the report. If a credential was exposed, revoke it and report where it
appeared without repeating its value.

Use the private advisory to coordinate validation, fixes and disclosure with
[the sole maintainer](docs/components.md#maintenance-coverage). If the form is unavailable, ask for a private reporting
channel in a [blank issue](https://github.com/duggytuxy/webwarden/issues/new)
without describing the vulnerability.
