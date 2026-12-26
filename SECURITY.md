# Security policy

[Report a vulnerability privately on GitHub](https://github.com/duggytuxy/webwarden/security/advisories/new).
Keep details out of public issues, pull requests, comments and workflow logs.

## Supported versions

WEBwarden is in planning at `0.0.0`. There are no released browsers, binaries
or supported release branches. Please report concerns about the current
repository, including its workflows, tooling, bundled extension and release process.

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
the maintainers. If the form is unavailable, ask for a private reporting
channel in a [blank issue](https://github.com/duggytuxy/webwarden/issues/new)
without describing the vulnerability.
