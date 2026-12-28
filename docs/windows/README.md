# WheelAI for Windows: the plan

> **Built, and shipped with macOS since 1.0.0.** This is the plan it was built from, kept for its
> reasoning and decisions. [§17](#17-phases-and-exit-criteria) and the
> [scenarios](app.md#15-scenarios) are kept current: they list what still needs testing. For how
> the app works today, read [the architecture](../architecture/README.md#windows); for what was
> checked and where the build departs from this plan, [compatibility.md](compatibility.md).

The goal is to ship WheelAI on Windows with the same design, animation, workflow and use cases as
the macOS app. On Windows, someone selects text in any app, presses a shortcut (or clicks the
floating button), picks an action on Orbit's wheel, and the text is replaced in place with an Undo,
safely. Everything that already works on macOS works there too: the window, the first run, Orbit
and its personalities, custom actions, per-action shortcuts, Never use in, updates and Open at
login. Where Windows is different, it should feel native to Windows without looking like a
different product.

This plan was written on 18 December 2026 against `main` at `9dc809a` (v0.7.0) and Rune `a2945c9`,
and updated on 19 December 2026 for the macOS changes up to `16d6789` (§1.1).
It draws on:
- a full inventory of the macOS-specific code;
- an audit of Rune's Windows backend at that revision;
- Microsoft, Chromium, OpenAI and GitHub documentation, with the links in [Sources](#sources).

A claim marked **(verify)** wasn't confirmed and must be tested in phase W0 before anything
depends on it. Section 16 records the decisions, taken on 19 December 2026 for full parity with
macOS.

---

## Contents

1. [Where things stand](#1-where-things-stand)
2. [Principles](#2-principles)
3. [Parity matrix](#3-parity-matrix)
4. [Architecture](#4-architecture)
5. [Reading the selection (UI Automation)](native.md#5-reading-the-selection-ui-automation)
6. [Writing the result and Undo](native.md#6-writing-the-result-and-undo)
7. [The overlay: focus, placement, look](native.md#7-the-overlay-focus-placement-look)
8. [Shortcuts](native.md#8-shortcuts)
9. [Tray, window and app lifecycle](native.md#9-tray-window-and-app-lifecycle)
10. [Design and animation on Windows](app.md#10-design-and-animation-on-windows)
11. [First run and settings](app.md#11-first-run-and-settings)
12. [Providers: the AI CLIs on Windows](app.md#12-providers-the-ai-clis-on-windows)
13. [Never use in: the app picker](app.md#13-never-use-in-the-app-picker)
14. [Packaging, signing, updates and releases](app.md#14-packaging-signing-updates-and-releases)
15. [Scenarios](app.md#15-scenarios)
16. [Decisions](#16-decisions)
17. [Phases and exit criteria](#17-phases-and-exit-criteria)
18. [Testing](#18-testing)
19. [Risks](#19-risks)
20. [Rune changes to propose upstream](#20-rune-changes-to-propose-upstream)
21. [Docs to update](#21-docs-to-update)
22. [Sources](#sources)

---

## 1. Where things stand

**Update:** phases W1–W5 are built and have shipped since 1.0.0; what's left is by hand: W0's
per-app matrix and arm64, the manual scenarios, signing secrets and the W6 field checks. **20 December 2026:** Windows ships as a full release with macOS from 1.0.0, without a
separate beta.
[§17](#17-phases-and-exit-criteria) marks each item done or to do. What was built, what was checked and
where it departs from this plan is in [compatibility.md](compatibility.md). The table below is
how things stood when the plan was written, kept for the record.

When the plan was written, the workspace built and its tests ran on `windows-latest` in CI, but on
Windows almost nothing worked when the app ran:

| Area | Today on Windows | Where |
| --- | --- | --- |
| Selection capture and replace | `marker`, `capture` and `replace` return "Windows editing requires native compatibility testing" | `wheelai-platform/src/windows.rs` |
| Trust | `trusted()` and `request_trust()` are hard-coded to `false`, so first-run step 1 can never finish | same |
| UIA probe | `verify_notepad_sample()` read one fixed sentence from Notepad (ignored test); now `fixture_round_trip` in `windows/mod.rs` | same |
| Focus handback, drag check | `return_keys()` and `dragging()` are no-ops | same |
| Installed apps | `installed_apps()` is empty; `app_icon()` is `None` | same |
| Codex, Copilot | `binary()` returns "Provider blocked pending native signature verification", and no install help appears | `wheelai-ai/src/codex.rs`, `copilot.rs` |
| Child processes | `PATH=/usr/bin:/bin`, needs `HOME`, sets `TMPDIR`; cancel kills only the direct child | `wheelai-ai/src/lib.rs` |
| Updates | `Unsupported`; the Updates row is hidden | `wheelai/src/update.rs` |
| Open at login | Reports `NeedsApp`, because it looks for `.app/Contents/MacOS/` | `wheelai/src/login.rs` |
| Packaging, release, installer | macOS only. `install.sh` refuses Windows | `scripts/`, `.github/workflows/release.yml` |
| Wording | ⌘V, ⌃ ⇧ ⌘ keycaps, "return", "menu bar", "Terminal", "System Settings", "Applications folders" | `status.rs`, `panel.rs`, `welcome.rs`, `providers.rs`, `login.rs`, `apps.rs` |

Rune already provides these on Windows, and WheelAI uses them through the same API:
- the tray, with a template icon tinted for a light or dark taskbar;
- global chord shortcuts (`RegisterHotKey`) and modifier double-presses (a low-level keyboard hook);
- topmost tool-window overlays with click-through regions;
- capture exclusion (`WDA_EXCLUDEFROMCAPTURE`);
- per-monitor DPI v2;
- Reduce Motion, transparency and contrast preferences;
- dark mode and the accent colour;
- Narrator, through a UIA provider for Rune's own UI;
- `open_url`, `popup_menu`, `LocalTime`, single instance, Open at login (the HKCU Run key) and the credential store;
- `--snap` snapshots, with D3D12 and a WARP fallback.

### 1.1 macOS changes since `9dc809a`

Two fixes landed on macOS after this plan was first written. Each one changes what Windows has to
match:

| Change on macOS | Commit | What it means for Windows | Where |
| --- | --- | --- | --- |
| The open window shows a Dock icon and the app menu (`set_dock_icon(true)` in `State::show`); closing it or finishing the first run goes back to the menu bar only. `standard_menus()` adds ⌘W and the Edit keys | `cecb493` | All three Rune calls (`accessory`, `set_dock_icon`, `standard_menus`) are macOS only and do nothing on Windows. The window's own taskbar button is the Windows equivalent; Alt+F4 and the close button go through the same `on_close` | [§9.2](native.md#92-the-main-window) |
| Every quit (⌘Q, the Dock, the tray, Settings, Restart to Update) runs `State::wind_down`: cancel the action, then `ai::shutdown`, through `on_quit` | `cecb493` | Rune's `on_quit` also fires on a Windows sign-out or shutdown (`WM_QUERYENDSESSION`/`WM_ENDSESSION`), and Windows may end the process as soon as it returns, so `wind_down` must stay synchronous and quick. The Job Object (§12.3) is the backstop if it doesn't finish | [§9.2](native.md#92-the-main-window), [§12.3](app.md#123-running-them-wheelai-aisrcsessionrs-and-winrs), [§14.4](app.md#144-the-updater-on-windows-updatewinrs) |
| After an update macOS stops trusting the new build: WheelAI opens its window at launch and Home shows **Allow Accessibility again** (`welcome::regrant`, the `access` scene). First-run step 1 tells people to remove the old entry once they've clicked Allow… (`asked_access`) | `cecb493`, `16d6789` | No Accessibility switch on Windows. `needs_access()` is already `cfg!(target_os = "macos") && !trusted`, so Windows always starts quietly in the tray after setup and never shows the card. The step 1 hint goes with the macOS step 1 when W1 swaps in "Check your shortcut" | [§11.1](app.md#111-first-run-welcomers) |
| Codex: any signed version runs. The `--version` pin is gone; WheelAI switches off every feature the installed Codex lists as enabled, accepts dotted feature names, and its `exec --json` reader skips notices, reasoning, streamed updates and commentary, takes one final answer and refuses any tool | `16d6789` | One rule on both systems, so there's no Codex pin to keep in step. But switching off every enabled feature would also switch off `prefer_mxc`, Codex's Windows sandbox preference, which is a feature flag. D6 settles it: on Windows WheelAI requests MXC itself with a config override, which no feature flag decides. Both parsers already accept CRLF output | [§12.1–12.3](app.md#12-providers-the-ai-clis-on-windows) |
| Copilot keeps its tested-version check; `version_note` now applies to Copilot only | `16d6789` | Unchanged for Windows | [§12.2](app.md#122-finding-and-trusting-the-binary) |

## 2. Principles

1. **Same product.** Everything the Mac app does, the Windows app does the same way: the same
   functionality, use cases, Orbit, palette, motion, wording (except where the OS differs), pages
   and flows. If something can't be the same, it should get as close as the platform allows, and
   this plan says why.
2. **One canonical implementation.** Workflow, panel, views, mascot, transaction and providers stay
   shared. Only `wheelai-platform`, process spawning, the updater, packaging and a small wording
   module differ by OS. Don't fork views per platform.
3. **The same safety contract.** Every rule in `Transaction` and the macOS platform layer has a
   Windows equivalent:
   - refuse own-process, password, excluded and non-text targets;
   - re-check identity, range and text at the write boundary;
   - read the edit back;
   - make Undo verify the inserted range;
   - drop late results;
   - never press Enter and never send anything.
4. **Fail closed.** If a control, app, process or provider can't be identified or verified,
   WheelAI doesn't edit. It offers **Copy result** instead.
5. **No log of drafts, provider output, credentials or window titles**, on Windows as everywhere.
6. **Respect Windows.** Use its conventions: the tray, Ctrl/Alt/Win keycaps, Enter, Settings,
   per-user install, Authenticode, contrast themes and the "Animation effects" setting.
7. **Prefer upstream fixes in Rune** for gaps that belong to the framework, and work around them in
   WheelAI only until a new pin lands (AGENTS.md: pin Rune, test both platforms).

## 3. Parity matrix

As planned in December 2026, before key-based AIs, the Insights page, editable prompts and the
flexible wheel. Those are shared code and work the same on Windows. The Anthropic sign-in is the
one feature offered only on macOS, since `ant` has no signed Windows build.

"Same" means the shared code already does it on Windows once the platform layer works.

| Feature | macOS today | Windows plan | Work |
| --- | --- | --- | --- |
| Orbit (moods, cheers, personalities, boops) | Vector parts, Rune motion | Same code | Snapshot review only |
| Overlay wheel, list, prompts, capsules | NSPanel, popover glass | Topmost tool window; Acrylic on Windows 11, opaque fill otherwise (§7) | Feature flag, fallback fill, focus model |
| Matched icon flight, bloom, coral spring | Rune | Same | — |
| Haptic ticks on the wheel | NSHapticFeedbackManager | None. Rune discards them on Windows | None (§10) |
| Global shortcut (Ctrl+Space default) | Carbon hotkey | `RegisterHotKey`; Chinese IME conflict check (§8) | Conflict detection |
| Quick Rephrase (double Right Shift) | Rune modifier tap | Low-level keyboard hook (Rune) | Upstream: ignore injected keys |
| Per-action shortcuts | Same | Same | — |
| Floating button | AX polling every 125 ms | UIA events plus a slower poll (§5.6) | New marker source |
| Capture selection | AX | UIA TextPattern on a worker thread (§5) | New |
| Replace in place | AX set, then the app's Paste menu item | `EM_REPLACESEL` for classic edit controls, then ValuePattern for single-line fields, then guarded Ctrl+V paste (D1, §6) | New |
| Undo | AX re-check and write | Same contract, with the inserted range found by UIA (§6.5) | New |
| Read-only fields offer Copy | Yes | Yes | — |
| Password fields never read | AXSecureTextField | `UIA_IsPasswordPropertyId`, and `ES_PASSWORD` on Win32 edits | New |
| Apps running as administrator | n/a | Refused with a reason (UIPI) | New |
| Terminals | Not special-cased | Always refused, because a newline would run a command (§5.4) | New, shared rule |
| Menu-bar glyph states | Template image, 22 pt | Tray icon, monochrome template, 16/20/24/32 px (§9.1) | More sizes |
| Window, sidebar, pages, Try it box | Rune | Same, with the same solid palette (D12). Standard Windows caption (§9.2) | Chrome check |
| Appearance: System/Light/Dark | `set_color_scheme` | Same (Rune) | — |
| Reduce Motion, Reduce Transparency, Increase Contrast | macOS settings | Animation effects, Transparency effects, Contrast themes (Rune) | Contrast palette (§10.3) |
| First run | Accessibility, AI, first rewrite | Shortcut check, AI, first rewrite (§11.1) | Step 1 content |
| Access lost after an update | Window opens at launch; Home shows **Allow Accessibility again** | Not needed: no permission to lose (§11.1) | None |
| Window open: app icon and keys | Dock icon and app menu; ⌘W closes, ⌘Q quits | Taskbar button; Alt+F4 or the close button closes; Quit from the tray or Settings (§9.2) | None (Rune calls are no-ops) |
| Quitting stops the action and the AI | `wind_down` from every quit path | Same, plus sign-out and shutdown; Job Object as backstop (§9.2) | Check it's quick |
| Connect AI | Codex (any signed version), Copilot (tested line), both code-signed | Same CLIs; Authenticode check (§12) | New discovery, verification, spawning; `prefer_mxc` gate |
| Install help | curl, brew | PowerShell, winget (§12.4) | Wording and commands |
| Never use in picker | /Applications, NSWorkspace icons | Start menu apps folder, shell icons (§13) | New |
| Open at login | Login Items | HKCU Run, StartupApproved (Rune) | Install check, wording |
| Automatic updates | zip, codesign, swap | zip, Authenticode, rename-and-swap (§14.4) | New |
| Installer | `install.sh`, dmg | `install.ps1`, setup.exe (§14) | New |
| Hidden from screen capture | Yes | Yes | — |
| Narrator / VoiceOver | Rune | Rune (UIA provider) | Audit |
| Credit, links, tooltips, popup menus | Rune | Rune | — |

## 4. Architecture

### 4.1 Crates stay the same; Windows code gets its own modules

No new crates. Every file stays under 750 lines (and never over 1,000):

```
crates/wheelai-platform/src/
  lib.rs                 shared types (App) and the backend switch, as today
  macos.rs, paste.rs     unchanged
  windows/
    mod.rs               the public API: trusted, request_trust, return_keys, dragging,
                         marker, capture, Snapshot, installed_apps, app_icon
    worker.rs            the UIA thread: COM MTA init, IUIAutomation, timeouts, request queue,
                         event handlers for focus and selection
    target.rs            foreground window, process identity (exe, package family, elevation),
                         exclusions, own-process and terminal refusals
    text.rs              TextPattern capture, context, read-back, newline normalization
    write.rs             the write ladder: EM_REPLACESEL, ValuePattern, guarded paste
    clipboard.rs         save, mark and restore the clipboard (only for the paste rung)
    apps.rs              the Start menu apps folder and icons
crates/wheelai-ai/src/
  spawn.rs               per-OS environment, process tree, no console window (from lib.rs)
  trust.rs               per-OS signature check: codesign / Authenticode (from lib.rs)
crates/wheelai/src/
  os.rs                  OS words and keycaps: "⌘V" vs "Ctrl+V", "menu bar" vs "taskbar", …
  update.rs              shared flow, versions, GitHub API
  update/macos.rs        today's macOS install and restart
  update/windows.rs      Windows install and restart
```

### 4.2 The platform contract stays

`wheelai-platform` keeps the API that `workflow.rs`, `main.rs` and `apps.rs` already call, so the
shared app code changes only where Windows needs new behaviour. Two changes to the contract:

1. **Markers can be pushed.** On macOS `marker()` is a cheap synchronous AX read. On Windows it
   returns the latest marker that the UIA worker cached from events (§5.6), so `tick` never waits
   on another process.
2. **`return_keys()` gives the foreground back.** On Windows it restores the source window that
   `capture()` recorded (§7.1). The signature doesn't change; the platform keeps the handle.

`Selection` (`wheelai-core/src/transaction.rs`) doesn't change. `text`, `current`, `replace` and
`writable` keep their meanings, and the transaction tests run on both systems.

### 4.3 Threads

| Thread | Owns | Why |
| --- | --- | --- |
| UI (Rune) | State, views, overlay, tray, shortcut window, keyboard hook | Rune's model |
| UIA worker | One MTA COM apartment, the `IUIAutomation` instance, event handlers | Microsoft advises against using UIA as a client from a thread that also hosts UI. Cross-process calls can block, so they need timeouts |
| Provider threads | Codex and Copilot processes, as today | Unchanged |
| Apps loader | Shell enumeration (STA COM), icon drawing | Like macOS `load_apps` |
| Updater | Download, verify, swap | Unchanged pattern |

UI-thread calls into the platform (`capture`, `current`, `replace`) send a request to the worker
and wait for at most a fixed budget: 400 ms for capture (plus the Chromium wake-up in §5.5), and
250 ms for `current`. If the budget runs out, the call fails closed with "Cannot verify source".
WheelAI's own windows are refused *before* any UIA call (from the foreground window's process),
so the worker never waits on the UI thread and can't deadlock with it.

## 16. Decisions

Taken on 19 December 2026. The rule behind every one: the Windows app does everything the Mac
app does, the same way, in function, design, animation and use cases. Where Windows can't, it
gets as close as it allows and fails closed rather than doing less safely. W0 still has to
confirm the **(verify)** claims these rest on. If one turns out false, revisit only the decision
it affects.

| ID | Question | Decided | Why |
| --- | --- | --- | --- |
| **D1** | Allow a guarded synthetic **Ctrl+V** (R3)? Today's `windows.rs` says "No clipboard or synthetic keyboard fallback" | **Yes**, exactly as §6.3: four key events, never Enter (Ctrl+C was added in December 2026, to read formatting), focus and identity checks, a clipboard that doesn't record or sync, read-back | It's the Windows counterpart of macOS pressing the app's own Paste menu item, which is also a clipboard paste. Without it Teams, Slack, Outlook, Chrome editors and Word would be Copy-only, unlike macOS. R3 never presses Enter or sends anything (AGENTS.md). The PRD allows a "controlled keyboard/clipboard fallback" |
| **D2** | Windows default shortcut | **Ctrl+Space**, as on macOS. Where a Chinese, Japanese or Korean IME is installed, propose Ctrl+Shift+Space at first run (§8.1) | Same shortcut, without silently breaking IME switching |
| **D3** | Minimum Windows | **Windows 11 22H2 or later**, x64 and arm64. Windows 10 isn't supported; the installer says so and stops | Only Windows 11 draws the same glass overlay (Acrylic). Windows 10 is out of support, and leaving it out takes a test target out of every phase |
| **D4** | Code signing | **SignPath Foundation**. WheelAI is MIT-licensed, which qualifies. If SignPath declines, an **OV certificate with a cloud-held key** | Signing lets installs pass SmartScreen and Smart App Control; self-signing, as on macOS, doesn't help on Windows. Azure Artifact Signing is limited to US and Canadian individuals |
| **D5** | Distribution | Per-user **setup.exe, zip and `install.ps1`**, matching the macOS dmg, zip and `install.sh`. winget later; no MSIX or Store | Keeps the same self-updater and needs no admin rights |
| **D6** | Providers that can't be verified or isolated as on macOS | **Block, and explain**, as on macOS:<br>• **Codex** runs only in its **MXC** sandbox, requested explicitly with `-c windows.sandbox="mxc"`. Upstream says that fails when MXC is unavailable or blocked by policy instead of falling back. WheelAI never triggers admin setup and never accepts `elevated` or `unelevated`. Elsewhere Codex shows "Codex needs Windows 11 24H2 or later", and Copilot still works<br>• Binaries without the expected Authenticode signer are refused. Revisit with GitHub release attestations if a maker stops signing<br>• Copilot is blocked if its Windows token turns out not to be in Credential Manager (§12.3) | Fail closed. MXC is the sandbox upstream recommends, needs no admin, and is selected by a config key, so switching off feature flags (`prefer_mxc` included) can't weaken it. Re-check the upstream docs when implementing (AGENTS.md) |
| **D7** | Tray icon colour | **Monochrome template**, like the menu-bar glyph | Same look; the Windows 11 convention; readable on both taskbars |
| **D8** | Arm64 | **Yes**: x64 and arm64 from the first release | macOS ships one universal app for both chips; Codex and Copilot ship arm64 |
| **D9** | Rune gaps | **Propose the fix upstream, and work around it in WheelAI** until a new pin lands (§20) | AGENTS.md: pin Rune deliberately |
| **D10** | Refuse terminals | **Yes, on both systems**, so the rule is identical | A newline in a terminal would run a command |
| **D11** | First-run step 1 on Windows | **"Check your shortcut"** (§11.1) | Windows has no permission to grant. This keeps three steps and the same Orbit cheer, and teaches the one thing Windows users must learn |
| **D12** | Mica in the main window | **No.** Use the same solid palette as macOS. Revisit only if macOS gets a translucent window too | Same design; the contrast test already covers this palette |

## 17. Phases and exit criteria

Each phase ends with fmt, clippy (macOS, Windows x64 and Windows arm64), tests and builds green,
and its own Conventional Commit(s) on `main`, released by CI.
Features that would expose unfinished Windows paths stay behind the existing "unsupported"
messages until their phase ships.

**Status:** W1–W5 are built and have shipped since 1.0.0. Each phase below has a status line,
and `[x]` marks what's built or checked; `[ ]` marks what's still to do. Results are in
[compatibility.md](compatibility.md).

| Phase | Status |
| --- | --- |
| W0 Spikes | Partly done: providers and fixtures checked; per-app matrix and arm64 to do |
| W1 Platform | Built; manual exit scenarios in Notepad to do |
| W2 Providers | Built; live probe passes; the orphan check to do |
| W3 Every app | Built (R2 left out by decision; VS Code guard instead of paging); per-app runs and the focus-race run to do |
| W4 Shell polish | Built, contrast test included; scaling, Narrator and live contrast-theme checks to do |
| W5 Packaging | Built (setup.exe, updater, `install.ps1`, release job); signing secrets and U1–U7 to do |
| W6 Field checks | Windows ships from 1.0.0 without a separate beta; the checks below are still to run |

Also done, outside the phases, on both systems:
- the main window can't be resized below 1080 × 780 (or the screen's work area, if smaller);
- each wedge of the wheel shows its number beside its icon all the time, not only once the keyboard
  is used.

Also done on Windows: a paste is read again 250 ms after it shows, so an editor that drops it
(VS Code finishes pastes asynchronously) gets "This app didn't take the edit" or "Check your text" rather than a false success.

### W0: Feasibility spikes (go/no-go), about 1–2 weeks

**Status: partly done.** Providers, signers and the WPF and WinForms fixtures are checked. The
per-app matrix, arm64 and the focus handback per app are still to do.

Spikes, mostly as `#[ignore]` tests and throwaway binaries, on Windows 11 24H2 or later, x64 and
arm64 (D3):
1. UIA capture (steps 1–13) in the PRD's matrix: Notepad, WordPad or another RichEdit app, Word,
   Outlook classic and new, Teams, Slack, Chrome, Edge, VS Code, a WinUI 3 and a WPF TextBox.
   Record the control type, patterns, units, read-only attributes, and whether events fire.
2. Does Chromium or Electron wake for a plain UIA client?
3. R1 `EM_REPLACESEL` across processes, including RichEditD2DPT; R2 `SetValue` in Chromium
   `<input>` (do input events fire?); R3 paste plus read-back in each app.
4. Overlay focus handback: a hotkey takes the foreground, `SetForegroundWindow` gives it back, the
   selection survives, per app.
5. Codex and Copilot on Windows:
   - install locations;
   - Authenticode status and signer subjects;
   - `codex exec --sandbox read-only -c windows.sandbox="mxc"` with `--ignore-user-config` and
     every enabled feature switched off: does it run in MXC with no admin, and fail rather than
     fall back where MXC is missing (D6, §12.3)?
   - where Copilot keeps its token;
   - `login` with no console.
6. Rune: the `windows-system-material` look, the fallback signal, tray sizes, single instance, the
   overlay on virtual desktops, colour emoji.

**Exit:**
- [ ] A filled-in compatibility table in `docs/windows/compatibility.md` (the file exists; VS Code
  is filled in, most other rows say "Not yet").
- [ ] Answers to every **(verify)** in this plan (the provider ones, and the Chromium wake-up for
  Electron, are answered).
- [x] Decisions in §16 revisited where a claim proved false (see "Where the build departs from the
  plan" in compatibility.md).

### W1: Platform foundation, about 2 weeks

**Status: built.** The manual exit scenarios in Notepad are still to run.

- [x] `windows/` modules: the worker, target refusals (own process, elevated, terminal,
  exclusions, password), capture, `current`, the markers from events, `dragging`.
- [x] The R1 rung, read-back and Undo; `return_keys` handback; `trusted() = true`.
- [x] `os.rs` wording and keycaps; the first-run step 1 swap; the Home Status row.

**Exit:**
- [ ] H1, H4, H5, H9, H10 and F1–F11, F15–F16, F18–F20 pass in Notepad (by hand).
- [x] The Windows `#[ignore]` round-trip test passes, against a WPF `TextBox` fixture
  (`fixture_round_trip`) rather than Notepad.
- [x] macOS is unchanged: cross-clippy is clean and the shared tests pass.

### W2: Providers on Windows, about 1–2 weeks

**Status: built.** The orphan check is still to run.

- [x] `spawn.rs`: environment, Job Objects, `CREATE_NO_WINDOW`. `trust.rs`: Authenticode. (Built
  in `wheelai-ai/src/lib.rs` and `win.rs` instead.)
- [x] Discovery paths, install help, sign-in.
- [x] Copilot's warm process under a job.
- [x] Antigravity (`agy` 1.6.1) as a second ACP app, signed by Google LLC, under the same job.
- [x] OpenRouter and the key-based AIs (§12.6) through `System32\curl.exe`, with keys and
  addresses in Credential Manager. OpenRouter and Groq tested live; the rest need keys to test.
- [ ] ChatGPT's own sign-in (§12.6), added after this phase: not yet built or tried on Windows.

**Exit:**
- [ ] P1–P15 pass (by hand).
- [x] The live provider tests (`WHEELAI_PROBE`) pass with Codex 0.179.0 and Copilot 1.0.129.
- [ ] Task Manager shows no orphans after 100 cancels, or after quitting or signing out
  mid-request.

### W3: Reaching every app, about 2–3 weeks

**Status: built.** R2 is left out by decision, and VS Code has a guard instead of a paging rule
(see compatibility.md); the per-app runs and the focus-race run are still to do.

- [x] R2 (with the allow-list). Left out by decision: R1 then R3 covers the same fields, and R2's
  whole-value replace is the riskier path.
- [x] R3 (D1) with clipboard staging.
- [x] The Chromium wake-up; terminal refusal on macOS (D10).
- [x] VS Code paging rule. Built as a guard instead: VS Code shows assistive apps only part of a long
  selection, so a read that may be elided is refused with "Select a shorter passage", and an
  editor showing nothing asks to turn on its accessibility support (both
  systems, `monaco.rs`).
- [x] The floating button, polled every 250 ms on the UIA worker instead of through events.

**Exit:**
- [ ] H2, H3, H6, H7 and F12–F14, F17 pass in every app on the matrix.
- [ ] Across 200 scripted focus-race runs, zero edits in the wrong place and zero lost clipboards.

### W4: Shell and design polish, about 1–2 weeks

**Status: built.** Scaling, Narrator and contrast-theme checks are still to do.

- [x] Tray sizes; Acrylic and the opaque fallback; contrast-theme palette.
- [x] Keyboard layout and AltGr handling; CJK default; single instance; Open at login.
- [x] The app picker (AppsFolder).
- [ ] Per-page snapshot review at 100–200 % (reviewed at 100 % only).
- [ ] Narrator audit.

**Exit:**
- [ ] S1–S9 and L1–L23 pass (by hand).
- [ ] Windows snapshots for every scene in both themes and with every `--prefer` setting are
  reviewed and committed (on Windows the `access` scene should match `ready`). They render and
  were reviewed in light and dark; not committed.
- [x] The contrast test covers the contrast-theme palette, with the four Windows 11 themes.

### W5: Packaging, signing, updates, about 1–2 weeks

**Status: built.** Signing secrets aren't set yet, so releases are unsigned; U1–U7 are still to run.

- [x] Icon, version and manifest resources (`build.rs`).
- [x] The AppUserModelID (`app.wheelai.desktop`).
- [x] `rune-cli bundle` setup.exe and zip, x64 and arm64.
- [x] Signing in CI (used once the `WINDOWS_SIGNING_CERT` and `WINDOWS_SIGNING_PASSWORD` secrets are
  set); `update/win.rs`; `install.ps1`; the release job; release notes. A push to `main` that
  changes the app now releases both systems.

**Exit:**
- [ ] U1–U7 pass on clean VMs (x64 and arm64), and a signed release is published. Install,
  reinstall over a running copy, uninstall and `install.ps1` were checked on x64.

### W6: Field checks, about 2 weeks

**Status: decided on 20 December 2026 to ship Windows as a full release with macOS from 1.0.0
instead of running a separate beta. These checks still matter and run against the release.**

- Feedback from 10–20 Windows users (PRD §15).
- Measure:
  - overlay open p95 ≤ 300 ms;
  - apply p95 ≤ 250 ms;
  - idle memory ≤ 100 MB, and idle CPU about 0.
- Submit to Microsoft Defender for analysis if needed; the winget manifest.

**Exit:** the PRD's release gates hold on Windows: no wrong-target edit or undo, no automatic
submissions, blocked-field behaviour verified.

## 18. Testing

### 18.1 Automated (CI)

- Every existing check, on macOS, Windows x64 and Windows arm64 (clippy only).
- New Windows-only unit tests:
  - `target.rs`: matching terminals and exclusions (by name, PFN, exe), using fake process data;
  - newline conversion;
  - the read-back maths;
  - the clipboard decision table, using a fake clipboard;
  - building the Authenticode signer pin;
  - unzip refusals;
  - version and asset name parsing.
- `installed_apps()` on the runner returns a non-empty, sorted, deduped list without WheelAI
  (Notepad, or whichever app is present on Windows Server; adjust the assertion).
- Snapshot smoke for every scene under WARP. `access` renders Home after setup with the tip, not
  the macOS Accessibility card.
- `wheelai-core` safety tests already run on both systems; that stays.

### 18.2 Ignored native tests (run by hand, as on macOS)

- `notepad_round_trip`: capture, local fake rewrite, apply, Undo (R1). Replaces the current
  sentence probe. (Built as `fixture_round_trip` in `windows/mod.rs`; see compatibility.md.)
- `richedit_round_trip`, `chromium_textarea_round_trip` (R3), `password_refused`,
  `elevated_refused` (needs an elevated Notepad). Not built as separate tests:
  `fixture_round_trip` runs against whatever field is in front, so it covers RichEdit and a
  Chromium `textarea` when run there, and the two refusals are scenarios F2 and F3
  ([app.md §15](app.md#15-scenarios)). The refusal rules themselves have unit tests in
  `target.rs`.
- Run them with `cargo test -p wheelai-platform -- --ignored --test-threads=1` from a desktop
  session.

### 18.3 The manual matrix

Every §15 scenario in every app family of W0's table, on:
- Windows 11 24H2 or later, x64, at 100 % and 150 %;
- Windows 11 arm64;
- Windows 11 22H2, the oldest supported (D3), where Codex should show as needing 24H2 (D6);
- two monitors at different scales.

Also in English, Tamil and Chinese input, with light and dark appearance, a contrast theme,
Animation effects off and Transparency off. Record the results in `docs/windows/compatibility.md`.

### 18.4 Testing notes for `docs/testing`

- No Accessibility permission on Windows. Instead, an elevated app is out of reach unless WheelAI
  runs elevated, which it never should.
- `RegisterHotKey` shortcuts *do* fire from injected input, and so does the double-press until
  Rune filters injected keys (§20; checked with `SendInput`). Press keys for real when testing.
- Release builds hide the overlay from capture; use `WHEELAI_CAPTURE=1` with a debug build to
  record it, as on macOS.
- Test in Notepad or the Try it box, not in chats you use.

## 19. Risks

| Risk | Severity | Mitigation |
| --- | --- | --- |
| Most target apps can't be written to without synthetic paste | Critical | D1 guarded R3; Copy fallback; W0 proves it per app |
| Focus doesn't come back after the wheel, or the selection collapses on blur | High | `current()` re-check, Copy fallback, upstream Rune fix; non-activating capsules |
| UIA hangs in a busy app | High | Worker thread, timeouts, never on the UI thread |
| Chromium/Electron don't expose text to a plain UIA client | High | W0 spike; wake-up retry; per-app guidance |
| Unicode unit mismatches in Undo or read-back | High | Text comparison only; matrix with emoji and Indic scripts |
| Antivirus flags a keyboard-hooking, clipboard-using, UIA-reading app | High | Signing, hook only while needed, Defender submission, no network but GitHub and the providers |
| SmartScreen or Smart App Control blocks installs | High | D4: SignPath Foundation signing from the first public release; documented guidance |
| Codex's MXC sandbox is missing (before 24H2) or blocked by policy | High | D6: Codex shows why and stays off; Copilot still available |
| Switching off every enabled Codex feature also turns off `prefer_mxc` on Windows | High | D6: WheelAI selects MXC with `windows.sandbox`, not the feature flag; WheelAI gives Codex no tools and refuses any tool event either way |
| Provider binaries aren't Authenticode-signed | Medium/high | D6: blocked; GitHub release attestations as a follow-up |
| Ctrl+Space conflicts | Medium | D2 detection and alternative |
| Rune pre-release changes | Medium | Pin; upstream fixes; CI on both systems |
| Clipboard formats lost on restore | Medium | Refuse R3 when the clipboard can't be round-tripped |
| Corporate lockdown (AppLocker, proxy, Run key policy) | Medium | Documented; fails with clear messages |
| Low-level hook removed silently | Medium | Re-register; upstream dedicated thread |

## 20. Rune changes to propose upstream

Each is small and Windows-only. Until a new pin is reviewed, WheelAI carries the workaround.

| Change | Where in Rune | WheelAI workaround meanwhile |
| --- | --- | --- |
| Double-press hook ignores `LLKHF_INJECTED` events, as Rune's shortcut-inhibit hook already does | `rune-shell/src/shortcuts/windows.rs:95-103` | None needed for WheelAI's own paste (no Shift); document the risk |
| `OverlayHandle::release_keys` on Windows gives the foreground back to the window that had it before `request_keys` | `rune-host/src/overlay/keys.rs:93-97`, `platform/win32/overlay_window.rs` | `return_keys()` calls `SetForegroundWindow(hwnd_src)` |
| Re-register hotkeys on keyboard-layout change (`WM_INPUTLANGCHANGE`) | `rune-shell/src/shortcuts/windows.rs:220-226` | Re-install shortcuts when the layout changes |
| Run the low-level keyboard hook on its own thread | same file | Re-register every 60 s and on resume |
| Scale tray bitmaps to `SM_CXSMICON` when no exact size is given | `rune-shell/src/tray/win32.rs:132-160` | Provide 16/20/24/32 px |
| Report whether `system_material` was applied | `rune-el/src/el/backdrop.rs` | Infer from the OS build and transparency preference |

Moving the Rune pin means re-running every check on both systems, a snapshot review and the W1/W3
manual cases.

## 21. Docs to update

**Done.** Kept as the list the plan set; [docs/README.md](../README.md) says which documents are
kept current now.

Update these as each phase ships (AGENTS.md: keep docs current):
- **README.md:** platform badge ("macOS 13+ · Windows 11"); Windows install (PowerShell line,
  setup.exe); Windows keycaps where shortcuts are mentioned; requirements.
- **CONTRIBUTING.md:** Windows setup (rustup MSVC, Visual Studio Build Tools, Windows SDK),
  running the Windows ignored tests, the Codex live probe in PowerShell
  (`$env:WHEELAI_PROBE='codex'; cargo test -p wheelai-ai live_probe -- --ignored --nocapture`),
  bug reports ask for the OS and version.
- **docs/architecture/README.md:** the Windows section, rewritten from §4–§7; identifiers (§14.7);
  the `os.rs` table; the Windows tray and first-run notes.
- **docs/testing/README.md:** §18.4 notes; Windows snapshot commands; manual matrix pointer.
- **docs/release/README.md:** Windows job, assets, signing secrets, `install.ps1`, checking a
  Windows release (`Get-AuthenticodeSignature`, `Get-FileHash`).
- **docs/windows/compatibility.md** (new in W0): the per-app table.
- **docs/product/WheelAI_PRD_v0.4.md:** D1–D12 are recorded in §18; keep them in step if one is
  revisited.
- **SECURITY.md:** Windows reach (no elevated apps, terminals refused, clipboard handling).
- **.github/ISSUE_TEMPLATE/bug_report.yml:** "macOS version" → "OS and version"; "Press
  Control-Space" → "Press your WheelAI shortcut".

## Sources

All checked on 18 December 2026.

**UI Automation**
- [ITextRangeProvider](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcore/nn-uiautomationcore-itextrangeprovider)
- [ValuePattern.SetValue](https://learn.microsoft.com/en-us/dotnet/api/system.windows.automation.valuepattern.setvalue)
- [Text and TextRange control patterns](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-implementingtextandtextrange)
- [Automation element property IDs](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-automation-element-propids)
- [UI Automation security](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-securityoverview)
- [GetGUIThreadInfo](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getguithreadinfo)

**App families**
- [Chrome: Windows UIA support](https://developer.chrome.com/blog/windows-uia-support-update)
- [Electron accessibility](https://www.electronjs.org/docs/latest/tutorial/accessibility)
- [Word custom UIA patterns](https://learn.microsoft.com/en-us/office/uia/word/wordcustompatterns)
- [VS Code accessibility](https://code.visualstudio.com/docs/configure/accessibility/accessibility)

**Input**
- [RegisterHotKey](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey)
- [LowLevelKeyboardProc](https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelkeyboardproc)
- [KBDLLHOOKSTRUCT](https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-kbdllhookstruct)
- [Keyboard shortcuts in Windows](https://support.microsoft.com/help/12445)

**Windows and display**
- [Extended window styles](https://learn.microsoft.com/en-us/windows/win32/winmsg/extended-window-styles)
- [SetWindowDisplayAffinity](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity)
- [High DPI](https://learn.microsoft.com/en-us/windows/win32/hidpi/high-dpi-desktop-application-development-on-windows)
- [DWMWINDOWATTRIBUTE](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute)

**System settings, tray and startup**
- [SystemParametersInfo](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-systemparametersinfow)
- [UISettings](https://learn.microsoft.com/en-us/uwp/api/windows.ui.viewmanagement.uisettings)
- [Apply Windows themes](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/ui/apply-windows-themes)
- [Notification area](https://learn.microsoft.com/en-us/windows/win32/shell/notification-area)
- [Run and RunOnce keys](https://learn.microsoft.com/en-us/windows/win32/setupapi/run-and-runonce-registry-keys)
- [StartupTask](https://learn.microsoft.com/en-us/uwp/api/windows.applicationmodel.startuptask)

**Signing and distribution**
- [Code signing options](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)
- [SmartScreen reputation](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation)
- [Choose a distribution path](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/choose-distribution-path)
- [MSIX auto-update](https://learn.microsoft.com/en-us/windows/msix/app-installer/auto-update-and-repair--overview)
- [winget](https://learn.microsoft.com/en-us/windows/package-manager/winget/)

**Apps and processes**
- [KNOWNFOLDERID](https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid)
- [IShellItemImageFactory](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nn-shobjidl_core-ishellitemimagefactory)
- [GetApplicationUserModelId](https://learn.microsoft.com/en-us/windows/win32/api/appmodel/nf-appmodel-getapplicationusermodelid)

**Providers**
- [Codex Windows sandbox](https://learn.chatgpt.com/docs/windows/windows-sandbox)
- [Codex non-interactive mode](https://learn.chatgpt.com/docs/non-interactive-mode)
- [Codex README](https://raw.githubusercontent.com/openai/codex/main/README.md)
- [Install Copilot CLI](https://docs.github.com/en/copilot/how-tos/set-up/install-copilot-cli)
- [Run Copilot CLI programmatically](https://docs.github.com/en/copilot/how-tos/copilot-cli/automate-copilot-cli/run-cli-programmatically)
- [Copilot CLI README](https://raw.githubusercontent.com/github/copilot-cli/main/README.md)
- [Antigravity CLI](https://antigravity.google/docs/cli)

**Haptics and OS lifecycle**
- [Windows haptics](https://learn.microsoft.com/en-us/windows/apps/develop/input/haptics)
- [Windows 10 Home and Pro lifecycle](https://learn.microsoft.com/en-us/lifecycle/products/windows-10-home-and-pro)
- [Extended Security Updates](https://www.microsoft.com/en-us/windows/extended-security-updates)

**Rune** (pinned `a2945c9`, read from source)
- Overlays: `rune-host/src/overlay*`, `platform/win32/*`
- Shortcuts and tray: `rune-shell/src/shortcuts/windows.rs`, `tray/win32.rs`
- Login item: `login_item/windows.rs`
- Haptics: `rune-host/src/haptics.rs`
- System material: `rune-el/src/el/backdrop.rs`
- Preferences: `rune-host/src/platform/preferences*.rs`
