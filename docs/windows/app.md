# WheelAI for Windows: the app and shipping it

Sections 10–15 of the [Windows plan](README.md): design and motion, first run, providers, the app
picker, packaging and updates, and every scenario to test. Section numbers (§) are shared across the
plan's three files; sources are listed in the [overview](README.md#sources).

## 10. Design and animation on Windows

### 10.1 Same design

Shared and unchanged:
- `mascot.rs`, `panel.rs`, `status.rs`, `views.rs`, `pages.rs` and `ui.rs`, so the palette, type
  scale, Phosphor icons, Orbit, the motion specs and the cascades are identical;
- Rune's D3D12 renderer draws the same vectors.

Differences to check by snapshot:

| Topic | Plan |
| --- | --- |
| Font | Rune uses the system font, Segoe UI Variable on Windows 11. Keep the same type scale, and check every page for truncation and wrapping at 100/125/150/200 %. Only if needed, add a per-OS size tweak in `ui.rs`, in one place |
| Glyph smoothing | Windows uses Rune's `WindfoilChromium` raster, so pixels differ from macOS. Golden snapshots are per OS |
| Emoji (❤️ in the credit, hearts) | DirectWrite colour fonts (Segoe UI Emoji) **(verify colour rendering in Rune)** |
| Focus rings | Rune draws its own on Windows; check visibility in both themes |
| Tooltips | Rune draws them (macOS uses AppKit's); same text |
| Popup menus (model, language) | Native `TrackPopupMenuEx`. It ignores `min_width` and can't place an item under the pointer; that's acceptable |
| Scrollbars | Rune's; check the app picker list |
| Text size (Settings ▸ Accessibility ▸ Text size, `UISettings.TextScaleFactor`) | macOS has no equivalent. Whether Rune applies it is **(verify)**. If it does, check every page at 150 %; if not, note it as a gap rather than scaling by hand |

### 10.2 Motion

- Every animation is Rune motion, so it's identical.
- Reduce Motion maps to **Settings ▸ Accessibility ▸ Visual effects ▸ Animation effects**
  (`SPI_GETCLIENTAREAANIMATION`), which Rune reads.
- The macOS rule still holds: non-essential loops hold still, the thinking hop stays (it's
  essential), and the marks start fully shown.
- The overlay fade and reveal work through window alpha (Rune).
- Check that idle CPU is about 0 with the window closed and the overlay hidden; Orbit's loops run
  only while something is visible.

### 10.3 Contrast themes (Windows high contrast)

Windows contrast themes ask apps to use the system's colours.
- Rune exposes `Cx::system_contrast` with forced colours.
- **Plan:** under a contrast theme, `Paint` maps text, surfaces, borders, focus and accent to the
  system colours: WindowText, Window, Highlight, HighlightText, GrayText and ButtonFace.
- Orbit stays in its own colours on its ink plate. It's an illustration, so it's exempt, but its
  plate gets a 1 px system-colour border so it stays outlined.
- Overlay glass becomes an opaque Window colour.
- ButtonFace and Window are often the same colour, so nothing rests on a soft fill: switches,
  buttons and fields get a WindowText edge, the chosen option is filled with Highlight and the
  row the arrow keys are on gets a Highlight ring (`ui/contrast.rs`).
- Add `--prefer increase-contrast` snapshots for each page on Windows.

### 10.4 Haptics

- Rune discards haptics on Windows.
- Windows 11's `InputHapticsManager` (touchpads, some mice and pens) is new, marked experimental,
  and needs the March 2026 SDK. Whether an unpackaged app can use it is **(verify)**.
- **Decision:** no haptics in the first release; WheelAI gains nothing visible by faking them. Note
  it as a later option once the API is stable and Rune supports it.

### 10.5 Wording through `os.rs`

| Key | macOS | Windows |
| --- | --- | --- |
| Paste keys | ⌘V | Ctrl+V |
| Return | return | Enter |
| Saving a prompt | ⌘Return | Ctrl+Enter |
| List hint | ↑↓ choose · return translate · esc cancel | ↑↓ choose · Enter translate · Esc cancel |
| Where it lives | menu bar | taskbar corner |
| Shell | Terminal | PowerShell |
| Settings app | System Settings | Settings |
| App folders | Applications folders | Start menu |
| Clock comment | this Mac's | this PC's |

The tips (`tips.rs`), reactions and Orbit's lines are platform-neutral already. Tips that show
keycaps use `binding()`, which goes through `caps()`.

## 11. First run and settings

### 11.1 First run (`welcome.rs`)

Windows needs no Accessibility permission for UIA, so step 1 "Allow Accessibility" has no meaning
there. Three steps keep the same shape and the same Orbit cheer:

| Step | macOS | Windows |
| --- | --- | --- |
| 1 | Allow Accessibility | **Check your shortcut:**<br>• Shows the wheel shortcut. If a CJK IME is installed, it offers the alternative from §8.1.<br>• "Press it now" uses the existing shortcut test mode ("Recognized").<br>• It's done once the shortcut has been recognized.<br>• Footnote with a **Show me** link to `ms-settings:taskbar`: "Keep Orbit in view: Settings ▸ Personalization ▸ Taskbar ▸ Other system tray icons" |
| 2 | Connect an AI: looks once for the AIs already on the computer | Same, with Windows install help (§12.4) |
| 3 | Try a first rewrite | Same: the Try it box or any app |

`trusted()` returns `true` on Windows, so every check that reads it holds:
- the Home Status "Accessibility" row is hidden on Windows (it's replaced by "Shortcut: Ctrl +
  Space · Working");
- the Orbit Oops face on Home never shows for a missing permission;
- `Fix::Access` is never produced.

The macOS-only way back after an update needs nothing on Windows, where there's no permission to
lose:
- `State::needs_access()` is `cfg!(target_os = "macos") && !trusted`, so after setup WheelAI
  always starts in the tray, and Home never shows **Allow Accessibility again**
  (`welcome::regrant`).
- Step 1's "Already on in the list? Select WheelAI, click −…" hint (shown once `asked_access` is
  set) belongs to the macOS step 1 and goes with it when Windows swaps in "Check your shortcut".

### 11.2 Settings that change meaning

| Setting | Windows behaviour |
| --- | --- |
| Appearance | Same. It also sets the dark caption and dark menus |
| Orbit personality | Same |
| Open at login | §9.4 |
| Undo available for | Same |
| Never use in | §13 |
| Updates | Shown when `update::supported()` (§14.4) |
| Reset | Same. Resets the preferences file in `%APPDATA%`, deletes the history in `%LOCALAPPDATA%` and deletes WheelAI's saved keys and addresses from Credential Manager |
| Quit | Same |

### 11.3 Where preferences live

- `directories::ProjectDirs::from("app","WheelAI","WheelAI").config_dir()` gives
  `%APPDATA%\WheelAI\WheelAI\config\preferences.json` (roaming AppData).
- Roaming is fine: shortcuts, actions and exclusions follow a domain user.
- The format, validation and size and symlink checks are the same. On Windows, refuse reparse
  points as well (junctions and symlinks).
- The same JSON loads on both systems, so moving between machines works.

## 12. Providers: the AI CLIs on Windows

### 12.1 What upstream says (checked 18 Dec 2026)

- **Codex CLI**
  - Runs natively in PowerShell with its own Windows sandbox; WSL is optional. Windows 11 is
    recommended and 10 (1809+) is best effort.
  - Sandbox modes: `mxc` (24H2 build 26100.9278+ or 25H2, no admin), `elevated` (needs a one-time
    admin setup) and `unelevated` (a restricted token, weaker).
  - Installs: a PowerShell script, `npm i -g @openai/codex`, or the GitHub release `.exe` (x64 and
    arm64).
  - Sign-in: ChatGPT or an API key.
  - Latest release `rust-v0.179.0`. Since `16d6789` WheelAI runs any signed Codex release; it was
    checked end to end with 0.147.0 and 0.179.0 on macOS.
- **Copilot CLI**
  - Installs: `winget install GitHub.Copilot` or npm (Node 22+). The script installer is
    macOS/Linux only.
  - Sign-in: `/login` (GitHub or Entra), or a fine-grained PAT through `COPILOT_GITHUB_TOKEN`.
  - Latest v1.0.128, with win32-x64 and arm64 zips. Its minimum PowerShell version is unclear
    (v6+ or 5.1) **(verify)**.

### 12.2 Finding and trusting the binary

**Codex: where to look**
- the PowerShell installer's location **(verify, e.g. `%LOCALAPPDATA%\Programs\…` or
  `%USERPROFILE%\.local\bin`)**;
- `%LOCALAPPDATA%\Microsoft\WinGet\Links\codex.exe`, if a winget package appears later.

**Copilot: where to look**
- `%LOCALAPPDATA%\Microsoft\WinGet\Links\copilot.exe`, and the package folder it points to;
- the install location of the winget package **(verify)**.

**Paths are canonicalized,** as on macOS, before the checks below run.

**Not accepted: npm shims** (`%APPDATA%\npm\codex.cmd`)
- They run `node` on a JavaScript file, so there's no signature that says the code is
  OpenAI's or GitHub's.
- Running a `.cmd` goes through `cmd.exe`'s parsing rules.
- So, as on macOS, when only an npm copy is found WheelAI shows "Install the signed Codex/Copilot…"
  install help (§12.4) and never runs it.

**Authenticode check** (`wheelai-ai/src/win.rs`), replacing `codesign`:
- `WinVerifyTrust` (WINTRUST_ACTION_GENERIC_VERIFY_V2, with revocation checking of the whole chain).
- Then the leaf signer's subject must match the pinned publisher: for Codex, OpenAI's publisher
  name; for Copilot, GitHub's or Microsoft's **(verify the exact subjects on the release binaries)**.
- If the release binaries turn out *not* to be Authenticode-signed, the provider stays blocked on
  Windows (D6).
  - Follow-up: verify the GitHub release attestation (Sigstore), if the project publishes one.
  - Never "trust whatever is on PATH".

**Version check:**
- **Codex** has none on either system since `16d6789`. What keeps any release safe is the same on
  Windows: WheelAI reads `codex features list` and switches off everything enabled except
  `enable_request_compression` and `fast_mode`, and the `exec --json` reader takes one final answer
  and refuses any tool. Both parsers already accept CRLF output.
- **Copilot** keeps the same tested-version prefix check, and `version_note` explains it, on both
  systems. One tested line, not one per OS.

### 12.3 Running them (`wheelai-ai/src/session.rs` and `win.rs`)

| Concern | macOS today | Windows |
| --- | --- | --- |
| Environment | `env_clear`, `PATH=/usr/bin:/bin`, `HOME`, `TMPDIR` | `env_clear`, then only these:<br>• `SystemRoot` and `windir` (Winsock, TLS and COM need them)<br>• `PATH=%SystemRoot%\System32;%SystemRoot%`<br>• `USERPROFILE`, `HOMEDRIVE`, `HOMEPATH`, `APPDATA`, `LOCALAPPDATA`<br>• `TEMP` and `TMP` set to the throwaway folder<br>• `PATHEXT`<br>• `COMSPEC` only if a CLI needs it **(verify)**<br>• the provider's own variables. Nothing else is inherited |
| No console flash | n/a | `CREATE_NO_WINDOW`. WheelAI is a GUI-subsystem app, and spawning a console program without this flag flashes a console window |
| Process tree | `process_group(0)`, then `kill(-pid)` | A **Job Object** with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`. The child is created suspended, assigned to the job, then resumed. Cancel uses `TerminateJobObject`. If WheelAI crashes, the job closes and the children die too. Outside sign-in the job also has `JOB_OBJECT_LIMIT_ACTIVE_PROCESS` = 1, so the CLI can't start another program |
| stdin/stdout | Pipes; stdin carries the JSON | Same. stderr is null |
| Working folder | Fresh temp folder | Same, under `%TEMP%` |
| Paths with non-ASCII names, OneDrive-redirected profiles | — | Use `OsString` everywhere; test a Tamil-named user profile |

**Codex on Windows**
- The same `exec` arguments (`--sandbox read-only`, every feature disabled, web search off,
  `--ephemeral`, `--ignore-user-config`, `--output-schema`, `--json`, stdin prompt), plus
  `-c windows.sandbox="mxc"` (D6).
- **Sandbox (D6): MXC only.**
  - Codex's Windows sandboxes (checked 19 Dec 2026):
    - `mxc` needs no admin and is the one upstream recommends;
    - `elevated` needs admin-approved setup;
    - `unelevated` has weaker network isolation.
  - `prefer_mxc` is a feature flag, which WheelAI would switch off with every other enabled
    feature. So WheelAI doesn't rely on it: it selects MXC with the `windows.sandbox` config key.
    Upstream says an explicit `mxc` fails when the device lacks it or policy blocks it, instead of
    falling back.
  - Where MXC is missing (before Windows 11 24H2 build 26100.9278 or 25H2 build 26200.9278) or
    blocked by policy (`windows.allow_mxc = false`), Codex shows "Codex needs Windows 11 24H2 or
    later" with a link to the maker's page, and Copilot still works.
  - WheelAI never triggers admin setup or UAC and never accepts `elevated` or `unelevated`.
  - Never turn on a feature that isn't already enabled.
- **Gate (W0):** confirm that the override applies with `--ignore-user-config` and that `exec`
  really runs in MXC with no admin. Check the upstream docs again when implementing (AGENTS.md).
- **Sign-in:** `codex login` with `CREATE_NO_WINDOW`; the CLI opens the browser **(verify it does
  without a console)**. Same 300 s limit.

**Copilot on Windows**
- `COPILOT_HOME` is a throwaway folder, as on macOS.
- `identity()` reads `%USERPROFILE%\.copilot\config.json` and copies only the safe login fields.
- **Gate (W0):** confirm that the Windows CLI keeps its token in Windows Credential Manager, not
  in `config.json`. If the token were in the file, the throwaway home would have no credential and
  sign-in would look broken. Then Copilot stays blocked on Windows with an explanation (D6);
  never copy tokens.
- The warm `--acp` process, reaper and limits are the same, and it runs inside the Job Object.

**Antigravity on Windows** (checked 20 Dec 2026 with `agy` 1.6.1)
- Google's installer (`irm https://antigravity.google/cli/install.ps1 | iex`) puts `agy.exe` in
  `%LOCALAPPDATA%\agy\bin`, the one place WheelAI looks. It must carry a valid Authenticode
  signature from "Google LLC". The Antigravity IDE is a different program and isn't used.
- Its sign-in lives in Windows Credential Manager, so the throwaway `--gemini-dir` still finds
  it. Each process runs one action inside the one-process Job Object, then is replaced.

**Why there's no stronger cage on Windows yet** (tried 20 Dec 2026, Windows build 26300)
- Microsoft's eXecution Container (`mxc-sdk` 1.3.0, the sandbox Codex uses) did confine a test
  process: it couldn't read Documents or `~/.copilot`.
- But inside it, Windows Credential Manager is empty, so Copilot and Antigravity would be signed
  out. Getting around that means WheelAI handling their tokens, which it never does.
- Copilot also couldn't unpack its runtime inside it, and the SDK sends Microsoft telemetry by
  default, against WheelAI's consent-only rule.
- So WheelAI uses the Job Object's one-process limit (no other programs), the tool lockdown and
  the throwaway folder. Revisit when the container can reach the user's credentials.

### 12.4 Install help on Windows (`install.rs`)

| Provider | First | Then | Docs |
| --- | --- | --- | --- |
| Codex | OpenAI's PowerShell installer (`irm https://chatgpt.com/codex/install.ps1 \| iex`) | `winget install OpenAI.Codex` | `https://github.com/openai/codex#quickstart` |
| Copilot | `winget install GitHub.Copilot` | — | GitHub's install docs |
| Antigravity | Google's PowerShell installer | — | `https://antigravity.google/docs/cli` |

- Text: "Run one of these in PowerShell". After Copy: "Copied. Paste it into PowerShell."
- The existing test (no command contains `npm`) stays and runs on both systems.
- `setup()` also matches the Windows "not signed" and "Update Codex" errors, so the help appears for an npm copy or a Codex too old for its sandbox.

### 12.5 Messages and handover

The same fixed user-facing messages. A raw provider error is never shown or logged. Handover
between providers follows the same rules.

### 12.6 OpenRouter and key-based AIs

- **Nothing to install.** OpenRouter, Groq, Gemini, OpenAI, Anthropic, Mistral, DeepSeek, xAI,
  Azure OpenAI, Cloudflare Workers AI and Other (OpenAI-compatible) are called over HTTPS
  through `%SystemRoot%\System32\curl.exe`, which ships with Windows 11 and is signed by
  Microsoft. The request reaches curl on stdin, so no key shows in the process list.
- **Keys** live in Credential Manager as generic credentials named `WheelAI/<id>`
  (`CredWriteW`, `CRED_PERSIST_LOCAL_MACHINE`), for the signed-in user only. The address for
  Azure, Cloudflare or Other sits next to it as `WheelAI/<id>-address`. Removing the AI or
  Settings ▸ Reset deletes them (`CredDeleteW`).
- **Not offered on Windows:** the Anthropic sign-in, because Anthropic's `ant` CLI has no signed
  Windows build. An Anthropic key works.
- **OpenRouter sign-in** opens the default browser and waits up to five minutes on a one-time
  `localhost` port. Windows Firewall doesn't prompt for loopback listeners.
- **ChatGPT sign-in** works the same way, and is kept as `WheelAI/chatgpt`. It's a way to use a
  ChatGPT plan where Codex can't run.
- Codex's Windows 11 24H2 requirement doesn't apply: these AIs work on any Windows 11.

## 13. Never use in: the app picker

### 13.1 The list

- Enumerate the shell's **AppsFolder** (`FOLDERID_AppsFolder`), which holds what the Start menu's
  All apps list shows, both packaged and desktop apps. Use `IShellItem` with STA COM on the loader
  thread.
- For each item, record:
  - `name`: the display name;
  - `id`:
    - packaged apps: the **package family name** (from the AUMID `PFN!App`), so every app in the
      package matches;
    - desktop apps: the **exe file name**, lowercased (`slack.exe`), taken from the shortcut's
      target (`System.Link.TargetParsingPath`) **(verify the property for each kind)**.
    - The exe *name*, not the full path, because updaters move the folder
      (`…\slack\app-4.41.0\slack.exe`).
  - `path`: what to ask for the icon (the shell item's parsing name).
- Drop uninstallers, help files and documentation links: anything whose target isn't an `.exe`,
  or whose name contains "Uninstall". Drop WheelAI itself, then sort and dedup by `id`, as on
  macOS.
- Icons: `IShellItemImageFactory::GetImage(64×64, SIIGBF_ICONONLY)` → HBITMAP → straight-alpha
  RGBA, in batches of 12, as today.

### 13.2 Matching at capture

Step 4 of §5.2 compares each exclusion, case-insensitively, with:
- the display name (`FileDescription` from the exe's version info, else the exe stem);
- the package family name (`GetApplicationUserModelId` → PFN, for packaged processes);
- the exe file name.

Stored exclusions are just strings, as today, so preferences don't change. A name typed on a Mac
("Slack") matches on Windows by display name.

### 13.3 Edge cases

| Case | Behaviour |
| --- | --- |
| Web apps installed from Chrome or Edge (PWAs) | They have their own AUMID but run as `chrome.exe` or `msedge.exe`, so you can't exclude one PWA without excluding the browser. The picker lists them, and ticking one shows a note: "This app runs in Chrome; WheelAI can only skip all of Chrome." The tick then excludes `chrome.exe` **(verify the AUMID for each one)** |
| UWP apps in ApplicationFrameHost | Matched by the focused element's process (§5.2 step 5), not the frame host |
| Portable apps not in the Start menu | "Skip “query”" adds the typed name, as today |
| Wording | "Pick from the apps in your Start menu"; "No app called “…” in your Start menu." |

## 14. Packaging, signing, updates and releases

### 14.1 Minimum OS (D3)

- Windows 10 Home and Pro reached end of support on 14 Oct 2025; consumer ESU runs to
  12 Oct 2027.
- Version floors from the features in this plan:
  - capture exclusion and MSIX auto-update: 2004;
  - per-monitor DPI v2: 1703;
  - Acrylic: Windows 11 22000;
  - Codex `mxc` sandbox: 24H2 build 26100.9278 or 25H2 build 26200.9278.
- **Decision (D3):**
  - **Supported:** Windows 11 22H2 or later, x64 and arm64. Only Windows 11 draws the overlay's
    glass as on macOS.
  - **Not supported:** Windows 10. `install.ps1` and the setup.exe say "WheelAI needs Windows 11"
    and stop, as they do for anything older.
  - Codex needs 24H2 or later for its sandbox (D6); everything else works from 22H2.

### 14.2 Format and install location (D5)

**Decision (D5):** an unpackaged, per-user install, which needs no admin rights and fits the
existing self-updater:
- **Install folder:** `%LOCALAPPDATA%\Programs\WheelAI\wheelai.exe` (built with Rune's per-user
  installer, `crates/wheelai/src/setup.rs`).
- **Start menu shortcut** named WheelAI, carrying the AUMID.
- **Uninstall entry** under `HKCU\…\Uninstall\app.wheelai.desktop`. The uninstaller removes:
  - the install folder;
  - the shortcut;
  - the Run value.
- It deletes the history (`%LOCALAPPDATA%\WheelAI\WheelAI\data\history.json`).
- It keeps preferences in `%APPDATA%\WheelAI\WheelAI`; `wheelai.exe --uninstall --purge` removes them too.
  Windows forgets the tray icon's settings on its own.
- **Release assets** (in step with the macOS ones):
  - `WheelAI-<v>-windows-x64.zip` and `-arm64.zip`: what the updater and `install.ps1` use;
  - `WheelAI-<v>-windows-x64-setup.exe` and `-arm64-setup.exe`: built with `rune-cli bundle`;
  - a `.sha256` for each.
- **The exe embeds:**
  - an icon resource (`assets/WheelAI.ico`, 16–256 px, made from `assets/WheelAI.icns`, itself
    rendered from `assets/wheelai.svg`, by `scripts/make-icon.ps1`);
  - version info (`FileVersion`, `ProductName`, `CompanyName`);
  - a manifest: PerMonitorV2, Common Controls v6, `asInvoker`, no `uiAccess`, and the Windows 10/11
    `supportedOS` entries. Rune embeds none of these itself; `crates/wheelai/build.rs` embeds all
    three with `rune-update`'s `win-resources` emitter (done).
  - The window icon uses `set_app_icon_resource`.
- **Later:** a winget manifest (installer type EXE, with silent flags, or ZIP/portable). MSIX and
  the Store are not the first release:
  - MSIX needs a publicly trusted certificate, and its virtualized AppData would need a migration;
  - `ms-appinstaller:` links have been off by default since December 2023.

### 14.3 Signing (D4)

- Unsigned apps get the SmartScreen "Windows protected your PC" prompt, and **Smart App Control**
  on clean Windows 11 installs can block them outright.
- A self-signed certificate (the macOS approach) doesn't help on Windows.
- Antivirus heuristics look hard at apps that read other apps' text, hook the keyboard and use the
  clipboard, which WheelAI does. Signing lowers false positives.
- Options:

  | Option | Cost | Fit |
  | --- | --- | --- |
  | Azure Artifact Signing (formerly Trusted Signing) | ~US$9.99 a month | Public trust for individuals only in the US and Canada; organizations in the US, Canada, EU and UK. Works from GitHub Actions |
  | SignPath Foundation | Free for open-source projects | Needs an OSI licence; WheelAI is MIT-licensed |
  | OV certificate (key held in an HSM or cloud KMS, as required since June 2023) | ~US$150–300 a year | Available to individuals in most countries |

- EV no longer skips SmartScreen. Reputation builds over weeks and hundreds of installs; signing
  every release with the same identity carries it forward.
- **Decision (D4):** SignPath Foundation. The owner applies with the repository; if SignPath
  declines, use an OV certificate with a cloud-held key.
- Unsigned builds run after a SmartScreen warning. The plan was not to ship to the public
  unsigned; on 20 December 2026 the owner chose to ship 1.0.0 unsigned and sign as soon as the
  certificate arrives.
- Add `WINDOWS_SIGNING_*` secrets, and fail the release with a warning if they're missing, as
  macOS does.

### 14.4 The updater on Windows (`update/win.rs`)

Built. The same flow and the same fail-closed rules as macOS:
1. `GET https://api.github.com/repos/YogeshSathasivam/wheelai/releases/latest` with
   `%SystemRoot%\System32\curl.exe` (built in since 1803): `--proto =https`, `--proto-redir
   =https`, the timeouts and retries. curl honours the system proxy settings it reads **(verify
   behind an authenticated proxy)**.
2. Tag parses and is newer → asset `WheelAI-<v>-windows-<arch>.zip` and its `.sha256`, only from
   this repository's release URLs.
3. Stage in `%LOCALAPPDATA%\Programs\.WheelAI-update`, beside the install folder. `tidy()` clears
   a stage left by an earlier run 20 s after launch.
4. SHA-256 computed in Rust, so no `shasum`.
5. Unzip with Rust (`rune-update`), refusing links and reparse points; the zip must hold one folder
   with `wheelai.exe` in it, as `rune bundle` packs it.
6. Verify:
   - the new exe's `ProductVersion` must equal `<v>`;
   - `WinVerifyTrust`: **if the installed exe is signed**, the update must be signed by the same
     certificate subject (CN and O), the macOS designated-requirement rule;
   - **if the installed exe is unsigned** (until signing is set up), it accepts an
     unsigned or signed update and relies on HTTPS and the SHA-256, as an ad hoc Mac build does.
     This departs from the first plan (which made unsigned installs `Unsupported`) so unsigned
     installs can update themselves;
   - a signature that doesn't verify, or a revocation check that can't run, is always refused.
7. Ready(v): the same "Restart to Update" in the tray, Home and Settings, and the same restart by
   itself once nobody would notice (`update/restart.rs`).
8. **Install:** on a restart, or on quit while an update is ready, the new exe is run with
   `--update --payload <zip>` (and `--no-launch` on quit). It runs itself again with
   `--install-windows --quiet`, and opens the installed WheelAI if that fails. That is Rune's
   per-user installer: it closes the running copy (and stops it after 10 s), swaps the install
   folder and updates the Uninstall entry. WheelAI quits through `State::wind_down` first, as every
   quit does. This replaces the rename-swap and `--after-update <pid>` hand-off of the first plan:
   one installer does fresh installs, `install.ps1` and updates.

Settings ▸ Updates shows when `update::supported()` is true: a release build running from
`%LOCALAPPDATA%\Programs\WheelAI`.

### 14.5 `install.ps1`

Built. The counterpart of `install.sh` for `irm https://…/install.ps1 | iex` (Windows PowerShell
5.1 or PowerShell 7). It:
- checks for Windows 11 (build 22000 or later) and the machine's architecture (x64 or arm64, read
  from the registry so an x64 PowerShell on Arm still gets the arm64 build);
- resolves `releases/latest` through its redirect;
- downloads the zip and `.sha256` with `curl.exe` over HTTPS and checks them (`Get-FileHash`);
- checks the zip holds one folder with `wheelai.exe`, whose `ProductName` is WheelAI and whose
  `ProductVersion` is the release's;
- checks `Get-AuthenticodeSignature`: Valid, or NotSigned with a warning while releases are
  unsigned; anything else is refused;
- runs `wheelai.exe --install-windows --quiet --payload <zip>`, which closes a running copy, swaps
  it in, creates the Start menu shortcut and Uninstall entry, and launches it.

It honours `WHEELAI_VERSION`, `WHEELAI_NO_OPEN`, `WHEELAI_REPO` and `WHEELAI_DOWNLOAD_BASE`.
`WHEELAI_DIR` is refused: Open at login and updates rely on the standard folder. Errors set
`$LASTEXITCODE` to 1 and never close the PowerShell window. `install.sh` keeps refusing Windows,
but points to the PowerShell line.

### 14.6 CI and releases

Built.
- **`ci.yml`** (the existing matrix), on Windows also:
  - `cargo clippy --target aarch64-pc-windows-msvc`;
  - a **snapshot smoke** step: render each scene with `--snap` and check the PNG isn't blank (no
    cross-OS goldens).
- **`release.yml`:** a `build-windows` job on `windows-latest`:
  - `rustup target add x86_64-pc-windows-msvc aarch64-pc-windows-msvc`;
  - `cargo install rune-cli` at the Rune revision pinned in `Cargo.toml`;
  - build both with `WHEELAI_VERSION` and check the exe's `ProductVersion`;
  - `rune bundle --format win-zip,win-setup`, signed with `--sign` when the secrets exist;
  - rename to `WheelAI-<v>-windows-{x64,arm64}.zip` and `-setup.exe`, with a `.sha256` for each;
  - upload a "windows" artifact. `publish` needs both jobs and downloads both artifacts.
- **Signing secrets:** `WINDOWS_SIGNING_CERT` (a base64 PFX) and `WINDOWS_SIGNING_PASSWORD`. If
  they're missing the job warns and ships unsigned, as the macOS job does without its certificate.
  The SignPath or cloud-key route (D4) can replace the PFX through Rune's `WINDOWS_SIGN_*`
  variables.
- **`release-notes.sh`:** separate macOS and Windows install sections: the PowerShell line, the
  setup.exe names and "Windows 11, x64 or Arm".
- `paths-ignore`: `scripts/install.ps1` is in it.
- `next-version.sh` is unchanged: one version for both systems.
- **If the Windows build fails, the release fails.** The job is required (no `continue-on-error`),
  so a macOS-only release is never published by accident.

### 14.7 Identifiers

Four identifiers are in use: `app.WheelAI.WheelAI` (macOS bundle), `app.wheelai.desktop` (Rune
and tray), `("app","WheelAI","WheelAI")` (preferences) and `app.WheelAI.Test` (updater test). On
Windows:
- the tray GUID comes from `app.wheelai.desktop`. Unsigned binaries tie a tray GUID to the exe's
  path, and updates keep the path the same;
- the AUMID, the single-instance name and the Uninstall key (`HKCU\…\Uninstall\app.wheelai.desktop`)
  are `app.wheelai.desktop`, as Rune's installer writes them;
- the Run value name is `wheelai`, the exe's name.

None of the macOS identifiers changed. They're listed in `docs/architecture`.
## 15. Scenarios

Each row is a test case for §18's manual matrix. "Same" means the same outcome and message as
macOS.

### 15.1 The happy paths

| # | Scenario | Expected on Windows |
| --- | --- | --- |
| H1 | Select in Notepad and press Ctrl+Space; the wheel opens at the pointer; press 2 | R1 edit, the Done capsule says what changed, Undo counts down, and Ctrl+Z in Notepad also works |
| H2 | Same in Teams, Slack, new Outlook, Chrome or Edge `textarea`/`contenteditable` | R3 paste (D1), focus returned, read-back confirmed |
| H3 | Word paragraph | R3 paste; Word's own undo works |
| H4 | Double Right Shift | Quick Rephrase with no wheel; same as macOS |
| H5 | A per-action shortcut (e.g. Ctrl+Alt+S for Shorten) | Runs directly |
| H6 | Floating button: select with the mouse, wait 350 ms, click Orbit | Wheel opens; the click doesn't take the caret (non-activating) |
| H7 | On the wheel, type a letter, then the rest of an action's name, and press Enter | Search opens with it and takes the keys; on Enter, focus returns to the source, then the edit happens |
| H7a | On the wheel, choose Add | The wheel closes, the selection is untouched and WheelAI's window opens on Create action |
| H8 | Translate with no default language | The language picker; Enter picks |
| H9 | Try it box on Home | Local path, no UIA; identical |
| H10 | Undo within the time limit | Restored; same checks |
| H11 | Pause from the tray, then Resume | Same; the glyph sleeps |

### 15.2 Refusals and failures

| # | Scenario | Expected |
| --- | --- | --- |
| F1 | Nothing selected | "Select some text first" |
| F1a | Nothing selected, wheel shortcut, then Enter or a digit | The message holds the keyboard; the key closes it and the app is unchanged |
| F1b | VS Code with `editor.accessibilitySupport` off, text selected | "In VS Code, set Editor: Accessibility Support to on" |
| F2 | Password field (Windows Security, a browser `type=password`) | "Password fields are never read", read nothing |
| F3 | Elevated app (Task Manager, Regedit, an admin PowerShell, an elevated VS) | "WheelAI can't reach apps running as administrator" |
| F4 | A terminal (Windows Terminal, conhost, VS Code terminal) | "WheelAI doesn't edit terminals" |
| F5 | An excluded app (picked, or typed) | "WheelAI is off in this app" |
| F6 | Read-only text (a web page paragraph, a PDF viewer) | A Copy-only capsule after the action |
| F7 | A selection that spans two paragraphs in a multi-range control | "Select one passage" |
| F8 | Over 20,000 units selected | "Select a shorter passage" |
| F9 | Text changed while the AI runs | "Text changed. Rewrite cancelled." |
| F10 | Switched to another app while the AI runs | Same cancel; never pastes into the new app |
| F11 | Focus can't be returned after the wheel | "Text changed. Original kept." plus Copy result |
| F12 | Clipboard holds something that can't be restored (an Explorer file copy, an Office object) | R3 is skipped; Copy result with the explanation |
| F13 | The user copies something while R3 is settling | Their clipboard is left alone |
| F14 | A modifier is held down when R3 would fire | Waits up to 500 ms, then "This app didn't take the edit" |
| F15 | Undo after more edits | "Text changed. Original kept." and the newer edits survive |
| F16 | Undo after it expires | The button has gone; same |
| F17 | Chromium app before accessibility wakes | Up to 1.5 s wait, then success or "Click into some text first" |
| F18 | RDP or Citrix client window | "Select text in an editable field" |
| F19 | The selection is in WheelAI's own window (other than Try it) | "Select text in another app" |
| F20 | The app hangs (UIA timeout) | "Cannot verify source"; the UI never freezes |

### 15.3 Shortcuts and input

| # | Scenario | Expected |
| --- | --- | --- |
| S1 | A Chinese IME is installed at first run | Ctrl+Shift+Space is proposed and Ctrl+Space isn't registered silently |
| S2 | Another app already holds the shortcut | "Shortcut unavailable…" and the Shortcuts page opens |
| S3 | Recording Win+K | Registration fails, with a clear message |
| S4 | Recording Ctrl+Alt+E on a German layout | AltGr warning |
| S5 | Switching keyboard layout | Shortcuts are re-installed and still work |
| S6 | A remote-control tool injects Shift presses | No Quick Rephrase, once Rune filters injected keys; until then, a documented risk |
| S7 | The hook is removed after a long stall | Comes back within 60 s |
| S8 | Lock screen or UAC prompt open | Nothing fires |
| S9 | Touch or pen selection and the floating button | Shows and works by tap |

### 15.4 Shell, window and lifecycle

| # | Scenario | Expected |
| --- | --- | --- |
| L1 | First launch after install | Window opens on Home, first run; tray icon (maybe in overflow) |
| L2 | Close the window | Keeps running in the tray |
| L3 | Launch again from the Start menu | The existing instance shows its window |
| L4 | Explorer restarts | Tray icon comes back |
| L5 | Taskbar dark ↔ light | Icon re-tints |
| L6 | Taskbar on the left or top, auto-hide, several monitors at 100/150/200 % | Overlay at the pointer, clamped to the work area, sharp |
| L7 | Virtual desktops | Overlay shows on the current desktop **(verify that a prewarmed tool window follows)** |
| L8 | Open at login on, then turned off in Task Manager | Settings shows "Turn WheelAI on in Settings ▸ Apps ▸ Startup" |
| L9 | Sleep and resume | Shortcuts and hook work; AI rechecked |
| L10 | Second user signed in | Separate instance and preferences |
| L11 | Uninstall | Everything removed except preferences, unless the person chose to remove them too |
| L12 | Screen recording or Teams screen share | Overlay doesn't appear in release builds |
| L13 | Battery Saver, transparency off, RDP | Opaque overlay; readable |
| L14 | Contrast theme | System colours; Orbit outlined |
| L15 | Animation effects off | Loops hold still; thinking hop stays |
| L16 | Narrator | Reads the wheel's actions, capsule changes (live region) and page controls |
| L17 | Full-screen video or a borderless game in front | Overlay shows above it. Exclusive-fullscreen games may minimize, so suggest adding games to Never use in |
| L18 | Window snapped, maximized or on a monitor that was unplugged | Reopens on a visible monitor at its last size |
| L19 | Quit from the tray or Settings, or sign out of Windows, while an action is running | The action is cancelled and no Codex, Copilot or Antigravity process is left in Task Manager |
| L20 | Launch after an update, with setup done | Starts in the tray; no Accessibility card or step (macOS only) |
| L21 | Left-click, then right-click the tray icon | Both open the menu; Check for Updates… answers in Orbit's message |
| L22 | Turn off Show in system tray, then open WheelAI from the Start menu, running and not | The icon goes; the window opens both times |
| L23 | Icon hidden and Open at login on, then sign out and in | WheelAI runs with no window; its shortcuts work |

### 15.5 Providers

| # | Scenario | Expected |
| --- | --- | --- |
| P1 | No AI CLI installed | AI page install help (PowerShell, winget); the watcher picks up an install within 4 s |
| P2 | npm copy only | "Install the signed …" help; never runs it |
| P3 | Signed Copilot outside the tested line; a Codex release WheelAI hasn't seen | Copilot: same message as macOS. Codex: runs, with every enabled feature off |
| P4 | Signed out | "Sign in to Codex"; sign-in opens the browser with no console flash |
| P5 | Windows 11 22H2/23H2, or MXC blocked by policy | Codex shows "Codex needs Windows 11 24H2 or later" and never triggers admin setup (D6); Copilot still works |
| P6 | Cancel mid-request | The process tree is killed (Job Object); no orphans in Task Manager |
| P7 | WheelAI crashes mid-request | Children die with the job |
| P8 | Usage limit or offline | Same handover rules and messages |
| P9 | Tamil-named Windows user, OneDrive-redirected Documents | Spawning and paths work |
| P10 | Corporate proxy | AI CLIs use their own proxy settings; updater through curl **(verify)** |
| P11 | Codex on 24H2 or later, with `prefer_mxc` and other features enabled in Codex | Every enabled feature is off, and `exec` still runs in MXC because WheelAI selects it (D6) |
| P12 | Antigravity asked, through the selected text, to read a file or run a command | Its deny rules refuse, and WheelAI ends the action on the tool call; the text isn't replaced |
| P13 | A key-based AI: wrong key, an `http://` or non-Azure address for Azure, a badly formed Cloudflare account ID | Each is refused with WheelAI's own message and nothing is saved |
| P14 | Remove a key-based AI | Its `WheelAI/<id>` entry, and `WheelAI/<id>-address` for Azure, Cloudflare or Other, are gone from Credential Manager |
| P15 | Sign in to ChatGPT with a paid plan, reopen WheelAI, run an action, then remove it | The browser returns to WheelAI with no firewall prompt; it's still signed in after reopening; `WheelAI/chatgpt` is gone from Credential Manager |

### 15.6 Updates and install

| # | Scenario | Expected |
| --- | --- | --- |
| U1 | New release | Downloaded, verified, swapped; "Restart to Update" |
| U2 | Tampered zip, wrong signer, wrong version, extra files | Refused; nothing changes |
| U3 | Restart to update | New version running, old exe gone on the next launch |
| U3a | The install fails partway (a file held open) | The old version opens again and doesn't retry by itself |
| U4 | `install.ps1` over a running copy | Quits it, swaps, launches |
| U5 | SmartScreen or Smart App Control | Signed builds pass once reputation builds; documented |
| U6 | AppLocker/WDAC blocks `%LOCALAPPDATA%` | Documented; the setup.exe says so if the launch fails |
| U7 | Unsigned dev build | Updates hidden ("Development build" in About) |
