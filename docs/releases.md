# Signed releases

[WEBwarden 0.0.1](0.0.1.md) is the first source pre-release of the WardenCore lab. The initial `0.0.0` baseline was never released. There is no browser installer.

The four maintainer assets are `webwarden-0.0.1-source.tar.gz`, `webwarden-0.0.1.source`, `SHA256SUMS` and `SHA256SUMS.asc`. The archive contains the tracked tree, including the signed NETwarden fixture. GitHub's automatic archives are outside the signed manifest. The verifier needs a Git clone with the signed tag and history, which the tar archive alone cannot provide.

## Trust the signing key

The [WEBwarden public key](../keys/webwarden-signing.asc) signs annotated Git tags and detached signatures over SHA-256 manifests. Compare its full fingerprint with a trusted copy obtained independently before running tools from a checkout.

```text
A4BD B7E9 0734 2B88 86AE  7768 AED0 BCD4 DD90 1701
```

Use Git, GnuPG 2.4 and Python 3.11 or later on Linux. Keep private keys off CI runners. A verified GitHub commit by itself does not authenticate a downloaded package.

## Verify a release

Start in a trusted, clean checkout. Fetch the expected tag, inspect its signature with Git using a trusted keyring and compare the signer and revision with the release announcement. Inspect changes to the verifier and public key before using a new revision. Replace the example tag with the exact version you expect.

```sh
tag=v0.0.1
git fetch origin "refs/tags/$tag:refs/tags/$tag"
git verify-tag --raw "$tag"
```

After checking the fingerprint and the source revision, check out the tag. Put the complete set of maintainer assets, including the `.source` file, `SHA256SUMS` and `SHA256SUMS.asc`, in a private directory named `dist`. Keep GitHub's automatic source archives separate.

```sh
git switch --detach "refs/tags/$tag"
python3 -I tools/release.py tag "$tag"
python3 -I tools/release.py verify dist
```

Stop if either command fails. The verifier checks the signed tag name and target, matches the source record to the checkout, and compares every file against the signed manifest. It uses a temporary keyring. Check for key revocations through the [security policy](../SECURITY.md) before relying on an old checkout. A signature identifies the signer. Reproducing the build requires a separate check.

## Prepare a release as a maintainer

1. Follow [Semantic Versioning](https://semver.org/). Use three decimal components in [VERSION](../VERSION) and the tag form `vMAJOR.MINOR.PATCH`. During initial development, increment the minor version for new capabilities or incompatible changes and the patch version for compatible fixes. Document breaking changes explicitly.
2. Update the README, security policy, documentation and release notes in a signed pull request. Review code and dependency changes, run the tests and merge through the required checks.
3. Start from the reviewed commit at the tip of `origin/main` in a clean checkout. Use a private, exclusive staging directory. Review the build outputs before placing them there. Name assets `webwarden-<version>-<platform>.<format>` or `webwarden-<version>.<format>`. Reserve the `.source` suffix for the verifier. Keep the directory unchanged during signing and verification.
4. Sign locally using the dedicated key. The following commands assume the reviewed local Git signing program also supports detached signatures. Standard GnuPG works with an unlocked signing key.

```sh
set -eu
git fetch origin main
test "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)"
test -z "$(git status --porcelain)"
python3 -I tools/check.py
tag="v$(cat VERSION)"
key=A4BDB7E907342B8886AE7768AED0BCD4DD901701
git tag -s -u "$key" -m "WEBwarden $tag" "$tag"
python3 -I tools/release.py prepare dist
signer=$(git config --local --get gpg.openpgp.program || printf gpg)
(cd dist && "$signer" --local-user "$key" --armor --detach-sign SHA256SUMS)
python3 -I tools/release.py verify dist
```

5. Check the exact tag and manifest **before pushing**. Tag updates and deletions are restricted. Push only the reviewed tag with `git push origin "refs/tags/$tag"`. Wait for both CI jobs to pass. The tag job detects invalid signatures after push. It cannot stop an administrator from creating an invalid tag.
6. Create a draft release using the existing tag. Attach every verified asset and the release metadata, download the draft assets to a fresh directory and verify them again. Publish only after review. Published releases are immutable. If a correction is necessary, issue a new version.

If the signing key is compromised, stop publication, coordinate disclosure through the private reporting channel, revoke the key and communicate the replacement fingerprint independently.
