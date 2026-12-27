# Contributing to WEBwarden

Version [0.0.1](docs/0.0.1.md) is a pre-alpha WardenCore lab. Use synthetic data. Review
the [threat model](docs/threat-model.md) and [component inventory](docs/components.md)
before changing the policy, trust boundaries or dependencies.

Read the [code of conduct](CODE_OF_CONDUCT.md). For suspected vulnerabilities,
follow the [security policy](SECURITY.md) before sharing any details.

## Propose a change

Search [open issues](https://github.com/duggytuxy/webwarden/issues) for related
work. For a substantial change, describe the problem, who it affects and how to
test the proposed behavior. You can submit small fixes directly as pull requests.

## Submit a pull request

1. Fork the repository and create a branch from `main`. Keep the change focused.
2. Use English for source code, documentation and tests. Preserve the exact bytes
   of signatures, external evidence and test inputs that depend on them.
3. Add a regression test for a fix. Run `python3 -I tools/check.py` from the
   repository root. For engine changes, run the [full lab](docs/lab.md) and
   record any missing platform coverage.
4. [Sign every commit](https://docs.github.com/en/authentication/managing-commit-signature-verification/signing-commits)
   on every branch, including follow-up fixes. Use `git commit -S` and check that
   GitHub shows **Verified** for each commit.
5. Open a pull request against `main`. Link any related issue, explain the
   security and privacy impact, and include test results and known gaps.

Both `Verify browser` and `Verify workflow security` must pass before merge.
Squash merging is preferred. See the [release guide](docs/releases.md) for
versioning and signing requirements.

Submit only work you have the right to contribute under the
[MIT License](LICENSE).
