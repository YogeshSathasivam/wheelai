# Releases

Releases are automatic. Every push to `main` that changes the app runs
[`.github/workflows/release.yml`](../../.github/workflows/release.yml):

1. **Checks:** `fmt`, `clippy`, tests and a build on macOS and Windows (the CI workflow).
2. **Version:** [`scripts/next-version.sh`](../../scripts/next-version.sh) reads the commits since
   the last `v*` tag. A breaking change (`feat!:` or `BREAKING CHANGE`) bumps the major version
   (the minor one while the version is 0.x), any `feat:` bumps the minor version, and anything
   else bumps the patch. The first release uses the version in `Cargo.toml`. A `Release-As: X.Y.Z`
   line in a commit message picks that version instead, for a deliberate jump such as 1.0.0; it
   must be newer than the last release, or the release stops.
3. **Build:** [`scripts/bundle-macos.sh --universal`](../../scripts/bundle-macos.sh) builds one app
   for Apple silicon and Intel, with the version in `Info.plist` and in the binary
   (`WHEELAI_VERSION`), and signs it. Release builds are optimised as a whole (`lto` in
   `Cargo.toml`), which takes minutes longer and makes the app about a quarter smaller. At the same time the `build-windows` job builds `wheelai.exe`
   for x64 and arm64 with the same version and packs each with `rune bundle` (from `rune-cli` at
   the Rune revision in `Cargo.lock`) as a zip and a `setup.exe`, signed when the Windows secrets
   exist.
4. **Publish:** once both builds pass, the macOS app as a `.zip` (which the updater and installer
   use) and as a `.dmg` ([`scripts/make-dmg.sh`](../../scripts/make-dmg.sh)), and the Windows
   `WheelAI-X.Y.Z-windows-{x64,arm64}.zip` and `-setup.exe`, each with a `.sha256`, go to a GitHub
   release tagged `vX.Y.Z`, with notes from
   [`scripts/release-notes.sh`](../../scripts/release-notes.sh), marked as latest.

Pushes that only touch Markdown, `docs/`, issue templates, Dependabot settings, VS Code
settings (`.vscode/`) or the installers (`install.sh`, `install.ps1`) don't release.

**Both systems release together.** They share one version, so a change to either releases both,
and if either build fails nothing is published. What's still to check by hand on Windows is in
[docs/windows](../windows/README.md#17-phases-and-exit-criteria).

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

[`scripts/install.ps1`](../../scripts/install.ps1) does the same on Windows for `irm … | iex`:
it checks Windows 11 and the architecture, downloads the zip and `.sha256` with `curl.exe`,
checks the hash, the exe's version and its Authenticode signature (Valid, or NotSigned with a
warning while releases are unsigned), then runs the exe's own installer, which closes a running
copy, swaps it in and launches it. It always installs to `%LOCALAPPDATA%\Programs\WheelAI`. To
test it in Windows PowerShell:

```powershell
$env:WHEELAI_DOWNLOAD_BASE='http://127.0.0.1:8000'; $env:WHEELAI_VERSION='0.1.0'
$env:WHEELAI_NO_OPEN='1'; . .\scripts\install.ps1
```

where the folder serves `download/v0.1.0/WheelAI-0.1.0-windows-x64.zip` and its `.sha256`.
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
macOS asks for Accessibility again after each update. Releases up to 1.0.0 were signed ad hoc, so
moving from one of them to the first signed release asks once more; later updates keep it.

To sign your own builds with the same certificate, so a reinstall keeps the permission too,
import the backup into your login keychain:

```bash
security import ~/WheelAI-signing-backup/WheelAI-signing.p12 -k ~/Library/Keychains/login.keychain-db -T /usr/bin/codesign
```

`scripts/install-macos.sh` then signs with it.

Releases aren't notarized, which would need a paid Apple Developer ID. The installer avoids the
Gatekeeper prompt instead, and the README's manual steps clear it with `xattr -cr`. If the project
gets a Developer ID later, set the secrets to that certificate and add `notarytool` to the build
job.

### Windows

Windows releases are signed with Authenticode when two more secrets exist:

| Secret | Holds |
| --- | --- |
| `WINDOWS_SIGNING_CERT` | A code-signing certificate and key as a base64 `.pfx` |
| `WINDOWS_SIGNING_PASSWORD` | The `.pfx` password |

Without them the `build-windows` job warns and ships unsigned builds: SmartScreen warns on the
first run, and an unsigned install accepts unsigned updates. Once a release is signed, its
updater only accepts updates signed by the same certificate subject, so keep it. The plan is a free
SignPath Foundation certificate ([D4](../windows/README.md#16-decisions)); a cloud-held key can
be used instead through Rune's `WINDOWS_SIGN_*` variables.

## Checking a release

```bash
shasum -a 256 -c WheelAI-X.Y.Z-macos.zip.sha256
codesign -dv --verbose=2 WheelAI.app   # Authority=WheelAI Release Signing
```

```powershell
(Get-FileHash WheelAI-X.Y.Z-windows-x64-setup.exe -Algorithm SHA256).Hash   # matches the .sha256
Get-AuthenticodeSignature WheelAI-X.Y.Z-windows-x64-setup.exe
```
