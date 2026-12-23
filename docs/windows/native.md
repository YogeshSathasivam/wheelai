# WheelAI for Windows: native integration

Sections 5–9 of the [Windows plan](README.md): reading the selection, writing the result, the
overlay, shortcuts and the app's lifecycle. Section numbers (§) are shared across the plan's three
files; sources are listed in the [overview](README.md#sources).

## 5. Reading the selection (UI Automation)

### 5.1 What UIA can and can't do

- **Reading** works through `TextPattern`:
  - `GetSelection` returns the selected ranges; a degenerate range at the caret means nothing is
    selected, and several ranges mean a disjoint selection.
  - `GetText` reads a range; `Move` and `MoveEndpointByUnit` widen it; `Select` selects it.
- **Writing:** UIA has **no** method that writes text into a range. The only write is
  `ValuePattern.SetValue`, which replaces the control's whole value. Microsoft's own sample says
  multi-line edit and document controls need simulated input.
- **Password fields:** `UIA_IsPasswordPropertyId` marks protected content, and reading the Value of
  such an element may fail.
- **Reach:** a medium-integrity process can't reach an elevated app's UI (UIPI). `uiAccess` lifts
  that, but only for assistive technology, and Microsoft says not to use it otherwise. WheelAI
  won't use it.

### 5.2 The capture sequence (mirrors macOS `focus()` and `capture()`)

Each step either continues or stops with the message shown. Messages that already exist are
reused word for word.

| # | Step | Refusal message |
| --- | --- | --- |
| 1 | `GetForegroundWindow` → owning process ID. It's WheelAI's own process → refuse with no UIA call | "Select text in another app" |
| 2 | The foreground process is elevated or inaccessible: `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` plus a token elevation check fails or says elevated | "WheelAI can't reach apps running as administrator" (new) |
| 3 | The process is a terminal: window classes `ConsoleWindowClass` or `CASCADIA_HOSTING_WINDOW_CLASS`, or exe `WindowsTerminal.exe`, `OpenConsole.exe`, `conhost.exe` | "WheelAI doesn't edit terminals" (new) |
| 4 | Exclusions: the display name, package family name or exe file name matches an entry, case-insensitive and trimmed | "WheelAI is off in this app" |
| 5 | `GetFocusedElement` on the worker. Its top-level window (`GetAncestor(…, GA_ROOT)` of the nearest element with a native handle) must be the foreground window. Comparing windows rather than process IDs handles UWP apps hosted in `ApplicationFrameHost.exe` | "Cannot verify source" |
| 6 | `CurrentIsPassword`, or a Win32 `Edit` with `ES_PASSWORD` | "Password fields are never read" |
| 7 | The control type must be Edit or Document, and the element must support `TextPattern`. Anything else fails closed | "Select text in an editable field" |
| 8 | `CurrentIsEnabled` | "Select text in an editable field" |
| 9 | `GetSelection`: exactly one range | Zero or degenerate: "Select some text first". Several: "Select one passage" (new) |
| 10 | `GetText(20001)`, normalized with `plain()`. Empty → "Select some text first"; over 20,000 → "Select a shorter passage"; then `validate_text` | as shown |
| 11 | Context: clone the range and move each end out by 32 characters, as macOS `around()` does. Read the document length only when `DocumentRange` is at most 200,000 characters; otherwise rely on the context | — |
| 12 | Writable: the `ValuePattern` is not read-only, *or* the `IsReadOnly` text attribute on the selection is false. Unknown counts as read-only, which offers Copy | — |
| 13 | Record the source: foreground window handle, process ID, element runtime ID (`GetRuntimeId`), window class, the write rung that applies (§6.2), selection text and context | — |

The new messages follow the house style: short, with no blame and no jargon. "Cannot verify
source" is already used on macOS; keep it.

### 5.3 `current()`: is the source still the same?

True only if all of these hold:
- the foreground window is unchanged;
- the focused element's runtime ID is unchanged;
- the selection (or, after a write, the recorded range) reads the same normalized text;
- the context before and after still matches.

Any timeout counts as false. This is what `Transaction::begin`, `apply`, `restore` and the
`tick` cancel check rely on.

### 5.4 Terminals and other places that run what you paste

Pasting text that contains a newline into a terminal runs it as a command. That breaks
"never send messages or simulate Enter" just as surely as pressing Enter would. Rules:
- **Always refuse terminals (step 3)**, whatever the exclusion list says, and say why.
- Also refuse elements whose `TextPattern` range is read-only and whose window class is a console
  host, even inside other apps (for example, the VS Code integrated terminal exposes its xterm
  buffer as a Document).
- The same risk exists on macOS (Terminal, iTerm). Decision **D10**: add the same refusal there,
  so the rule is shared and documented once.

### 5.5 Chromium, Electron and WebView2 apps

Teams, Slack, new Outlook, VS Code, Chrome and Edge are most of the target matrix (PRD §13).
- Chrome 138 and later use native UIA by default (Edge co-developed it). Before that, Chromium
  translated MSAA/IA2 to UIA.
- Web content only gets an accessibility tree once assistive technology is detected. Whether a UIA
  client's first query is enough to switch it on: yes for Electron (VS Code 1.151, checked);
  Chrome and Edge **(verify)**.
- **Plan:** treat the first capture in a Chromium-family process as "waking":
  - if the focused element is the bare `Chrome_RenderWidgetHostHWND` pane with no `TextPattern`,
    retry for up to 1.5 s (30 × 50 ms), as the macOS `reveal()` does after setting
    `AXManualAccessibility`;
  - remember woken process IDs (at most 64);
  - the floating-button path never waits (as on macOS).
- **If a query alone doesn't wake it,** WheelAI says how to turn on the app's accessibility
  support. Built for VS Code, whose editor shows nothing with `editor.accessibilitySupport` off:
  "In VS Code, set Editor: Accessibility Support to on" (`monaco.rs`, both systems). Chrome's
  `chrome://accessibility` hint isn't built. WheelAI never launches apps with
  `--force-renderer-accessibility`.
- VS Code exposes the editor text in pages, so the selection may only be partly exposed: past two
  pages, or past 1,000 characters until it detects a screen reader, the middle becomes "…".
  Built as a guard (`wheelai-platform/src/monaco.rs`, both systems): if the field has Monaco's DOM
  class (`inputarea` or `native-edit-context`) and the read contains "…", refuse with "Select a
  shorter passage". If it shows no text, only its own label or only `vscode-placeholder`, say
  how to turn on accessibility support, as above.

### 5.6 The floating button without polling another process every 125 ms

On macOS `tick` calls `marker()` every 125 ms. Doing the same over UIA would mean constant
cross-process calls. Instead:
- The worker subscribes to `UIA_AutomationFocusChangedEventId` and to
  `UIA_Text_TextSelectionChangedEventId` on the focused element.
- On either event, it rebuilds the marker: steps 1–10 with no Chromium wait. That gives
  `Marker { hwnd, runtime_id, start_offset_hint, len }`.
- It publishes the marker into an `ArcSwap`/mutex slot. `marker()` reads that slot.
- A safety poll every 500 ms catches providers that raise no events.
- `dragging()`: `GetAsyncKeyState` for the left, right and middle buttons (which handles swapped
  buttons), checked on the UI thread. It's cheap.

The suppression rules stay as they are:
- show after `delay_ms` of a stable marker;
- hide when the marker changes;
- a dismissed button stays away until the marker changes;
- no button while paused, recording or before onboarding is done.

### 5.7 Text details

| Topic | Rule |
| --- | --- |
| Line endings | Read: `plain()` already maps `\r\n`, `\r`, U+2028 and U+2029 to `\n`. Write: classic Edit, RichEdit and the clipboard get `\r\n`; ValuePattern gets the control's own style, as read in its current value |
| Units | UIA "Character" units are defined by each provider and may not be UTF-16 code units. Never do offset arithmetic across providers; always confirm by comparing text. Test emoji, ZWJ sequences, Tamil, Devanagari, Arabic and CJK (PRD §13) **(verify per family)** |
| Limits | Same as macOS: 10,000 characters to the provider (`validate_text`), 20,000 UTF-16 units of selection |
| Rich text | Plain text in and out. In Word, pasted plain text takes the formatting of where it lands; mixed formatting inside the selection is lost (best effort, PRD §13). Word paragraphs only, not tables, fields or content controls **(verify)** |
| Disjoint selections | Refused (step 9) |
| IME composition in progress | Not detectable across processes. The read-back check catches a mismatch; test it with the Chinese, Japanese and Korean IMEs |

## 6. Writing the result and Undo

### 6.1 Why a ladder

macOS writes with an AX set, then falls back to pressing the app's own **Paste** menu item, and
never synthesizes keys. Windows has no general way to write to a range, and modern apps have no
menu-bar Paste item that UIA could invoke. So Windows uses the most direct safe method each
control supports, and checks the result every time.

### 6.2 The ladder, first rung that applies

| Rung | When | How | Native Ctrl+Z | Notes |
| --- | --- | --- | --- | --- |
| **R1 Edit message** | The focused window's class is `Edit`, `RichEdit20W`, `RICHEDIT50W` or `RichEditD2DPT` (Notepad, WordPad, many Win32 dialogs, older apps) | `SendMessageTimeout(EM_SETSEL)` back to the recorded selection if needed, then `EM_REPLACESEL` with `fCanUndo = TRUE` | Yes | Not keyboard input. Messages below `WM_USER` are marshalled across processes for system classes **(verify: EM_REPLACESEL on RichEditD2DPT in Windows 11 Notepad)**. UIPI blocks elevated targets, which step 2 has already refused |
| **R2 Whole value** | An Edit control type with a writable `ValuePattern`, `DocumentRange` text equal to the `ValuePattern` value (so the prefix and suffix are known exactly), at most 20,000 units, *and* the window class or family is on a tested allow-list (WinUI/WPF single-line TextBox, Chromium `<input>`) | `SetValue(prefix + result + suffix)`, then re-select the inserted range with `TextPattern.Select` | Usually lost | Replaces the whole field, so it's limited to small single-line fields. Does Chromium raise its `input` events on SetValue, so the web app sees the change? **(verify)** |
| **R3 Paste** | Everything else that is writable: Chromium/Electron `contenteditable` and `textarea`, Word, Outlook, WinUI/WPF multi-line | Clipboard plus a synthesized **Ctrl+V**, guarded (§6.3, D1) | Yes (it's an ordinary paste) | The only way to reach Teams, Slack, Outlook and Word |
| **Copy** | Not writable, or no rung applies | `Mode::Copy(result)`: "Copied. Paste it with Ctrl+V." | — | Never pastes blind |

With R3 (D1), Teams, Slack, new Outlook, Chrome rich editors and Word are edited in place, as on
macOS, where the same last resort is a clipboard paste through the app's own Paste menu item.

### 6.3 Guarded paste (R3)

It runs only after `current()` is true at the write boundary, and only while all of these hold:
1. **Foreground and focus:** the source window is foreground and its focused element's runtime ID
   is the captured one. Our overlay has given the foreground back (§7.1).
2. **Keys up:** no modifier key is held down physically (`GetAsyncKeyState` for Shift, Ctrl, Alt
   and Win). Otherwise wait up to 500 ms, then fail with "This app didn't take the edit".
3. **Clipboard staging:**
   - save the current clipboard: text, HTML, RTF, images and files through Rune's clipboard
     formats, plus the sequence number (`GetClipboardSequenceNumber`);
   - write `CF_UNICODETEXT` (with `\r\n` line endings), plus
     `ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory = 0` and
     `CanUploadToCloudClipboard = 0`, so Win+V history and cloud sync don't keep it. Rune already
     supports these formats;
   - record the new sequence number.
4. **Inject:** one `SendInput` call with exactly four events: Ctrl down, V down, V up, Ctrl up.
   - Never Enter, Tab, Shift or anything else.
   - The keys are virtual keys, so the keyboard layout doesn't matter.
   - Our own hook ignores them (§8.3).
5. **Settle:** poll the read-back (§6.4) for 1.5 s, 4 s for long text or 8 s for formatted text, as
   on macOS. Once it shows, check
   again 250 ms later (up to 8 more polls) that the result stayed: some editors, VS Code among
   them, finish a paste asynchronously and can still drop it. If it's gone, the paste is
   unconfirmed.
6. **Restore the clipboard** only if the sequence number still matches what we wrote. Otherwise the
   user copied something meanwhile, so leave it alone.
   - The field changed, but not into the edit → "Check your text" (same as macOS).
   - Paste not taken → "This app didn't take the edit", and leave the result on the clipboard, since
     the paste may still be on its way.
7. **Formats that can't be saved** (delayed rendering, private formats): if the clipboard holds a
   format we can't round-trip, the restore would lose data, so say so and take the safe path:
   "Copied the result instead. Your clipboard had something WheelAI can't put back." The paste
   never happens. **(verify how often this shows up: Office copies, Explorer file copies)**

**Formatted text.** The same guard presses Ctrl+C on the captured selection, reads `HTML Format` and
puts the clipboard back at once. The edit goes on the clipboard as `HTML Format` with
`CF_UNICODETEXT`, and Undo pastes the app's own copy. Terminals never get either key.

### 6.4 Read-back verification (mirrors macOS `shows()`)

After any rung:
- Take the selection or caret range.
- Build the expected range: for R1 and R3, the caret is at the end of the inserted text; for R2,
  use the range just selected. Widen the start by the result's length, checked by text and not by
  units.
- It must hold the result's words, and the 32-character context on each side must still match the
  captured context. Spacing, list numbers and quote style may differ, since apps report them their
  own way (`wheelai-core/src/same.rs`).
- If no range reads as the edit alone, the whole field must read as before with only the edit
  changed.

Only then is the edit confirmed, `Transaction::apply` succeeds and the Done capsule shows.

### 6.5 Undo

`Undo::restore` → `Snapshot::replace(original)`:
1. `current()` against the *inserted* text and context; any change means "Text changed. Original
   kept." (the existing rule; newer edits survive).
2. Select the inserted range with `TextPattern.Select` (or `EM_SETSEL` for R1), then read the
   selection back.
3. Use the same rung that did the edit, and run the same read-back check on the original.

The PRD prefers native Ctrl+Z where it's supported and tested: R1 and R3 leave a native undo step,
so Ctrl+Z works in those apps as well. The capsule's Undo stays the canonical path because it
checks first.

### 6.6 The `writable` decision and the Copy path

`writable()` is false when the field is read-only or unknown, or when no rung applies. Then
`finish` shows `Mode::Copy(answer)`. If `apply` fails, it
shows `Mode::Failed(e, answer)` with **Copy result**, as today. Nothing is ever pasted without a
check passing first.

## 7. The overlay: focus, placement, look

### 7.1 The focus model (the main framework gap)

Rune creates a `KeyPolicy::OnDemand` overlay *without* `WS_EX_NOACTIVATE` on Windows:
- a click or `request_keys` activates WheelAI and takes the foreground from the user's app;
- `release_keys` does nothing on Windows;
- Rune never gives the foreground back.

On macOS the NSPanel takes keys without activating the app, and `return_keys()` re-orders the panel.

The plan for Windows:

| Overlay state | Key policy | Why |
| --- | --- | --- |
| Floating button, busy, Done, Copy and message capsules | `KeyPolicy::None` (non-activating) | Clicking Undo, Cancel, Copy or the button mustn't take the user's caret away |
| Wheel and list (Picking) | Takes keys (`request_keys`) | Arrows, 1–9, Tab, Enter, Esc and typed letters (which open Search) must reach the wheel |
| A message the wheel shortcut opened instead of the wheel ("Select some text first") | Takes keys until any key closes it | The person expects the wheel: Enter or a digit must not reach the app and replace the selection |
| Search and the Translate language search | Takes keys | The person types into the overlay |

The flow:
- **Capture:** record the foreground window `hwnd_src`.
- **Picking:** `request_keys`. The hotkey message (`WM_HOTKEY`) counts as the last input, so
  Windows lets WheelAI take the foreground **(verify, including the double-press hook path)**. If it
  can't, the wheel still opens, without keys: a click works and Esc doesn't. Show the hint "Click an
  action".
- **Leaving Picking:** `release_keys()`, then `wheelai_platform::return_keys()`. On Windows, if
  WheelAI is still foreground, that calls `SetForegroundWindow(hwnd_src)`. While it's foreground
  it's allowed to hand the foreground on. Then wait up to 200 ms for `GetForegroundWindow ==
  hwnd_src` and for the focused element's runtime ID to match.
- **If focus didn't come back,** `current()` is false, so the edit doesn't happen ("Text changed.
  Original kept."), and the result is offered with Copy result. No guessed destination ever.
- **Selection survives deactivation:** Win32 edits keep the selection range (only its highlight
  may hide), and Chromium keeps the textarea and `contenteditable` selection on blur. Both
  **(verify per family)**. Because `current()` re-reads the selection after focus returns, an app
  that collapses the selection on blur fails safely rather than editing the wrong text.
- **Upstream:** have Rune's Windows `release_keys` restore the previous foreground window itself
  (§20). Until that lands, WheelAI does it in `return_keys()`.

### 7.2 Placement

Keep the macOS behaviour: `DisplayTarget::UnderPointer` with `OverlayPlacement::AtPointer`
(offsets −220, and −196 for the floating button).
- Rune clamps it to the monitor's work area, so it stays clear of the taskbar, and uses that
  monitor's DPI.
- Placing it at the selection (`GetBoundingRectangles` / `GetGUIThreadInfo`) would be a change for
  both systems, not a Windows-only difference. Keep it as a later shared improvement. Rune's `Rect`
  placement is only exact across monitors of different DPI when they share a scale.

### 7.3 Look

- `glass()` uses `system_material(SystemMaterial::Popover)` plus a translucent fill.
  - On Windows that needs Rune's off-by-default **`windows-system-material`** feature. Enable it
    for Windows in `crates/wheelai/Cargo.toml`.
  - It gives Acrylic on Windows 11 build 22000 and later, through the GPU DirectComposition path,
    with transparency on and no Battery Saver, high contrast or RDP.
- **Fallback:**
  - Where the material isn't drawn, the translucent fill alone would show the desktop through the
    overlay with no blur, and text would be hard to read.
  - So `glass()` uses an opaque card fill when `cx.system_reduced_transparency()` is set, or when
    the material isn't available (**(verify)** whether Rune exposes that; if not, use
    `cx.renderer_kind()` and the OS build).
  - The contrast test covers the fallback colours.
- Corners, border and shadow are drawn by Rune in a transparent window, so they look the same as
  on macOS.
- Hidden from capture: `exclude_from_capture` works on every supported Windows (D3).

## 8. Shortcuts

### 8.1 The default: Ctrl+Space

The PRD and the owner chose Control+Space on macOS. On Windows, Ctrl+Space toggles the Chinese
IME, and apps use it too (VS Code's suggestions, Excel's select column, Visual Studio).
`RegisterHotKey` would take it from all of them without any error.

**Decision (D2):** keep **Ctrl+Space**, as on macOS, and protect people it would hurt:
- At first run and on launch, list the installed input methods (`GetKeyboardLayoutList`). If a
  Chinese, Japanese or Korean IME is installed, propose **Ctrl+Shift+Space** instead, on the first
  run's shortcut step (§11.1), and don't register Ctrl+Space silently.
- If registration fails (`ShortcutError::Conflict`), show the existing "Shortcut unavailable.
  Check permissions or choose another." and open the Shortcuts page, as today.
- The Shortcuts page notes: "Ctrl+Space also triggers suggestions in some apps."

### 8.2 Recording and keycaps

- Keycaps: Ctrl, Alt, Shift and Win as word caps (`caps()` already does this off macOS).
  `show()` gives `Ctrl+Space`. Combined form: "Ctrl + Space".
- `chord()` error: "Use Control, Alt or Command with a key" → "Use Ctrl, Alt or Win with a key"
  (through `os.rs`).
- **Win+key:** `RegisterHotKey` treats Win shortcuts as reserved for the OS, and most fail. Allow
  recording them, and show the conflict message when registration fails.
- **AltGr:** on many European layouts Ctrl+Alt+key is AltGr, which types a character (€, @, {).
  When a recorded Ctrl+Alt chord produces a character on the current layout (`ToUnicodeEx`), warn:
  "This also types “€” on your keyboard."
- **Layout changes:** Rune maps scan codes to virtual keys when a shortcut is registered and
  doesn't re-register when the layout changes. WheelAI re-installs its shortcuts on
  `WM_INPUTLANGCHANGE` (or on the tick, when `GetKeyboardLayout` changes) until Rune does it
  (§20).

### 8.3 Quick Rephrase: double Right Shift

- Rune installs a `WH_KEYBOARD_LL` hook only while a double-press is registered. Good: a hook that
  isn't needed is never installed.
- **Gap:** the hook doesn't check `LLKHF_INJECTED`, so injected input (other tools, or remote
  tools) can trigger or cancel a double-tap. Upstream fix (§20).
  - WheelAI's own Ctrl+V injection contains no Shift, so it can't trigger it today.
- **Gap:** the hook runs on the UI thread. If the hook takes longer than `LowLevelHooksTimeout`
  (at most 1 s since Windows 10 1709), Windows silently removes it. Upstream: move it to its own
  thread.
  - Meanwhile, WheelAI re-registers the double-press every 60 s and when it wakes from sleep, so a
    removed hook comes back.

### 8.4 Hotkeys and the secure desktop

Hotkeys don't fire on the secure desktop (UAC, lock screen or Ctrl+Alt+Del). That's expected,
and nothing needs doing.

## 9. Tray, window and app lifecycle

### 9.1 The tray icon

- Rune draws the tray icon with `Shell_NotifyIcon`, re-adds it when Explorer restarts, and tints a
  template icon white or black to suit the taskbar.
- **Colour (D7):** keep `template(true)`, so the icon is monochrome. That matches Windows 11 and
  stays readable on both taskbars.
- **Sizes:**
  - Rune picks the closest bitmap at or above `SM_CXSMICON` but doesn't resize it.
  - `glyph.rs` draws only 44 px today, which Windows would scale down badly.
  - Draw each of the 11 states at 16, 20, 24 and 32 px (100–200 % scale) and add them with
    `TrayIcon::with_representation`. The wedge hop stays legible at 16 px: make the lit wedge a
    full-opacity block, with the others at 40 %.
- **Clicks:** either button (or Enter on the focused icon) opens the menu, as on macOS. Users
  expected the options there, not the window; **Open WheelAI** is the first of them.
- **Hiding it:** Settings ▸ General ▸ Show in system tray. The Start menu then opens the window,
  and the Run entry's `--login` keeps it closed at sign-in (`tray.rs`, `login.rs`).
- **Menu:** the same items. Windows menus follow dark mode (Rune, 1903+).
- **Overflow:** new tray icons go to the overflow (^) by default. The first run tells people how to
  keep it in view (§11.1).
- The tooltip is unchanged.

### 9.2 The main window

- **Caption:** the standard Windows caption (minimize, maximize, close), with a dark title bar
  under Dark appearance. `titlebar_inset()` is 0, so the sidebar starts at 18 (the code already
  handles this).
- **Backdrop (D12):** the same solid palette as macOS, so the window looks the same on both
  systems and the contrast test holds. No Mica; revisit only if macOS gets a translucent window
  too.
- **Size:** the same 1200×860 logical px to start (Rune is DPI-aware), and the same 1080×780
  floor as macOS: it can grow but not shrink below that, unless the work area is smaller
  (`first_window`, `min_window`).
- **Taskbar:** `.accessory()`, `set_dock_icon` and `.standard_menus()` are macOS only and do
  nothing on Windows (checked in Rune `a2945c9`), so `State::show`, `on_close` and
  `finish_first_run` need no Windows branch. While the window is open it has a taskbar button (the
  Windows counterpart of the Dock icon macOS now shows); when it's closed, WheelAI lives in the
  tray. Set an explicit AppUserModelID (`app.wheelai.desktop`, the same as Rune's installer uses) so taskbar grouping and any future
  notifications are stable.
- **Close (X), Alt+F4:** close the window and keep running, as ⌘W does on macOS. Don't add Ctrl+W:
  it isn't a Windows window convention, and text fields own it in some layouts. The first time, the
  Done step of first run already explains this: "WheelAI keeps running from the taskbar corner."
- **Quit:** in the tray menu and in Settings; Windows has no ⌘Q equivalent to add. Every quit runs
  `on_quit` and so `State::wind_down` (cancel the action, `ai::shutdown`), and Rune runs it on a
  sign-out or shutdown too (`WM_QUERYENDSESSION`, or `WM_ENDSESSION` alone). Windows may end the
  process once the hook returns, so `wind_down` must stay synchronous and finish in well under a
  second: on Windows, `ai::shutdown` closes the Job Objects (§12.3) instead of waiting for
  children to exit.

### 9.3 One instance

macOS keeps a single copy through LaunchServices; Windows does not.
- Enable Rune's single-instance support. A second launch (a Start menu click, or the installer's
  "Launch WheelAI") forwards to the first instance, which opens its window and comes to the front
  (Rune calls `AllowSetForegroundWindow`).
- It's per user and per session, so Fast User Switching gives each user their own WheelAI.

### 9.4 Open at login

- Rune writes `HKCU\…\CurrentVersion\Run`, scoped to the app's ID, and reads `StartupApproved`.
- `login.rs`:
  - `installed()` on Windows: the exe lives in the install folder (§14.2).
  - `RequiresApproval` (turned off in Task Manager or Settings): "Turn WheelAI on in Settings ▸
    Apps ▸ Startup", with an **Open Settings** button that opens `ms-settings:startupapps`.
    `login_item::open_settings` isn't supported on Windows, so use `open_url`.
  - The entry passes `--login`, so WheelAI knows the system started it. With the tray icon hidden,
    an entry from before that is rewritten at the next check.
  - The end of the first run turns it on, unless the person switched it off by then.
  - Never overwrite `StartupApproved`: the person's choice wins.
  - The error text: "macOS didn't change Open at login" → "Windows didn't change Open at login".

### 9.5 Sleep, sessions, Explorer restarts

| Event | Behaviour |
| --- | --- |
| Sleep and resume | Hotkeys survive. Re-check the double-press hook. Cancel a Busy job if the process tree died. Re-check the AI after 4 s (`watch_ai`) |
| Explorer restarts | Rune re-adds the tray icon (`TaskbarCreated`) |
| Lock or user switch | Nothing fires. A pending transaction expires as usual (30 s) |
| Display change or DPI change | Rune handles it (`WM_DPICHANGED`). The overlay re-places on the next show |
| Remote Desktop | Acrylic falls back (§7.3). UIA works inside the session. Selecting text *in the RDP client window* gives no editable element, so refuse |
