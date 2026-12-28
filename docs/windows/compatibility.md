# Windows compatibility

How the Windows app stands against [the plan](README.md): what was checked, where the build
departs from the plan, and the per-app table still to fill in by hand. Update it whenever a
Windows test is run or a decision changes.

Windows ships with macOS as a full release, from 1.0.0. A push to `main` that changes the app
releases a setup.exe and zip for x64 and arm64 alongside macOS. They're unsigned until the signing
secrets are set, so SmartScreen warns.

## Checked so far

Checked on Windows 11 build 26300, x64, on 19 December 2026.

| What | Result |
| --- | --- |
| `cargo fmt`, `clippy -D warnings`, `test`, `build` (Windows) | Pass |
| `cargo clippy --target aarch64-apple-darwin` (macOS code still compiles cleanly) | Pass |
| `fixture_round_trip` against a WPF `TextBox` | Pass: capture, replace through paste, read-back, Undo |
| `fixture_round_trip` against a WinForms `TextBox` | Refused with "Select text in an editable field": WinForms has no `TextPattern`, so it fails closed |
| `live_probe` (`WHEELAI_PROBE=1`) with Codex 0.179.0 and Copilot 1.0.129 | Pass |
| Codex 0.147 | Refuses `windows.sandbox="mxc"`; WheelAI leads the user to update Codex |
| Codex signer | `OpenAI OpCo, LLC` (WinGet `OpenAI.Codex`) |
| Copilot signer | `GitHub, Inc.` (WinGet `GitHub.Copilot`); the Microsoft-signed VS Code Copilot shim is refused |
| Copilot sign-in | Token kept in Windows Credential Manager |
| Prefs file as a junction | Refused as "Unsafe preferences file" (`junction_refused`) |
| Snapshots of every scene | Render on D3D12; reviewed in light and dark |
| Contrast themes (Aquatic, Desert, Dusk, Night sky) | Text, links and states keep WCAG contrast (`contrast_themes_keep_wcag_contrast`) |
| `cargo build --target aarch64-pc-windows-msvc` | All code compiles; linking needs the ARM64 MSVC tools (present on CI runners) |
| `rune bundle` setup.exe, double-clicked | Installs to `%LOCALAPPDATA%\Programs\WheelAI`, Start menu shortcut, Uninstall entry; launches |
| `--uninstall` | Removes the files, shortcut, Uninstall entry and Open at login; keeps preferences |
| `install.ps1` (Windows PowerShell 5.1, local server) | Installs, reinstalls over a running copy, refuses a wrong checksum |
| Double Right Shift sent with `SendInput` | Fires Rephrase: Rune doesn't filter injected double-presses yet (plan §20) |
| Electron web content (VS Code 1.151 webview) to a plain UIA client | Exposed with no screen reader running; no extra wake-up needed |

## Where the build departs from the plan

- **Floating button:** the front app's selection is polled at most every 250 ms on the UIA worker,
  not driven by UIA events. The main thread never waits on another app.
- **Writing:** R1 (`EM_REPLACESEL`) for the `Edit`, `RichEdit20W`, `RICHEDIT50W` and
  `RichEditD2DPT` window classes; if R1 visibly didn't happen, or for any other control, R3 (paste
  and read back). R2 (`ValuePattern.SetValue`) is left out: it replaces the whole value, and R3
  already covers those fields.
- **Held modifiers:** WheelAI waits up to 500 ms for Ctrl, Shift, Alt and Win to be released before
  pasting. If they're still held, it reports "This app didn't take the edit" and doesn't paste.
- **Clipboard:** if the clipboard's contents can't be saved and restored, WheelAI doesn't paste.
  It offers Copy instead.
- **Formatting:** formatted text is read with a guarded Ctrl+C on the checked selection and pasted as
  `HTML Format`. Written to match the macOS build, whose results are in
  [docs/testing](../testing/README.md#formatting-app-by-app). **Not tried on Windows yet:** Teams,
  Outlook, Word and the browsers need a round by hand, with Undo.
- **Overlay focus:** Rune's panel window is made non-activating, and the shortcut's key-up is
  given back to the source app, so the selection survives.
- **Store (UWP) apps** that don't expose a `TextPattern` fail closed.
- **Document length:** there's no whole-document length check; only the selection's size is
  limited.
- **VS Code:** instead of a paging rule, a guard. VS Code's editor (and Monaco in web apps) shows
  assistive apps a long selection with "…" in place of the middle. If the field is Monaco's (DOM
  class `inputarea` or `native-edit-context`) and the read has "…", WheelAI refuses with "Select
  a shorter passage". A real "…" in a VS Code selection is refused too. The same guard runs on
  macOS, which had the same gap.
  - Checked on VS Code 1.151: with `editor.accessibilitySupport` "off", or "auto" with no screen
    reader, the editor shows assistive apps none of its text and no selection: an empty field,
    which Chromium fills with the field's own label ("The editor is not accessible at this
    time…"), or in Safari the word `vscode-placeholder`. When Monaco's field shows only that,
    WheelAI says "In VS Code, set Editor: Accessibility Support to on" instead of "Select some
    text first". With "on" a rewrite works end to end. In extension
    webviews, a `textarea` and a `contenteditable` with `role="textbox"` (as chat boxes use) are
    rewritten through paste; a bare `contenteditable` with no role shows as a Group and is
    refused.
- **WinForms `TextBox`:** unsupported. It refuses, as above.
- **Providers:** only the makers' signed builds from their installers or WinGet are found. npm
  copies are refused. Codex needs Windows 11 24H2 or later for MXC.
- **ChatGPT sign-in:** shared code, **not built or tried on Windows yet**: the browser's
  return to WheelAI, and the sign-in in Credential Manager.
- **Revocation:** if Windows can't reach the revocation servers, the signature check fails and
  the provider is refused.
- **Never use in:** apps come from the shell's AppsFolder and are matched by package family (Store
  apps) or executable name. Browser web apps (`chrome_proxy.exe`, `msedge_proxy.exe`) and WheelAI
  itself are left out.
- **Shortcuts:** with a Chinese, Japanese or Korean input method, first run offers to move the
  wheel to Ctrl+Shift+Space. The binding changes only when the user accepts. Shortcuts re-register
  when the keyboard layout changes.
- **Open at login:** offered only when `wheelai.exe` runs from `%LOCALAPPDATA%\Programs\WheelAI\`,
  and turned on there when the first run ends.
- **Exe resources:** done ahead of W5. `build.rs` embeds the icon, version info and the manifest;
  Rune embeds none of them by itself.
- **Identifiers:** `app.wheelai.desktop` is the AppUserModelID, the single-instance name and the
  Uninstall key, so they all match what Rune's installer writes.
- **Updates:** the updater stages the new zip in `%LOCALAPPDATA%\Programs\.WheelAI-update` and hands
  it to Rune's installer (through `--update` in `setup.rs`), which closes WheelAI, swaps the files
  and relaunches it, instead of a rename-swap of its own. If that fails, the old one is reopened. An unsigned install accepts an unsigned
  update (so the unsigned preview can update); a signed install only accepts an update signed by
  the same publisher.
- **`install.ps1`:** installs only to `%LOCALAPPDATA%\Programs\WheelAI` (no `WHEELAI_DIR`), because
  Open at login and updates rely on that place.
- **Code signing:** built into the release job, used once the `WINDOWS_SIGNING_CERT` and
  `WINDOWS_SIGNING_PASSWORD` secrets exist; until then the job warns and ships unsigned.

## Per-app table

To fill in by hand with the [§15 scenarios](app.md#15-scenarios). "Not yet" means not yet tested
by hand.

| App | Read | Write rung | Undo | Floating button | Notes |
| --- | --- | --- | --- | --- | --- |
| Notepad (Windows 11) | Not yet | R1 expected (RichEditD2DPT) | Not yet | Not yet | |
| A classic Win32 `Edit` control | Not yet | R1 expected | Not yet | Not yet | |
| WPF `TextBox` (fixture) | Yes | R3 | Yes | Not yet | Automated check passes |
| WinForms `TextBox` (fixture) | Refused | n/a | n/a | n/a | Unsupported |
| WinUI 3 `TextBox` | Not yet | Not yet | Not yet | Not yet | |
| Word | Not yet | Not yet | Not yet | Not yet | |
| Outlook classic and new | Not yet | Not yet | Not yet | Not yet | |
| Teams | Not yet | Not yet | Not yet | Not yet | |
| Slack | Not yet | Not yet | Not yet | Not yet | |
| Chrome | Not yet | Not yet | Not yet | Not yet | |
| Edge | Not yet | Not yet | Not yet | Not yet | |
| VS Code 1.151 | Yes with `editor.accessibilitySupport` "on"; "off" says to turn it on | R3, read again after 250 ms | Not yet | Not yet | Editor, webview `textarea` and `role="textbox"` checked with a real Rephrase; terminal refused; elided long selections refused (`monaco.rs`) |
| Windows Terminal, PowerShell, cmd | Refused | n/a | n/a | n/a | Terminals are always refused |
| An elevated app | Refused | n/a | n/a | n/a | Unless WheelAI runs elevated, which it shouldn't |

## Kinds of text on the Insights page

`wheelai-core/src/kinds.rs` maps app ids to kinds of text. On macOS, these bundle IDs were read
from real installs on 22 December 2026: Mail, Outlook, Word, PowerPoint, OneNote, Notes,
TextEdit, Stickies, Messages, WhatsApp, Discord, Teams, Webex, Zoho Mail, ChatGPT
(`com.openai.codex`), Claude, VS Code, GitHub Desktop, Safari, Brave and Safari web apps. The rest,
and every Windows id (executable names and Store package families), come from the makers'
published ids and are still to be checked on a real install. An id that turns out wrong only
puts that app under Other.

## Still to check

- What was added after 1.0, by hand on Windows 11: the wheel with Add and Search, the Create
  action dialog, editable prompts, the Insights page, the AI logos, the tray menu on a left click, and
  hiding the tray icon (L21–L23).
- The bubble in its own window at the bottom of the mouse's screen: above the taskbar, shown and
  auto-hidden, and that Undo, Cancel and Copy result leave typing in the person's app.
- The bubble sliding in from the bottom or top and back, with and without Animation effects.
- Dragging the bubble to the bottom, the top and another screen, also with the taskbar at the top:
  the outlines line up with where it lands, and the app below keeps the foreground.
- An update's progress in the bubble, the tray menu and Settings.
- Each Windows id in the kinds table, on a real install, with the app showing under its kind.
- Windows 11 arm64, 22H2, and two monitors at different scales.
- 100 %, 150 % and 200 % scaling; a contrast theme; Animation effects and Transparency off.
- Tamil and Chinese input methods; AltGr layouts.
- Narrator on every page.
- 100 cancels and quitting mid-request leave no `codex.exe` or `copilot.exe` in Task Manager.
- A real update from one release to the next (U1–U7), signed and unsigned.
