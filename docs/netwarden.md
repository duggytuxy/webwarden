# NETwarden in WEBwarden

WEBwarden bundles [NETwarden 0.2.14](https://github.com/duggytuxy/netwarden/releases/tag/v0.2.14) as a regular Manifest V3 extension. The browser runtime is still in development. Staging the extension does not install it in a profile or filter traffic.

## Build the preinstall package

Use a private working tree with no concurrent writers. From the repository root, run `python3 -I tools/netwarden.py` with Python 3.11 or later and GnuPG 2.4. The build runs offline. It verifies the files in `bundled/netwarden/`, then writes the original CRX, its detached OpenPGP signature, the upstream public key, the [MIT notice](../bundled/netwarden/LICENSE) and `preinstall.json` into `build/extensions/netwarden/`. A repeat build accepts identical output and refuses conflicting files.

The build pins the SHA-256 digests and verifies the package signature in an isolated keyring against NETwarden fingerprint `D137DDFC74D367F3F4F2BBAF53620CB3A2E49B81`. It pins the complete manifest separately so changes to permissions require review. It checks the ID derived from the packaged developer key, the manifest, the service worker, the popup and the settings page. The standalone CRX has ID `cabfdgebfbmllpfkbnjebfggmgidngkp`, distinct from the Chrome Web Store listing. For updates, review the [upstream verification instructions](https://github.com/duggytuxy/netwarden/blob/v0.2.14/docs/verify-releases.md), permissions and signing identity before changing the pinned files and tests.

## Reference comparison

The [policy lab](lab.md) exercises the proposed browser semantics. The staged extension has its own behavior. In the pinned source, the policy defaults set protection to off and pauses cover a host and its subdomains. Fresh profiles in the [Chromium experiment](renderer-comparison.md) started with protection off. A pause applied to both tabs on the same host. Subdomain behavior still needs a live check. A pause in the Rust fixture affects a single live tab and exact top origin. Treat these differences as integration work. An offline package check cannot prove equivalence.

The [native comparison](native-network.md) checks the same six phases. WardenCore makes its own decisions and sends the allowed HTTPS requests. NETwarden runs in the separate Chromium profile. The two processes share no profile settings, credentials or runtime extension privileges.

Use a disposable regular profile, controlled hostnames under `.test`, local certificate trust and no external network access for the comparison. Verify the runtime ID and version before testing. Record the initial state, enable protection explicitly and use a local list. Check same-origin tabs, a sibling host, a second site and manual blocks. The list parser excludes literal loopback addresses. Keep the system trust store and personal profiles untouched.

## Runtime requirements

`preinstall.json` describes the policy for a future WEBwarden installer. It must validate the CRX3 signature, ID and version before installing the extension by default in a new regular profile. Users must be able to disable or remove it and keep that choice through upgrades. Private browsing access starts off. The extension receives ordinary extension privileges.

The manifest declares Chromium 119 as its minimum. Individual API capabilities require separate checks. The reviewed manifest requests `storage`, `declarativeNetRequest`, `webRequest`, `alarms` and `scripting`, with access to HTTP and HTTPS sites. Content scripts run at document start in all matching frames. Before shipping, test the extension host, blocking and legitimate browsing, site exceptions, manual blocks, private profiles, backup restoration, update behavior and resource use. See [NETwarden privacy information](https://github.com/duggytuxy/netwarden/blob/v0.2.14/PRIVACY.md).
