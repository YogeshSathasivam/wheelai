# Testing

## Automated

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
```

Tests never read or write your own settings: `scratch_state` in `native_tests.rs` starts WheelAI from a
throwaway folder, and `State::new` has no folder at all under test.

CI runs these on macOS and Windows for every pull request. The updater's test builds two fake
signed apps, publishes one as a local release and checks that a damaged download is refused and a
good one is installed.

To watch the real updater fetch the latest release, with its progress, into a temporary folder on
a Mac (your installed WheelAI isn't touched):

```bash
cargo test -p wheelai -- --ignored --nocapture installs_the_latest_release
```

Some other tests are `#[ignore]` because they edit a real document. `frontmost_round_trip` does what
someone using WheelAI gets: it sends the selection in the app in front to a signed-in AI, puts the
answer in and undoes it. Select some text of your own making and name a phrase in it, so nothing else
is touched. `WHEELAI_TEST_ACTION` picks the action and `WHEELAI_TEST_PAUSE` gives seconds to look:

```bash
WHEELAI_TEST_HOLDS='a phrase' WHEELAI_TEST_PAUSE=5 cargo test -p wheelai frontmost_round_trip -- --ignored --nocapture
```

`frontmost_formatting` rewrites everything in one app's focused field through its formatting, checks it,
undoes it and checks again. It names the app and only touches a field holding the word `QQTEST`, so
type a list with a link, that word and the word "item" into a scratch document, and click into it
while the test waits. `WHEELAI_TEST_PART='first words|last words'` rewrites only from one to the other:

```bash
WHEELAI_TEST_APP=TextEdit cargo test -p wheelai-platform frontmost_formatting -- --ignored --nocapture
```

On Windows, `fixture_round_trip` captures, replaces and restores the selection in whatever app
is in front. Open a WPF or WinUI text box (or Notepad) holding only `WheelAI synthetic draft
80761`, select it, and from a desktop session run:

```powershell
cargo test -p wheelai-platform --locked -- --ignored fixture_round_trip --test-threads=1
```

A WinForms text box refuses with "Select text in an editable field": it offers UI Automation
no text pattern, so WheelAI fails closed there by design.

## Headless snapshots

Each page can be rendered without a window:

```bash
cargo run -p wheelai -- --snap home.png --scene home --theme light --scale 1 --at 1
```

`--snap` works in debug builds; a release build ignores it and opens as usual. The scenes are the
`SCENES` list in `crates/wheelai/src/scenes.rs`:

| Page | Scenes |
| --- | --- |
| Home | `home`; `update-ready` (an update waiting to start); `updated` (the run after it did); `start` (the first run with no AI found); `start-found` (Codex found, signed out); `guide-welcome`, `guide-reach`, `guide-sign-in`, `guide-test`, `guide-test-failed`, `guide-rewrite`, `guide-done` (the setup's other steps); `guide-chatgpt` (its ChatGPT sign-in waiting for the browser); `ready` (after setup); `access` (macOS wants Accessibility again; on Windows it matches `ready`) |
| History | `history` (a few results, one open); `history-warning` (turning it off); `history-empty`; `history-off` |
| Actions | `actions`; `wheel-drag` (one of the wheel's actions being dragged); `create` (the Create action dialog as the wheel's Add opens it); `create-full` (the dialog over a full wheel, refusing a name that's taken); `prompt` (Friendly's rewritten prompt open in the Library); `prompt-translate` (Translate's prompt open) |
| AI | `ai`; `ai-empty` (nothing on the list, Codex found signed out); `ai-search` (searching for "free"); `keys` (pasting a key); `drag` (an AI being dragged); `spent` (Codex out of uses with OpenRouter standing in); `anthropic-signin` (signed out, with an Anthropic key below it); `anthropic-install` (no `ant` installed); `chatgpt` (waiting for the browser, above Codex) |
| Insights | `insights` (sample use); `insights-empty` (nothing counted yet); `insights-off` (counting switched off); `insights-apps` (every app listed and Code's Try › tip open); `insights-no-apps` (Count which apps off) |
| Shortcuts | `shortcuts` |
| Settings | `settings`; `reset` (the warning before Reset); `updating` (an update partway through its download); `apps` (Never use in with its picker open); `skipped` (an app already kept out) |
| About | `about`; `boop` (Orbit's reply to the tenth tap) |

The Library and most of the Insights page are below the fold: render the `prompt` and `insights` scenes
tall with `--size 1200x1900`. Previews open at the window's first size, 1200 × 860; check the
smallest with `--size 1080x780`. `WHEELAI_PREVIEW=linked` fills the AI page with sample accounts.
A preview reads your own preferences, but never saves them. On Windows, run the built
`target\debug\wheelai.exe --snap home.png --scene home` the same way.

The README's picture of the wheel is a preview too, in light and dark. After changing how the wheel
looks, run `scripts/readme-images.sh` on a Mac and commit `docs/images/`.

Debug builds can also render the overlay and play scripted input:

```bash
WHEELAI_CAPTURE=1 WHEELAI_PREVIEW=input target/debug/wheelai \
  --window "WheelAI actions" --script steps.json --at 1 --snap wheel.png --scale 1
```

`input` is Translate's language picker. The other `WHEELAI_PREVIEW` overlay modes are `wheel`,
`list`, `wheel-few` (one action, then Add and Search), `search` (Search with "pro" typed),
`search-empty` (Search before typing, with three of the seven actions off the wheel),
`search-long` (the same with five saved actions, more than fit, so the list scrolls), `busy`,
`busy-long` (waiting a while), `done`, `done-fix`, `done-friendly`, `copy`, `failed`, `message`,
`hint` and `access` (long messages, which wrap onto a second line), `fix` (a message with a
button) and `update` (an update downloading). Any other name shows the floating button. For
the bubble (`busy` to `update`), use its own window, `--window "WheelAI status"`.
`--window "WheelAI place top"` (or `bottom`) draws the outline of a place it can be dragged to.

## Testing by hand

- **Accessibility follows the signature.** Unless your build is signed with the release certificate
  ([docs/release](../release/README.md#signing)), every rebuild is a new app to macOS. After
  installing one, remove WheelAI from System Settings ▸ Privacy & Security ▸ Accessibility and
  click **Allow…** again.
- **Shortcuts ignore synthetic input.** Global shortcuts don't fire from automation tools; press
  them on the keyboard.
- **Release builds hide the overlay from screen capture.** Use a debug build with
  `WHEELAI_CAPTURE=1` to record it.
- **Go round the wheel.** Open it and hold → or ←: the pick should go all the way round past
  the first place and the last. Press 8 or 9 to run Add or Search, type a letter to search, and
  check that Add closes the wheel without touching the selection and opens Create action in the
  window. On Actions ▸ Your wheel, point at a row (the wheel turns to it), drag a row, move one
  with ↑ ↓ on its handle, remove all but one, and add from the Library until it says **Wheel full**.
- **Memory (Mac).** Quit and reopen WheelAI, leave its window closed for a minute, then add up
  `footprint` for it and any AI CLI it started. Expect 40 MB or less and no AI CLI. With the
  window open and nothing going on, expect about 90 to 105 MB between blinks, twice that for a
  second at each blink, and under 1 % CPU in between. Click into another app, leaving the window
  uncovered, and it shouldn't blink or rise at all until you come back. Keep the window in plain
  view: covered by another one, it gives back nearly everything and reads about 40 MB. After
  closing it, expect about 70 MB, the same however often you open it. Two to three minutes after
  an action, its AI CLI is gone.

  ```bash
  for p in $(pgrep -x wheelai; pgrep -P "$(pgrep -x wheelai)"); do footprint "$p" | grep phys_footprint:; done
  ```
- **Don't test in messaging apps you use.** WheelAI never presses Enter, but test edits belong in
  TextEdit or the Home page's Try it box. For Teams, use a draft in your chat with yourself.
- **Try each way to an AI.** Sign in to OpenRouter with a free account, paste a Groq or Gemini
  key, and check that a wrong key says so, that removing the AI deletes its key (Keychain Access,
  or Credential Manager's `WheelAI/<id>` entries) and that the next AI takes over when the first
  is signed out, offline or out of uses. With two AIs, run several actions in a row while the
  first is out of uses: every one should go to the second, and the AI page should label it
  **Standing in**. For Azure, Cloudflare and Other, check that a wrong address or account ID says
  so, and that an `http://` address is refused. Use test keys you can revoke.
- **Anthropic sign-in (Mac).** Add it with no `ant` installed: the AI page shows the installer
  and Homebrew commands, and picks `ant` up once it's installed. Put a script named `ant` in
  `~/.local/bin`: it reads as not Anthropic's signed build. Click **Sign in…**, finish in the
  browser, and run an action in TextEdit: it says "Signed in with ant", and runs with an
  Anthropic key entry listed below it too. Run `ant auth logout` in Terminal and run an action:
  it goes to the next AI and the row offers **Sign in…** again. Remove the entry: `ant auth
  status` still shows you signed in, and the Anthropic key entry is untouched. Each action is
  billed to your Console organization, so keep the test short.
- **History.** Run an action in TextEdit and one in a field that can't be written: both are on the
  History page, the second as Not placed. Undo one: it goes. Copy a result with a list, bold and a
  link into Word or Pages, Teams and a plain field. Quit and reopen: they're still there. Choose
  1 day with older results: it warns first. Turn History off: it warns, `history.json` is gone, and
  another action leaves no file. Turn it back on: the page is empty. Add an app to Never use in: its
  results go and the page says how many. Close the window on History and open it again: it shows
  Home. Go round the page with only the keyboard, and with VoiceOver or Narrator.
- **Insights.** Run a few actions in TextEdit across two AIs, with the first signed out once, undo
  one and copy one from a field that can't be written: the Insights page shows each, "Stood in",
  "Couldn't answer" and "Undone once", and time saved drops by the undone one. Quit and reopen:
  the counts are kept. Write a few bytes of nonsense into `usage.json` while WheelAI is quit: the
  page says it couldn't be read, preferences still load, and **Start over** leaves
  `usage.json.bad`. Switch counting off and run an action: nothing new is counted. Search
  `usage.json` for a word of the text you rewrote: it isn't there.
- **Apps and kinds.** Rewrite once in Slack or Teams, Mail or Outlook, Notes or Word, VS Code, a
  browser and ChatGPT or Claude: each shows under Where you use it with its icon and under the
  right kind, the browser as In a browser. Undo one: its app and kind drop by one. Press Try › on a kind with nothing yet: the tip shows the
  wheel's shortcut, and follows a change to it. Switch Count which apps off and rewrite again:
  the kind counts and no app is added; Forget apps empties Where you use it and `usage.json` holds
  no app names.
- **Rewritten prompts.** In Actions ▸ Library, rewrite Friendly's prompt, save it with ⌘Return
  (Ctrl+Enter on Windows) and run Friendly in TextEdit or the Try it box: the wheel's tag shows the
  new first line and the result follows it. Remove `{language}` from Translate's prompt: it's
  refused with the reason. **Restore default** clears the "Your prompt" line, and
  `preferences.json` has no `prompts`. Type a prompt with a Japanese or Chinese IME: Return
  confirms the word without saving. Reset all settings forgets every rewritten prompt.
- **Reset.** Use test keys. **Settings ▸ Reset…** warns first; Return and Esc cancel and nothing
  changes. **Reset everything** brings back the default shortcuts and actions, empties History and
  Insights, and deletes every `WheelAI` key in Keychain Access or Credential Manager.
- **A new start.** With no `preferences.json`, open WheelAI: Home says it's checking this computer,
  then the AIs you're signed in to are on the AI page, free ones first, and one that's signed out
  shows **Sign in…** there. With none found, Home's setup leads with **Start free with OpenRouter** and
  offers **Sign in with ChatGPT** below it. Each opens its sign-in; close that tab, then **Open the page again** and **Cancel** both work at once. Signed
  in, setup tests the AI by itself; for OpenRouter, the AI page shows **Auto (free)**. No step before
  **Try your first rewrite** can be skipped, and a shortcut only brings setup back. Quit halfway and
  open WheelAI again: the same step shows. Remove them all and restart: the list stays empty. **Check this computer**
  finds them again. Update or reinstall with AIs on the list: they, their order and models stay.
- **OpenRouter never charges.** `cargo test -p wheelai-ai live_openrouter -- --ignored --nocapture`
  checks every offered model's price, then signs in and rewrites with each free model, one that's
  gone and a paid one. It passes only if they answer and OpenRouter's own total hasn't moved. Run it
  after any change to `api/free.rs`; it uses about nine free uses and leaves a key to delete at
  OpenRouter.
- **ChatGPT.** `cargo test -p wheelai-ai live_chatgpt -- --ignored --nocapture` signs in
  with a paid account, rewrites with every model, renews the sign-in (three actions at once,
  cancelled midway, after a relaunch), then removes it and checks that OpenAI refuses it. Run it
  after any change to `chatgpt.rs`; it uses a little of the plan. In the app, with Codex on the list
  too: add ChatGPT and sign in; quit, reopen and run an action; remove it. Codex stays, and no
  `WheelAI` item named `chatgpt` is left in Keychain Access or Credential Manager. With a ChatGPT
  Free account, OpenAI's page refuses it, and the row says to cancel and try another AI.
- **Reconnect.** On a working AI, **⋯ ▸ Test connection** says it works and how fast. **Sign in
  again…**, then **Cancel**: it still works. **Change key…** with a wrong key: refused, and the old
  one still works. Remove OpenRouter while its page is open, then approve there: no `WheelAI` key
  appears in Keychain Access or Credential Manager.
- **Free options first.** Take `free_first` out of `preferences.json` and open WheelAI: **Use free
  options first** is on. With a paid key at the top of the list and a free AI below it, the free one
  reads **Runs actions** and the paid one **Backup**. Switch it off and restart: it stays off.
- **Quitting is quick.** Open the wheel, which starts Copilot or Antigravity, and quit from the menu
  within a second: WheelAI is gone within about a second, and so is the AI CLI soon after.
- **Two keys at once.** Save a key for one AI and, while it's checked, open another's key box and
  type: the box stays as it is when the first answer arrives.
- **Dragging past a tall row.** With an AI on the list that shows its install steps, drag another
  past it: it follows the pointer and trades places halfway.
- **No wheel shortcut.** Switch the wheel's shortcut off: Home, the tips and Insights say to use the
  floating button, or to set a shortcut, and never "press Not set".
- **Checking keeps its place.** Click **Check this computer**, then **Check again**: each keeps the
  focus while it looks, and the search box never takes it.
- **An AI CLI that updates.** Run an action with Codex or Copilot, update that CLI without quitting
  WheelAI, and run it again: it works. Uninstall it: the next AI takes over.
- **An app that hangs (Mac).** With the floating button on, run `kill -STOP` on a test app's process
  id with that app in front: WheelAI's window still scrolls and switches pages, and the wheel's
  shortcut says "This app isn't answering". `kill -CONT` brings the app back. The ignored test
  `a_stopped_app_holds_nothing_up` times the same thing.
- **Slow answers.** With the wheel open, wait half a minute before picking an action: it still
  runs. Change the text while it works: the bubble says "Text changed" and nothing is written.
- **The menu bar icon.** A click and a right-click both open the menu. Turn off **Settings ▸
  General ▸ Show in menu bar**: the icon goes, shortcuts still work, and opening WheelAI again shows
  the window, whether it was running or not. With **Open at login** on, log out and in: WheelAI
  runs and no window opens. Development builds answer **Check for Updates…** by saying they don't
  update themselves.
- **Open at login by default.** With an installed copy, no preferences and WheelAI not among the login
  items, finish the first run: **Settings ▸ General ▸ Open at login** is on and the system lists
  WheelAI. Again, but switch it off before finishing: it stays off. Someone who already set WheelAI
  up keeps what they had.
- **The bubble's place.** Run an action with the wheel in a corner: the wheel closes where it is and
  the bubble shows at the bottom centre, just above the Dock or taskbar. Try the Dock at the
  bottom, at a side and hidden, and over a full-screen app. With two screens, ideally at different
  scales, move the mouse to the other one before the result: the result shows there. Undo, Cancel
  and Copy result work, clicks beside the bubble reach the app below, and typing goes on in that
  app afterwards.
- **How the bubble moves.** At the bottom it rises from the bottom edge and sinks back; at the top it
  comes down and goes back up. It never bounces or jumps, and going from working to done changes it
  where it is. With **Orbit's animation** on **Minimal**, it only fades.
- **Moving the bubble.** Drag it by its face or words: two outlines show, the nearest filled, and it
  settles there when let go. The next action's bubble shows there, also after a restart. Drag
  it to another screen, and drag one that's working until it finishes: it says so in your hand. Its
  buttons still work, and typing goes on in the app below. In Settings, **Bottom** and **Top** show the
  bubble there straight away.
- **An update's progress.** With a release build older than the latest release, click **Check for
  Updates…** in the menu: the bubble says Checking, then Downloading with a rising percentage, then
  Installing, and ends with **Restart**. **Hide** it, and the menu item brings it back. Run an
  action meanwhile: its bubble comes first, and the progress returns afterwards. Settings ▸ Updates
  shows the same words with a spinner.
- **Restarting by itself.** With an update waiting and the window closed, leave the keyboard and
  mouse alone for two minutes: WheelAI restarts, no window opens and the app in front keeps the
  keyboard. Open the window: Home says **Updated to**, and not again after it's closed. Pause
  WheelAI, or hide its icon, before another try: it stays paused, or out of sight. It doesn't
  restart with the window open, the wheel up or an action half made. On Windows, also hold a file
  in the install folder open so the install fails: the old version opens again, and doesn't retry.

### Formatting, app by app

Checked on macOS on 23 December 2026: a numbered list, bold, a link and blank lines, then Undo. Outlook,
Notes and TextEdit were checked with real answers from Codex (`frontmost_round_trip`) on everyday
messages that also had nested lists and a table; the rest with `frontmost_formatting`.

| App | Result |
| --- | --- |
| Outlook, email | Kept, with nested lists, a table and an @mention; Undo exact but for an empty last line. A selection that stops inside a table is offered to copy |
| Outlook, event | As in an email |
| Notes | Kept, with nested lists, a table and a title; Undo exact. Several checklist items are offered to copy, since only Notes' private format has the ticks; one item is edited in place |
| Teams | Kept, with bullets, long lists and a selection that starts in bold, Undo exact. One that starts partway through bold words comes back all bold, as on any paste. A link's words are cut to 100 characters by Teams itself, as on any paste |
| Brave (Chromium editor) | Kept, Undo exact |
| Safari (WebKit editor) | Kept, Undo exact, in about 0.7 s |
| TextEdit | Kept, with nested lists and a table, Undo exact. Its first formatted paste after opening can take a few seconds |
| Word | Kept, Undo exact. A selection that stops partway through a list's last line loses that line's number, as Word's own HTML does; whole items keep theirs. Rewriting the whole document adds an empty line at its end |

Not tried yet: Gmail, Google Docs, Mail, OneNote, Slack, mentions in Teams, and every app on Windows.

### On Windows

- **No permission, but no administrator apps.** Windows keeps an app running as administrator
  out of reach unless WheelAI runs elevated, which it never should. Test in ordinary apps.
- **Press shortcuts for real.** Ctrl+Space (`RegisterHotKey`) and, until Rune filters injected
  keys, the double-press both fire from injected input; use the keyboard anyway.
- **Open at login needs the installed path.** Copy `wheelai.exe` to
  `%LOCALAPPDATA%\Programs\WheelAI\` and run it from there.
- **Codex needs Windows 11 24H2** and a Codex recent enough for its MXC sandbox; Copilot works on
  any Windows 11. Install either from WinGet or the makers' installers, not npm.
- **One copy runs.** A second launch opens the running WheelAI's window; quit it from the tray
  before running a new build.
- The scenarios to walk through, per app, are in
  [docs/windows/app.md §15](../windows/app.md#15-scenarios); record results in
  [compatibility.md](../windows/compatibility.md).
