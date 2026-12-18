# Releases

Releases are automatic. Every push to `main` that changes the app runs
[`.github/workflows/release.yml`](../../.github/workflows/release.yml):

1. **Checks:** `fmt`, `clippy`, tests and a build on macOS and Windows (the CI workflow).
2. **Version:** [`scripts/next-version.sh`](../../scripts/next-version.sh) reads the commits since
   the last `v*` tag. A breaking change (`feat!:` or `BREAKING CHANGE`) bumps the major version
   (the minor one while the version is 0.x), any `feat:` bumps the minor version, and anything
   else bumps the patch. The first release uses the version in `Cargo.toml`.
3. **Build:** [`scripts/bundle-macos.sh --universal`](../../scripts/bundle-macos.sh) builds one app
   for Apple silicon and Intel, with the version in `Info.plist` and in the binary
   (`WHEELAI_VERSION`), and signs it.
4. **Publish:** the app as a `.zip` (which the updater and installer use) and as a `.dmg`
   ([`scripts/make-dmg.sh`](../../scripts/make-dmg.sh)), each with a `.sha256`, go to a GitHub
   release tagged `vX.Y.Z`, with notes from
   [`scripts/release-notes.sh`](../../scripts/release-notes.sh), marked as latest.

Pushes that only touch Markdown, `docs/`, issue templates, Dependabot settings or the installer
don't release.

## Installing

[`scripts/install.sh`](../../scripts/install.sh) is the one-line installer the README points to.
It follows `releases/latest` to the newest tag, downloads the zip and its `.sha256` over HTTPS,
checks both and `codesign`, quits a running copy and swaps the app into place. Files downloaded
with `curl` aren't quarantined, so Gatekeeper doesn't stop unnotarized releases. Keep its asset
names in step with the release job. To test it against a local folder:

```bash
WHEELAI_DOWNLOAD_BASE=http://127.0.0.1:8000 WHEELAI_VERSION=0.1.0 \
  WHEELAI_DIR=/tmp/apps WHEELAI_NO_OPEN=1 scripts/install.sh
```

where the folder serves `download/v0.1.0/WheelAI-0.1.0-macos.zip` and its `.sha256`.
To release by hand (for example after adding the signing secrets), run the workflow from the
**Actions** tab; it does nothing if there are no new commits since the last release.

The version in `Cargo.toml` is the starting point, not the released version. Tags are the source
of truth, so CI never commits back to `main`. Local builds show `Development build` in About.

## Signing

macOS ties Accessibility permission to an app's signature, and the updater uses the signature to
recognize genuine releases. Releases are signed with a self-signed certificate kept in two
repository secrets:

| Secret | Holds |
| --- | --- |
| `MACOS_SIGNING_CERT` | The certificate and key as a base64 `.p12` |
| `MACOS_SIGNING_PASSWORD` | The `.p12` password |

Create them once with:

```bash
scripts/make-signing-identity.sh
```

It needs `gh auth login`. It writes a backup to `~/WheelAI-signing-backup`; move that to a
password manager. **Keep the same certificate for every release.** A new certificate means the
updater refuses the next release (it fails closed) and everyone reinstalls by hand once.

Without the secrets, releases are signed ad hoc and the workflow warns. They still update, but
macOS asks for Accessibility again after each update.

Releases aren't notarized, which would need a paid Apple Developer ID. The installer avoids the
Gatekeeper prompt instead, and the README's manual steps clear it with `xattr -cr`. If the project
gets a Developer ID later, set the secrets to that certificate and add `notarytool` to the build
job.

## Checking a release

```bash
shasum -a 256 -c WheelAI-X.Y.Z-macos.zip.sha256
codesign -dv --verbose=2 WheelAI.app   # Authority=WheelAI Release Signing
```
