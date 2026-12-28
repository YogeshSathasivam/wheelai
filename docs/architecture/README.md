# Architecture

WheelAI is a Rust workspace with four crates. The app is drawn with
[Rune](https://github.com/anomalyco/rune), pinned to one revision in `crates/wheelai/Cargo.toml`.

```
wheelai ──► wheelai-core       preferences, actions, edit transactions, usage counts
   │   └──► wheelai-platform   read and replace the selection (macOS AX / Windows UIA)
   └──────► wheelai-ai         run the AIs (apps, OpenRouter, keys), isolated
```

## The rewrite flow

`crates/wheelai/src/workflow.rs` drives one action from start to finish:

1. **Capture.** A shortcut fires and `wheelai-platform` reads the focused element's selection
   through the Accessibility API on macOS, or UI Automation on Windows. Password fields,
   terminals and excluded apps are refused. Apps built on Chromium build their accessibility
   tree only when asked: on macOS, Electron apps through `AXManualAccessibility`, and others
   that embed Chromium, such as Teams with Edge WebView2, through `AXEnhancedUserInterface`
   (`wheelai-platform/src/chromium.rs`). They also hide their focus while the overlay has the
   keyboard, so the selection still counts as current then. An edit, Undo included, first hands
   the keyboard back to the app and waits for the field to be focused again. On a Mac each question
   to another app may take 1.5 seconds, and half a second for the floating button, which then leaves
   that app alone for three (`macos/answer.rs`). No answer counts as a refusal, never as "not a
   password field". The floating button never reads a field's text.
2. **Choose.** The wheel's window (`panel.rs`), at the pointer, shows the wheel or its list form, and from there Search
   or, for Translate, the language picker. Quick Rephrase and per-action shortcuts skip this step.
3. **Rewrite.** `wheelai-ai` sends only the selected text and the action's instruction to
   the first AI in the person's list (`Preferences::ais`), and moves down the list when one is
   missing, signed out, out of usage or offline. **Use free options first** (`free_first`) puts
   plans and free AIs ahead of paid keys without changing the saved order. It's on by default:
   a file without it means on, which also switched it on once for files from when off was the
   default, and off is written as `false`. An AI that hits a
   limit rests ten minutes, and a busy or unreachable one a minute (`State::rest`); `route`
   tries resting or spent AIs last, so the next action goes straight to one that can run it.
   Only one AI ever gets the text at a time. When a backup answers, the done capsule names it
   ("· via OpenRouter").
4. **Replace.** A `Transaction` (`wheelai-core/src/transaction.rs`) checks that the field
   still holds the captured text, writes the result and confirms it landed. An action has three
   minutes from when it's chosen, more than two tries of the slowest AI; each AI's own limit is
   shorter. Text that changed and an answer that came too late are told apart. On a Mac
   `wheelai-platform/src/place.rs` writes and checks. Apps that ignore Accessibility edits, and all
   formatted text, get a paste (`paste.rs`) that restores the clipboard. See
   [Formatting](#formatting).
5. **Undo.** The bubble's Undo writes the original back under the same checks, for a few
   seconds (Settings ▸ Undo available for). A coral ring round Orbit's face drains over that
   time, and the button counts the seconds down (`State::tick` updates its `LiveText`, so the view
   isn't rebuilt). Status capsules show Orbit close up (`Orbit::close_up`), its face filling the
   circle with the wedges' tips round the rim, so its expression reads at capsule size.

Two overlay windows draw the same `Panel` (`bubble.rs`). The wheel's opens at the pointer for the
floating button and everything that picks. The bubble's holds the status capsules, in the middle of
the bottom or top of the screen the mouse is on, looked up each time one shows (`State::hand_over`).
Which is the `bubble` preference, the bottom unless the person moves it. They're apart so the wheel
fades where it is while the bubble opens in its own place, 24 points clear of the Dock, menu bar or
taskbar. Rune measures from inside the taskbar on Windows but from the edge of the whole screen on
macOS, so `wheelai_platform::mouse_screen` says what the Dock and menu bar take. On Windows the
platform crate finds both windows by title, to keep clicks on them from taking the foreground.

The bubble slides in from the edge it sits at and back out to it (`bubble::slide`), fading as it
goes. Its contents arrive with it as one piece; what changes while it's up plays its own motion.
Leaving, the panel is marked `away` and Rune's `fade_out` keeps the window until the slide is done.
Under reduced motion it only fades.

Dragging the bubble (`bubble/carry.rs`) sets Rune's `FollowPointer` placement on its window, across
screens too, and shows two small click-through windows that mark the places, placed by the same
code as the bubble. They're small rather than one over the whole screen because Rune makes a new
window no bigger than the main screen, which cut the marks off on a larger second one. The drag
handler sits round the capsule, so it carries on when the words change, and nothing times out
meanwhile. Dropped, the bubble leaves and slides in at the nearest place. **Settings ▸
General ▸ Orbit's bubble** sets the same preference, for people who don't drag.

A message that has a known way forward offers it as a button and stays up for seven seconds:
**Open AI settings** when an AI is missing, signed out, out of usage or unreachable, **Allow…**
for Accessibility, and **Resume** when WheelAI is paused. An AI's failure (`ai::Fault`)
carries why it failed next to its words, and every decision goes by that, so a message can be
reworded freely: the next AI in the list, a rest, the install help, the button and the Insights
page. `status::Fix::of` maps WheelAI's own other messages; anything else shows without a button.

Any step that sees something unexpected stops without editing and says why.

## Providers

`kind.rs` lists every AI WheelAI knows: its settings id (never changed once shipped), name,
how it's reached (`Door`: an installed app, an account to sign in to, or a pasted key), what it
costs (`Billing`), who sees the text and where to get a key. Adding an AI starts there; see
[CONTRIBUTING](../../CONTRIBUTING.md#adding-an-ai).

**Apps.** `wheelai-ai` runs the providers' own signed command-line tools and never reads their
credential files. `session.rs` runs one: its own process group (a Job Object on Windows), a
cleared environment, a time limit, and an end to everything it started. `app.rs` finds each app again for every use and remembers its signature and
version checks only for that build (its real path, size and dates), so an app that updates while
WheelAI is open is checked again before it runs. A build with the wrong signature is remembered too, for ten minutes
or until it changes, as checking one reads the whole file. An app that's gone or can't be used
hands the action to the next AI.

- **Codex:** OpenAI's signed `codex` CLI, any version, in a temporary folder. WheelAI reads its
  `features list` and switches off everything enabled, so features a later release adds are off
  too; tools and web search are off. Of `exec --json`'s events it skips notices, reasoning,
  streamed updates and commentary, takes one final answer, and refuses any tool. The answer is used
  as soon as the turn ends (`Session::ask`), while Codex closes by itself.
- **Copilot:** the `copilot` CLI with no tools, MCP servers or custom instructions, run as a
  recipe on the shared ACP engine (below). On Copilot Free, which lists no models, actions run
  with Auto.
- **Antigravity:** Google's `agy acp`, also a recipe on the engine. It has no switch that
  removes its tools, so each process gets a throwaway `--gemini-dir` whose `settings.json` denies
  every action Antigravity's permission engine knows (`read_file`, `write_file`, `command`,
  `read_url`, `execute_url`, `download_url`, `mcp`), asks before any other tool
  (`toolPermission: strict`) and turns paid AI credits off; telemetry and Google's default
  customizations are off by flag. The user's own Antigravity settings, hooks, MCP servers,
  plug-ins and history stay out; the CLI reads its sign-in from the system credential store.
  Antigravity records each conversation and titles it, so a process runs one action and is
  replaced, its folder deleted. It also serves a local HTTP port guarded by a token kept in that
  folder. Signatures: Authenticode "Google LLC" on Windows; Developer ID team `EQHXZ8M8AV`,
  identifier `cli` on macOS.
- **Anthropic sign-in** (macOS): Anthropic's `ant` CLI, found at `~/.local/bin`,
  `/opt/homebrew/bin` or `/usr/local/bin` and signed with Developer ID team `Q6L2SF6YDW` (the
  requirement Anthropic's install script checks), so Apache Ant or a `go install` build is passed
  over. WheelAI runs only `ant auth print-credentials --access-token`, which Anthropic documents
  for other HTTP clients, and `ant auth login` when the person clicks **Sign in…**; with the
  cleared environment, `ANTHROPIC_API_KEY` and its kin never reach it. The short-lived token stays
  in memory for ten minutes at most and goes to the Anthropic API as a bearer token (see APIs);
  after a refusal it's asked for once more and used only if it changed. WheelAI never reads
  `ant`'s files and never signs out, because the sign-in is shared with Anthropic's other tools,
  and it asks `ant` for nothing until the entry is on the list. It isn't offered on Windows,
  where `ant` has no signed build.

**ChatGPT** (`chatgpt.rs`). The same plan as Codex's, with nothing to install, as its
own AI. It's OpenAI's [Sign in with ChatGPT](https://developers.openai.com/siwc/token-sharing-open-source) for
open-source apps, a preview: a new registration per sign-in, then the Responses API with
`store: false` and a strict JSON answer. The renewal token is replaced each time it's used, so
renewals run one at a time on their own thread and are never cancelled, and only OpenAI's word
that it's spent (`refusal`) deletes the sign-in. The ID token's signature isn't checked, as it
comes straight from OpenAI over HTTPS and nothing goes by it. OpenAI gives no plan name or usage
here, and stops an account it won't take on its own page without telling WheelAI, so the row says
what to do while that page is open.
It signs in and renews at `auth.openai.com` and runs actions at `api.openai.com`. Removing it deletes
the sign-in first, then asks OpenAI to end it, up to three times. A renewal still under way then is
thrown away.

**The ACP engine** (`acp.rs`). Apps that speak the
[Agent Client Protocol](https://agentclientprotocol.com) share one client. Each app is a short
`Recipe`: how to find the signed app and start it locked down, how to word its failures, and
what it keeps of a session. WheelAI offers the app no capabilities (no files, no terminal), and
any tool call, plan, permission request, request from the app or unknown update ends the action
and the process. One process per app stays warm, which keeps replies to about three seconds: it
starts when the wheel opens or an action's own shortcut is pressed, and a fresh session is
prepared after each answer. Starting takes about 2.2 s for Copilot and 3.5 s for Antigravity;
choosing the model and effort takes 0.04 s or less (timed December 2026). It
ends after two idle minutes, and is replaced after the recipe's number of actions: 25 for
Copilot, one for Antigravity, whose replacement starts as soon as an answer arrives. Reading the
account starts the app too, so after the first run only AIs on the list are checked
(`State::looked_at`), and an app started just for that ends right after.

**APIs.** OpenRouter, Groq, Gemini, OpenAI, Anthropic, Mistral, DeepSeek and xAI are called
directly at their official addresses; Azure OpenAI, Cloudflare Workers AI and **Other** at the
address the user gives:

- `net.rs` sends HTTPS through the system's own curl (`/usr/bin/curl`, or `System32\curl.exe`),
  as the updater does, so WheelAI ships no TLS stack. The request, key and text included, goes
  to curl on stdin as a config file. Only `https://`, no redirects, a deadline and a size cap.
- `keys.rs` keeps each key in the macOS Keychain (service `WheelAI`, account = the AI's id) or
  Windows Credential Manager (`WheelAI/<id>`), and the ChatGPT sign-in the same way. Neither is ever
  written to settings or logs.
- `loopback.rs` is what the browser sign-ins share: the one-time listener on `127.0.0.1` and
  `::1`, random values and encodings.
- `openrouter.rs` signs in with OpenRouter's PKCE flow: a random verifier and path, a one-time
  listener (`loopback.rs`), five minutes to finish in the browser, then the code is
  exchanged for a key that goes to the key store. The sign-in page is asked to suggest a limit of
  $0.01 for the key, the least it takes.
- `api/free.rs` keeps OpenRouter free. It alone sends OpenRouter's requests: only `:free` models
  whose every listed price is zero, with `provider.max_price` zero and web search off. The list is
  read at launch, every day (`State::free_due`) and before an action when it's over a day old. If
  the models asked for are gone or busy, it's read again and up to three others are asked, once. An
  answer that reports a cost ends the use of OpenRouter until the next sign-in or launch.
  OpenRouter refuses a whole request over one plugin it can't read, so only `web` is turned off.
- `place.rs` checks and keeps those addresses: `https://` only, with no name, password, query,
  fragment or dot segments; Azure only at `*.openai.azure.com`, `*.services.ai.azure.com` or
  `*.cognitiveservices.azure.com` (sent to its `/openai/v1` API with an `api-key` header);
  Cloudflare as a 32-character account ID turned into its `api.cloudflare.com` address. Each
  address is kept in the key store next to its key and checked again when read. Replacing them
  deletes the old address first and saves the new one last, so a failure in between never leaves
  the old key with the new address.
- `api/catalog.rs` lists models: only those that can answer in JSON, cheapest first, and on
  OpenRouter only the free ones, tiny ones last. A chosen one that stops being free gives way to
  Auto (`State::picks`). With no model chosen, `cheapest` takes a free one before any
  that's charged for, then the lowest price. Only OpenRouter sends prices, so `prices.rs` keeps
  the ones makers publish, and guesses high for a model it doesn't know, so one with a known price
  goes first. Codex, Copilot and Antigravity use it too: Copilot's own low-to-high categories come
  before it, and Antigravity's default leads among equals. Cloudflare uses a fixed list of Workers AI models that support
  JSON mode, narrowed to those its model search returns. Azure uses the deployment the user named,
  and **Other** the model the user named or the service's own list.
- `api.rs` reads the account (OpenRouter's free uses left, "Key ending 1234", or "Signed in
  with ant") and sends one request with no tools and a JSON schema for the answer where the API takes one (plain JSON mode
  for Groq's other models, DeepSeek, Cloudflare and Other). xAI goes through its Responses API.
  The Anthropic sign-in sends the Anthropic key entry's request with `Authorization: Bearer` and
  `anthropic-beta: oauth-2025-04-20` in place of `x-api-key`. OpenAI and xAI requests set
  `store: false`; DeepSeek's thinking is off and it gets one retry if it answers with nothing. Errors become WheelAI's own fixed messages; provider text is never
  shown or logged. A missing address or model (404) hands the action to the next AI.

**Looked at, not added** (checked December 2026). The list of AIs above is complete: after the
Anthropic sign-in and the ChatGPT one, both added in December 2026, no more are planned. These were looked at and left out, or wait for the reason given:

- **Claude Code:** Anthropic's terms are unclear on whether another app may drive a Claude plan
  through it. Claude is reached with an Anthropic key, or the Console sign-in in `ant`, instead.
- **Kiro CLI:** it speaks ACP, but its sign-in is interactive in a terminal, its signer hasn't
  been checked, and the MCP servers Kiro ships start even in its untrusted mode.
- **A faster Codex:** Codex's `app-server` would keep a process warm like the ACP apps, but it
  has no switch that turns every tool off, which `exec` gets from `features list`. Codex stays
  on `exec` until one exists and can be tested. Replacing Codex's own long instructions
  (`model_instructions_file`) was tried too: the middle answer took 2.9 s instead of 4.8 s over
  eight rewrites, but Fix grammar then left two sentences joined by a comma every time, so
  Codex keeps its own.
- **ChatGPT Free through its own sign-in:** OpenAI's sign-in for open-source apps refused
  a Free account ("You can't continue with this workspace and plan"). A paid account worked; which
  plans do isn't published.
- **ChatGPT Free through Codex:** should work like any ChatGPT plan, but hasn't been tested with
  a Free account.
- **A stronger cage for the apps:** on Windows, see
  [the trial](../windows/app.md#12-providers-the-ai-clis-on-windows). On macOS the only
  per-process sandbox a non-App Store app can apply, `sandbox-exec`, is deprecated, and macOS
  already asks before any app reads Desktop, Documents or Downloads; the tool lockdown and
  throwaway folders stay the boundary.

## The app crate

| File | Role |
| --- | --- |
| `main.rs` | App state, startup and timers |
| `scenes.rs` | The pages `--snap` can draw, each in a named state |
| `views.rs`, `pages.rs`, `providers.rs`, `ai_page.rs`, `shortcuts.rs`, `about.rs` | The window's pages. A control lives on the page of the thing it changes: how the wheel shows and where Translate goes on Actions, the floating button with the wheel's shortcut, app-wide choices, Reset and Quit in Settings, and only information on About |
| `add_ai.rs` | Looking for the AIs this computer already has, and the AI page's Add an AI: search, those found here, then the rest by what they cost. Searching for "free" goes by the group, as other AIs' notes say what isn't free |
| `history_page.rs` | The History page: results by day with Copy and Delete, search, the switch, how long they're kept, Clear and the warnings, and Home's note about it |
| `history.rs` | Keeping results as actions end, and loading, saving, expiring and deleting `history.json` |
| `insights_page.rs` | The Insights page: time saved, actions, words, each action and AI, how actions start, the old-way stepper, the switch and Clear |
| `insights_streak.rs` | The Insights page's streak and its calendar, with as many weeks as the window fits |
| `insights_apps.rs` | The Insights page's What you rewrite (kinds of text, their colours and Try › tips) and Where you use it (apps with their icons), and Count which apps |
| `tally.rs` | Counting usage as actions run, and loading and saving `usage.json` |
| `prompts.rs` | Actions ▸ Library's prompt editor: the pen on each built-in action's row and the field that opens under it |
| `wheel_editor.rs` | Actions ▸ Your wheel: a model of the wheel beside its actions in order, which drag, move with ↑ ↓ and remove. The model turns to the row being dragged or under the pointer (`State::wheel_at`) |
| `reorder.rs` | Dragging a row of a list by its handle past rows of any height, or moving it with the arrow keys: shared by the AI list and the wheel's actions |
| `action_form.rs` | The Create action dialog (a Rune `.modal`), drawn once at the window's root so it opens over any page: from Library's **Create action**, a saved action's pen, or the wheel's Add |
| `bubble.rs` | The wheel's and the bubble's windows, where each goes and handing over between them |
| `bubble/carry.rs` | Dragging the bubble between the bottom and top of the screen, and the marks for its places |
| `panel.rs` | What both windows show: its state, its keys and the language picker |
| `panel_wheel.rs`, `panel_search.rs` | The overlay's wheel and its list form; Search, which ranks every action by name |
| `status.rs` | The overlay's status capsules, and the step each message offers |
| `reaction.rs` | What each action means to the person using it: its line on the wheel, the words while it runs, what changed once it's done, Orbit's celebration and the face for each message |
| `guide.rs` | The guided setup on Home, one step at a time: allow Accessibility (on Windows, check the shortcut), connect an AI, test it, try a first rewrite |
| `welcome.rs` | The setup's Windows pieces, and allowing Accessibility again |
| `connect.rs` | Signing in, again or for the first time, testing an AI, its ⋯ menu, and removing it with nothing left behind |
| `install.rs` | The install and update commands the AI page offers for Codex, Copilot, Antigravity and `ant` |
| `apps.rs` | Settings ▸ Never use in: the apps WheelAI skips and the picker of installed apps |
| `tips.rs` | Home after setup: Orbit's greeting for the time of day and a rotating tip; Orbit's replies to taps |
| `glyph.rs` | The menu-bar and tray glyph and its states: ready, working, done and paused |
| `tray.rs` | The menu-bar or tray icon's menu, what its items do, the switch that hides it, and whether the window opens at launch |
| `logos.rs` | Each AI's own logo in its own colours, from [Lobe Icons](https://github.com/lobehub/lobe-icons) (MIT) and OpenRouter's brand page, with how to add one. ChatGPT's is OpenAI's mark on green, which tells it from Codex and the OpenAI API |
| `icons.rs` | Every other icon, from [Phosphor](https://phosphoricons.com) (MIT): regular weight, filled for the sidebar's chosen page. Copy new ones from `@phosphor-icons/core` |
| `ui.rs` | The type scale and every shared control: buttons, text boxes, links and rows |
| `ui/paint.rs` | The palette, in light and dark |
| `ui/action_icons.rs`, `ui/dialog.rs` | Which icon each action shows; dialogs |
| `ui/contrast.rs` | On Windows, the contrast-theme and Transparency-off palette (`for_system`), and how switches, choices, fields and list rows are drawn there |
| `mascot.rs` | Orbit, the mascot: its colours, moods and celebrations, and putting it together |
| `mascot/art.rs`, `mascot/moves.rs` | Orbit's vector parts; the beats and springs it moves by |
| `beat.rs` | When Orbit blinks and its marks stir, so the window rests in between |
| `os.rs` | The words that differ between macOS and Windows: ⌘V or Ctrl+V, menu bar or taskbar corner, Terminal or PowerShell |
| `login.rs` | Open at login: macOS Login Items, or the Windows Run key once WheelAI is installed. Turned on at the end of the first run (`State::start_at_login`), unless it was switched off by then |
| `setup.rs` | Installing and uninstalling on Windows, through Rune's per-user installer |
| `update.rs`, `update/win.rs`, `update/release.rs`, `update/progress.rs` | Automatic updates from GitHub Releases, the Windows half of them, what both share (reading the release, the download and its SHA-256), and how far a download has got |

## Orbit

WheelAI's mascot and logo is Orbit: the action wheel with a face. The logo has eight soft
wedges, and the coral one is the action that's picked or running. On the wheel, Orbit has one
wedge for each place (`Orbit::wedges`), spaced evenly from the top.

| Colour | Hex | Where |
| --- | --- | --- |
| Ink | `#10303B` | App icon plate, primary buttons and text in light mode, dark-mode surfaces |
| Mint | `#7DE3CC` | The wheel, accents and primary buttons in dark mode |
| Teal | `#1A9C82` | Accents in light mode: focus rings, switches, the selected tab |
| Deep teal | `#007560` | Accent-coloured text in light mode (links, Orbit's words), which the teal is too pale for |
| Cream | `#FFF4DF` | Orbit's face, text on ink |
| Coral | `#FF8C78` | The picked action in the overlay's wheel |

The overlay's wheel is Orbit itself, on its ink plate in both appearances. It has one place for
each action on the wheel (one to seven, `WHEEL_MAX`), then two that are always there: **Add**,
which opens the window's Create action dialog, and **Search**, which turns the overlay into a
search of every action. The coral wedge springs the short way round to the place picked, and Orbit's eyes
follow it. The wedges bloom open one after another, and the picked place's name shows on a tag
under the wheel, so the pointer stays at the wheel's centre. → ↓ and Tab step clockwise, ← ↑ and
Shift-Tab back, and every one keeps going round past the last place to the first, so one key
reaches every place. Each place shows its number by its icon, so a pick by key needs no pointer,
and typing a letter opens Search with it. With nothing typed, Search lists every action,
those that aren't on the wheel first, then the wheel's own with their numbers, and scrolls past
seven; once something is typed it ranks them, names that start with it
first, and offers **Create an action** when nothing matches. The Actions page shows the same
Orbit as a model of the wheel beside the list that arranges it, and the list form, Search and the
language picker show a small Orbit looking at them. When the shortcut can't open the wheel (nothing selected, say), the message that says why holds the keyboard until any
key closes it, so a Return or digit meant for the wheel never reaches the app.

`mascot.rs` draws Orbit from vector shapes (plate, wedges, face, eyes) so each part moves on its
own, at any size. Its moods:

| Mood | Looks | Moves | Shown |
| --- | --- | --- | --- |
| Idle | Big eyes, small smile | Blinks every few seconds, except in a window behind another app | Wheel, floating button, sidebar, Home |
| Thinking | Eyes up, flat mouth | The coral wedge hops round the ring; Orbit breathes | While an action runs |
| Happy | Closed smiling eyes, open mouth | Spins once, bounces, sparkles twinkle | Text replaced or copied; tapping Orbit on About |
| Oops | Worried eyes, wavy mouth | Shakes its head; a sweat drop comes and goes every few seconds | Something failed; Home while Accessibility is off |
| Puzzled | Eyes up to one side, crooked mouth | Tilts its head; a question mark bobs every few seconds | Nothing to work on yet: no selection, the text moved, a read-only field |
| Sleepy | Closed eyes, "z z" | The z's fade out and in every few seconds | Paused |

Happy acts out the action that finished (`Cheer`): Shorten squishes down and springs back,
Expand puffs up, Fix grammar nods twice, Friendly bounces with hearts, Professional tips over
and snaps upright, Translate turns twice. Other actions spin, wink or hop, picked at random. In a capsule's close-up the sparkles and hearts sit on the wedges
with a cream outline, clear of the coral one.

### Rest

WheelAI is open all day, so it should cost nothing while it waits. A window that draws holds
about 100 MB of graphics memory, and Rune gives it back once nothing has been drawn for two
seconds. So nothing on a page may loop forever: `beat.rs` starts one blink every 4.6 seconds from
the app's tick, and the marks beside Orbit stir at every other one. A window behind another app
(`State::active`) doesn't blink at all; the overlay does while it shows. Endless loops are only for
work in progress (Thinking, spinners) and the few seconds of a celebration.
`every_page_comes_to_rest` fails if a page keeps moving.

### Personality

**Settings ▸ General ▸ Orbit's animation** sets how much every Orbit moves (`mascot::Personality`, kept in
a process-wide atomic that `State::commit` updates, so each Orbit needn't be told):

| Personality | Moves |
| --- | --- |
| Lively (default) | Everything above |
| Calm | Happy is a gentle nod whatever the action: no spins, sparkles or hearts. Oops and Puzzled show their marks without the shake or tilt |
| Minimal | Faces change but nothing moves except the thinking hop: no blinking, celebrations, bloom or loops. Taps get no reply, so Orbit isn't a button |

Minimal also asks both windows for reduced motion (`mascot::settle` calls `Cx::reduced_motion`),
so pages and capsules appear in place instead of sliding. The system's Reduce Motion setting
(macOS) or animation setting (Windows) already reaches Rune, which then stops Orbit's loops and
transitions except the essential thinking hop. Picking a personality in Settings plays one tap
reply on the sidebar's Orbit as a preview (`tips::show_off`).

`Preferences::personality` is left out of the file while Lively, so files from before it load
and are written unchanged.

## The moment of use

- **Choosing.** The wheel's tag shows the picked action's name and a line on what it does. Moving
  the pick gives a trackpad tick (`Haptic::Selection`), and choosing a firmer one. The chosen
  icon flies from its wedge to a mint badge on Orbit in the busy capsule (`El::matched`, id
  `act-<action>`); under Reduce Motion it just appears there.
- **Waiting.** The capsule's words move on: the action's name, then an action-specific line at
  2.5 s ("Trimming it down…"), "Almost there…" at 5.5 s and "Taking a little longer…" from 9 s.
  `State::tick` advances the phase.
- **Done.** The capsule says what changed instead of "Replaced": "8 words shorter", "3 fixes"
  (a word-level diff), "In Tamil", "Friendlier". It's worked out from the text before
  and after when the result arrives, and neither is kept for this or logged.

Under Reduce Motion the moods hold still, except the thinking hop, which shows work is going on.
Rune holds a repeating loop at its first pose, so the marks' loops (the question mark, the
sweat drop, the z's) start fully shown and stay readable.

## Contrast and focus

`ui::tests::colours_meet_wcag_contrast` checks every text colour against every surface in both
themes: 4.5:1 for text, including secondary text on a control's track, and 3:1 for the accent
as a ring or icon. Translucent fills are blended in display values, as Rune draws them; the
results match pixels read from snapshots. Windows contrast themes draw buttons and pages on one
ground, so there `Paint::forced` gives switches, buttons and fields an edge, fills the chosen
option and rings the row the arrow keys are on; `contrast_themes_keep_wcag_contrast` checks those
pairs in Windows 11's four themes. Every control is focusable and shows the system focus
ring; opening **Choose apps…** puts the cursor in its search box, and **Done** returns to the
button.

## First run

Until it's finished, Home walks through the setup one step at a time (`guide.rs`): a welcome,
allow Accessibility, connect an AI (`State::route` succeeds), WheelAI testing it (`ai::test`), and
a first rewrite (`State::tried`, set when the overlay shows Done). `guide::step` works the step out
from live state, so one done in System Settings or on the AI page counts and setup left for later
goes on where it was; `track_first_run` notices it on the next tick, starts the test and lets Orbit
cheer. It can't be left before an AI has answered (`guide::can_skip`); then **Skip** ends it without the
first rewrite. Closing the window keeps it unfinished: it's back the next time WheelAI opens, and a
shortcut pressed before then opens it (`State::needs_setup`). **Settings ▸ Set up again** runs it with every setting kept.

Each sign-in and key check holds a `Ticket` (`connect.rs`). Cancelling stops it. Removing its AI or
resetting voids it, so a key saved at the last moment is deleted as it ends.
The AI page marks OpenRouter **Easiest free start** while the list is empty. Setup leads with it too,
and offers **Sign in with ChatGPT** below for someone who already pays for a plan.

Someone new has an empty list, and `Preferences::find_ais` is on. At launch `State::find_ais`
then asks every AI for its account once: the signed AI CLIs, and the keys and sign-ins WheelAI saved. No
other app or file is read. Each that's ready joins the list in the order the AI page offers them
(`Kind::ALL`, grouped by `Kind::offer`), except those billed per use, which are only offered. When
the last has answered the flag goes off and leaves the file, so an update never looks again; a
file from before the flag reads as done. Reset turns it back on. **Check this computer** on the AI
page asks again, but adds by itself only while the list is empty, so an AI taken off stays off. A
file with no `ais` at all is from before the list and still becomes Codex and Copilot
(`Preferences::upgrade`); an empty list is a choice and stays empty.

Windows asks no permission for UI Automation, so its first step is **Check your shortcut**: the
wheel's keycaps and **Press it now**, which opens the shortcut tester; the step ticks once a
shortcut is heard (`State::heard_shortcut`) or a rewrite is done. When a Chinese, Japanese or
Korean input method is installed and the wheel is on Ctrl+Space, which also switches input
methods, the step offers **Use Ctrl+Shift+Space** instead. Below the footer, **Show me** opens
the taskbar settings, since Windows tucks new tray icons into the overflow.

## Home after setup

Home then opens with Orbit and a greeting for the hour on the computer's clock (`rune::LocalTime`),
with the wheel shortcut to remember, and a tip (`tips.rs`). Each time the window opens it shows
the next of nine tips. The back and forward buttons beside the Tip heading step through them,
and a tip about a page has a button to it. Status follows the Try it box: the AI and, on macOS,
Accessibility; on Windows, the wheel's shortcut and whether it's registered.

When macOS no longer trusts the running build (`State::needs_access`: after an ad hoc signed
update or a reinstall), WheelAI opens its window at launch instead of starting in the menu bar,
and Home shows **Allow Accessibility again** in place of the tip (`welcome::regrant`): open the
Accessibility list, remove the old entry, which macOS keeps switched on but no longer matches,
and switch the new one on. The first step ticks once `State::ask_trust` ran; the card goes when
the trust poll sees access. Windows has no such switch, so this is macOS only.

Orbit answers taps on Home, on About and in the sidebar with a different move each time: dizzy
on the ninth and tenth, a nap every twenty-fifth, with a word on About at those milestones. A
tap's reply lasts four seconds (`State::boop_at`), then Orbit shows how WheelAI is doing again.

The sidebar's Orbit is live: it thinks while an action runs, celebrates as the overlay's Orbit
did when one lands, and sleeps while paused.

## Menu bar

WheelAI runs as an accessory app: no Dock icon while only the menu bar shows it. `State::show`
calls `set_dock_icon(true)` before opening the window, which also brings in the app menu and its
⌘Q; closing the window (`on_close`) and finishing the first run switch back. `standard_menus`
adds Window ▸ Close ⌘W and the Edit keys, which Rune hands to text fields first. Every quit, from
⌘Q, the Dock, the tray, Settings or a restart, runs `State::wind_down` (cancel the action, stop
the AI) through `on_quit`. An AI CLI that's still starting, or an update partway, doesn't hold it
up: both are told to stop and waited for at most a second and two seconds.

Either click on the icon opens its menu (`tray.rs`), which `State::update_menu` rebuilds when
pausing or updates change: Pause or Resume, and Check for Updates and Restart, or Restart to
Update in their place once one is ready. A check asked for there (`update::Ask::Menu`) answers in
Orbit's message, so the window stays closed; it waits rather than cover the wheel, an action or its
result (`State::say_update`, which `tick` tries again). Progress stays up until it's done or hidden,
and the menu item stays clickable to bring it back. Restart uses Rune's `relaunch` unless an update is waiting on Windows or
WheelAI runs from an app bundle on macOS, which `State::restart` reopens itself.

Settings ▸ General can hide the icon (`Preferences::menu_icon`, left out of the file while on).
`State::commit` drops or remakes the `Tray`, and refuses the change if it can't be made. Opening
WheelAI again (`on_reopen`) is then the way back, so:

- it always shows the window. Rune's own reopening skips accessory apps on macOS;
- a start without the icon opens the window, unless the system started WheelAI at login or it
  restarted with its window closed (`tray::opens_window`). macOS says so in the launch event (`keyAELaunchedAsLogInItem`), which
  can be read only while the app finishes launching, when Rune calls `init`. Windows passes
  `--login`, which `login.rs` writes in the Run entry.

An older WheelAI can't read a preferences file with the icon hidden: it leaves the file alone and
says settings are unavailable.

`glyph.rs` draws the menu-bar glyph as a template, from alpha alone, in four states: ready (eyes
open), working (the ring dimmed and one wedge lit, hopping clockwise once a second), done (a
check in place of the eyes, for 2.5 s) and paused (eyes shut, ring faded). The eleven images
are drawn once; `State::show_glyph` swaps them on the 125 ms tick, only when the state changes.
On Windows each image is drawn at 16, 20, 24 and 32 px, since the tray takes the bitmap for its
small-icon size without scaling it, and the unlit wedges are less faint so the hop reads at
16 px. Windows tints the template white or black to suit the taskbar.

## Formatting

A selection with formatting is copied by the app itself before the AI is asked (`Selection::rich`),
and the edit is pasted as HTML. Plain text never goes this way.

- **Reading** (`wheelai-core/src/rich.rs`, `rich/read.rs`): the copy's HTML, or on a Mac its RTF
  made into HTML, becomes a small tree. A copy of anything but the selected words is refused.
  Code editors are skipped, since they copy their colours.
- **Asking:** the AI gets the words with plain tags (`<ol>`, `<li>`, `<b>`, `<a id="1">`). Link
  addresses, mentions, pictures and styles stay in the tree, by number.
- **Rebuilding** (`rich/answer.rs`): the answer is untrusted. Only those tags are read, each link
  and mention must come back once, and the HTML is written from the tree. A damaged answer gets one
  more try; after that the text is left alone and the bubble offers **Copy result**.
- **What can't go back** is never written over; the answer is offered to copy. That's a selection that
  stops inside a table (`Rich::cuts_table`: pasting would put a table in a cell), one with a picture or
  other object the copy hasn't got (`Transaction::writable`), and several items of a Notes checklist.
- **Checking** (`same.rs`): before an edit the field must match exactly. After it, the words must be
  there with the text either side untouched, however the app spaces, numbers or quotes them. The
  bubble says "This app didn't take the edit" when the field still holds the original, and "Check
  your text" when it changed some other way.
- **Undo** pastes the app's own copy back, and nothing may be added or missing afterwards.

Apps differ, and these are handled where they show:

| App | What it does | What WheelAI does |
| --- | --- | --- |
| Teams, in its app and browsers | Bold, italic or a colour the selection starts with spreads over everything pasted, and a pasted link goes on the selected words instead of replacing them | Pastes an empty paragraph over the selection, then the edit at the caret; the original goes back if that fails (`spreads_format`). An emptied field shows its hint as selected text, which counts as empty |
| Chromium | Reads a list item with the next one's number; leaves blank lines out | `same::untailed`; words are compared, not lengths |
| Safari | Counts a selection with a list a character short | Asks the app's Copy what is selected |
| Chromium editors | A triple click copies an empty line after the text | `Rich::trim` |
| Notes | Reads a table as one character | `Edit::reads` holds the words as the field will read them |
| Office | Its clipboard points back into its own app | Those pointers are left out when a clipboard is saved |

## Your actions

Your own actions are made and changed in the Create action dialog: a name of up to 40
characters, a multi-line instruction (4,096 bytes at most, tidied as an edited prompt is), an icon
and whether it goes on the wheel. Problems show in the dialog, not the status line. Switching an
action off or deleting it takes it off the wheel and the rest close up; Rephrase comes back only
if the wheel would be empty. WheelAI ships seven built-in actions, all on the wheel at first;
anything else is one of your own. Preferences that name an action WheelAI no longer has
(Custom, Summarize, Bullet points, Simplify, Improve prompt and Assertive) load without it: it
comes off the wheel, its shortcut and rewritten prompt go, an old eight-action wheel loses its
eighth if eight remain, and a wheel left empty gets the default (`Preferences::upgrade_wheel`).

A saved action can have one of fourteen Phosphor icons (`wheelai_core::ICONS`, drawn by
`ui::OWN_ICONS`), shown on the wheel, in the list, on the busy badge and on the Actions page.
`Saved::icon` is optional and left out of the file when empty, so preferences written before
icons existed load unchanged; an icon outside the list fails validation.

**Rewritten prompts.** The seven built-in actions in `wheelai_core::DEFAULTS` can have their
prompt rewritten in Actions ▸ Library (`prompts.rs`). `DEFAULTS` holds each action's shipped prompt, which says only what to do with the text: `RULES` already says how to
answer. Each asks for one distinct result (Shorten about two thirds of the words, Fix grammar
the smallest change, Expand the same content said in full, with no length target since one makes the
AI repeat and assume), and shows short before-and-after examples,
since a small model at low effort follows those far better than a description. Keep the examples
unlike the text you test with. Rephrase's is a list of editing rules, kept from a text-improver prompt a WheelAI user
shared. Translate's is a template with `{language}`, and a rewritten one must keep `{language}`
exactly once. The ignored `live_probe` test in `wheelai-ai` (`probe.rs`) runs every default on a few samples
with a signed-in AI (`WHEELAI_PROBE=codex`) and prints the answers; `WHEELAI_PROBE_ACTIONS` picks
actions, `WHEELAI_PROBE_MODEL` a model and `WHEELAI_PROBE_FILE` your own text or HTML. Codex turns
away too many requests, so don't run several at once; the test waits a minute when told to. Judge a
prompt on several kinds of text, among them mixed languages, placeholders and text that reads like
an instruction, and more than once, as answers vary from run to run. `Preferences::prompts` holds only prompts that
differ from the default (`set_prompt` forgets one set back to it), so a person who never edits gets improved defaults
with each release, and the field stays out of the file while empty. `Preferences::instruction`
reads `prompt(id)`, so a rewritten prompt is the action's instruction everywhere it runs. Only
that instruction changes: `wheelai-ai` still sends `RULES` around it, and the answer is checked by
the action's id (`wheelai_core::condenses`: only Shorten and saved actions may leave details out), not its words. Ids are checked for form only, so a file
from a build that offers another action loads and keeps that prompt unused. Once rewritten, the
wheel's tag and the Library row show the prompt's first line instead of the shipped one
(Translate keeps naming its language). The field adds a line on Return and saves on ⌘Return or
Ctrl+Enter (Rune's `return_inserts_newline`), so Return still confirms an IME word.

**Never use in ▸ Choose apps…** (`apps.rs`) opens a picker in the same card: a search box over
a scrolling list of every app in `/Applications`, `/System/Applications` and `~/Applications`,
and one folder down in each (`wheelai_platform::installed_apps`), each with its icon and a
checkbox. Ticking an app keeps it out by bundle ID; unticking removes any exclusion that names it
by ID or by name. When a search matches no app, one button keeps WheelAI out of the typed name,
which is how apps outside those folders are added. On Windows the picker lists the Start menu's
All apps (the shell's Applications folder, `windows/apps.rs`) and keeps an app out by its
executable name, or a Store app by its package family; installed web apps are left out, since
they run inside the browser.

Only each bundle's Info.plist and icon are read. A background thread reads the folders, then
draws icons not yet drawn (`app_icon`: `NSWorkspace.iconForFile` drawn into a 64-pixel bitmap,
which AppKit allows off the main thread) twelve at a time, so the list shows at once and icons
fill in; they're kept for the run. Settings reads the list once per launch when there are
exclusions, so they show with their names and icons.

When Codex, Copilot, Antigravity or `ant` isn't installed, or isn't the signed build, the AI page
shows the makers' own install commands to copy: their installer scripts first, which put the command in
`~/.local/bin`, then Homebrew. On Windows they're the makers' PowerShell installers and WinGet
(`OpenAI.Codex`, `GitHub.Copilot`); a Codex too old for its Windows sandbox gets the same
commands under "Update Codex". `watch_ai` looks again every four seconds and only changes the
row when the result does. AIs that need nothing installed have no install help: OpenRouter
and ChatGPT offer **Sign in…**, and the key-based AIs a masked field (Rune's `SecretInput`) and a link to
their key page.

## Insights

The Insights page shows what WheelAI did, counted on this computer only. `wheelai_core::Stats`
(`usage.rs`) keeps, per local day and in an all-time total, ids and numbers only: how each
action's runs ended (replaced, copied, already fine, turned down, failed, cancelled, undone),
each AI's answers, stand-ins, failures and reply time, Translate's languages, how actions
started, word counts, and the inputs to time saved. Recording takes no text argument, so text
can't reach the file; the app counts words where the text already is and passes the counts.

**Apps and kinds of text.** Capture already identifies the app in front, to refuse terminals and
excluded apps; `Selection::source` now keeps it with the selection as a `Source` (id and name,
`transaction.rs`): the bundle ID on macOS (the executable without one), the Store package family
or lower-case executable on Windows, the ids Never use in keeps. Nothing about the field or its
window is kept. `kinds.rs` sorts each kept result into a kind by a fixed table of app ids,
matched whole and without regard to case (web apps a browser installs match by prefix, as browser
use), and anything else is Other. Browsers count
as one kind, since WheelAI never reads the site's address. The kind is stored with the result, so
a later table change never rewrites history. `Preferences::count_apps` off keeps the kinds and
no app; **Forget apps** removes the apps already counted. The Insights page loads app icons with the
same code as Settings ▸ Never use in.

`tally.rs` hooks into the rewrite flow: `activate` notes how the action started and when choosing
began; `run` closes the choosing time before the AI is asked; the worker times each AI and hands
back numbers; `finish`, `copied`, the failure path and `cancel` record how the run ended, once;
`restore` takes an undone result back out of the day it was counted on (kept with the result, so
an Undo after midnight still finds it). Try it runs count as practice, never as time saved.

The **streak** and the calendar count a day as used when any action ran to an end other than
cancelled (`Day::used`): a result, "Already looks good", an answer turned down or no AI
answering, Try it included.

**Time saved** is `kept × old way − time spent choosing − 2 s per copied result`, never below
zero per action. The old way defaults to 30 s (`OLD_WAY_S`); people set their own from 5 to 120 s
(`Preferences::old_way_s`). The file keeps the inputs rather than seconds, so changing it
recalculates all of history. Choosing is capped at 120 s per action.

**The file** is `usage.json` beside `preferences.json`, written by the same guarded atomic write
(`files.rs`: no links, at most 1 MiB, replaced whole). A link that leads nowhere is refused too,
not taken for a missing file. When the counts outgrow 1 MiB, `Stats::save` makes room: the oldest
days forget which apps they counted, then, only if that isn't enough, go; the totals stay. The page was first called Usage; saved
names such as `usage.json` and `keep_usage` stay, so counts already kept still load. It's saved at most every 15 s from the
tick, and on quit. Days older than 400 are pruned; the total keeps everything. A damaged file is
never overwritten: counting stops and the page offers **Start over**, which keeps it as
`usage.json.bad`. Previews and tests never read or write it. **Reset all settings** (below) and
**Clear** empty it; `Preferences::keep_usage` stops counting without clearing.

**Format rules.** The format only grows: fields are added with defaults, never renamed or
removed, and every change, even an added field, raises `STATS_VERSION`. A file from a newer
WheelAI is left untouched rather than read with fields dropped. `tests/fixtures/usage-v1.json`
is what the first release writes; it's never edited, and every build must load it. Action and AI
ids are checked for form only, so counts for a deleted action or an AI a later build drops stay,
shown as "Removed action" or "Removed AI".

## History

The History page lists the results WheelAI wrote, to copy again. `wheelai_core::History`
(`history.rs`) keeps each result's words, its HTML when it has any (up to 64 KB), the action's id
and name, the app's id and name, the time, and whether it was placed. The selected text, the
prompt and the window are never passed to it, and neither `History` nor `Item` implements `Debug`,
so a result can't be printed into a log.

`finish` and `unkept` keep a result once it's written, or as **Not placed** when it's offered to
copy; `restore` removes the one Undo took back. Try it, and runs that end without a result, keep
nothing. `State::keeping` is the one gate: History is on, the settings could be read and the file
is usable. Unreadable settings fall back to defaults, which say on, so they count as off here.

**Limits.** `Preferences::history_days` (30, 7 or 1), 200 results and the 1 MiB file cap, oldest
first. The tick lets old ones go. Adding an app to Never use in removes its results.
`Preferences::count_apps` off leaves app names out here too.

**The file** is `history.json`, written by `files.rs` a second after a result, so the write never
meets the bubble's animation, and on quit. On macOS it's beside `preferences.json`; on Windows it's
in `%LOCALAPPDATA%\WheelAI\WheelAI\data`, since the preferences' Roaming folder can be copied
between computers. It isn't encrypted: a key in the macOS Keychain is tied to the exact build that
made it unless the app has an Apple Team ID, so macOS would ask for the login password after every
update. A file from a newer WheelAI or a damaged one is left alone and nothing is kept until it's
dealt with. Deletes are written at once, and an empty history has no file.

**Turning it off** warns, deletes the file, then saves the setting. If the file can't be deleted,
History stays on and the warning says so, so off always means nothing is stored. Clear and choosing
fewer days warn the same way, and so does **Settings ▸ Reset all settings** (`State::reset`). Reset
saves the default settings first and deletes nothing if that fails; then it deletes the keys,
insights and history, going on past one that can't be deleted and saying so. Cancel has the keyboard, so Return never deletes. Closing the window
leaves the page, so WheelAI never opens on it by itself. The format follows the same rules as
`usage.json`, with `HISTORY_VERSION` and `tests/fixtures/history-v1.json`.

## Window motion

The window opens at 1200 × 860 points (`first_window` in `main.rs`) and can grow, but never
shrink below 1080 × 780 (`min_window`). On a screen with less room for windows
(`wheelai_platform::work_area`: the visible frame on macOS, the primary monitor's work area on
Windows), both drop to what fits. A page grows with the window up to 960 points, margins
included (`views::PAGE_MAX`); in a larger or full-screen window it stays that wide, centred in
the room beside the sidebar.

A page is a list of sections (`ui::Page`). Each is keyed by the tab and the window's visit, so
switching page or bringing the window forward plays a cascade: the title, then each section
45 ms after the last, rising from below when moving down the sidebar and from above when moving
up (`ui::arrive`). Changes that arrive in the background (an AI connecting, Accessibility
granted, an update, a tick) commit with `Tx::animated`, so they move rather than snap. Status
words crossfade, and the chosen sidebar icon springs up as the highlight slides to it.
Small Orbits sit on an ink plate so they read on light surfaces. `assets/wheelai.svg` is the app
icon; after changing it, run `scripts/make-icon.sh` and commit both it and `assets/WheelAI.icns`,
then run `scripts/make-icon.ps1` on Windows and commit `assets/WheelAI.ico`. On Windows,
`crates/wheelai/build.rs` embeds that icon, version info and `wheelai.exe.manifest` (per-monitor
DPI v2, `asInvoker`) with Rune's `rune-update` `win-resources` emitter, and `main` hands the icon
to Rune (`set_app_icon_resource`) for the window, the taskbar and Alt+Tab.

The Appearance setting is applied app-wide (`ui::scheme`), not just to WheelAI's own colours, so
the parts macOS draws (the overlay's frosted glass, menus, carets and text selection) match when
WheelAI's appearance differs from the system's.

## Updates

`update.rs` runs only in release builds (`WHEELAI_VERSION` set at build time) that run from an
installed `.app` (or, on Windows, from `%LOCALAPPDATA%\Programs\WheelAI`). Every few hours it:

1. asks `api.github.com` for the latest release and compares versions. With a newer one, it reads
   the installed app's own signature (`signer`) and stops if it can't;
2. downloads `WheelAI-<version>-macos.zip` and its `.sha256`, only from this repository's release
   URLs, into a temporary folder beside the app. `curl` writes the file and `progress::watch`
   compares its size with the one GitHub lists to report `Update::Downloading`'s percentage. It
   gives up when the download stalls for 30 seconds or after 30 minutes, or when WheelAI quits. A
   folder left by a WheelAI that was ended partway is cleared after the next launch (`tidy`);
3. checks the SHA-256, the bundle ID and version in `Info.plist`, and `codesign --verify`. If the
   installed app is signed with a certificate, the update must meet the installed app's
   designated requirement;
4. moves the running app aside, moves the new one into place (rolling back on failure), restarts
   by itself once nobody would notice, and meanwhile offers a restart in the menu-bar menu, the
   Home page and Settings.

The running process keeps its executable until it restarts, so nothing changes under the user.

**Restarting by itself** (`update/restart.rs`). `tick` calls `restart_when_away`, which waits for
all of these: Install updates automatically is on and setup is done; the window is closed; the
wheel, a message, a result or its Undo isn't showing; no action, sign-in or search for AIs is
running; no action, prompt or key is left half typed; and nobody has used the keyboard or mouse
for two minutes (`wheelai_platform::idle`). On macOS it reopens with `open -g`, so the app in use
keeps the keyboard.

Any restart leaves `restart.json` beside the preferences (`wheelai_core::Handover`): the time,
whether WheelAI was paused, whether its window was closed, and the update it restarts into. The
next run (`State::read_note`) stays paused, and keeps the window closed even with the icon
hidden, only when the note is under ten minutes old. If the update is the version now running,
Home says so until the window closes. If it isn't, the update didn't take: WheelAI doesn't restart
for that version by itself again, and Restart stays.

On Windows (`update/win.rs`) steps 1–3 are the same with `WheelAI-<version>-windows-<arch>.zip`
and Authenticode: an installed exe signed with a certificate only takes an update signed by the
same subject, and an unsigned one relies on HTTPS and the SHA-256. The update waits in
`%LOCALAPPDATA%\Programs\.WheelAI-update`; on restart or quit the new exe is run with `--update`
(`setup.rs`) and installs itself with Rune's per-user installer, which closes WheelAI, swaps the
folder and relaunches it. If the installer fails, which puts the old folder back, `--update` opens
the WheelAI that's still installed.

## Identifiers

| Identifier | Used for |
| --- | --- |
| `app.WheelAI.WheelAI` | The macOS bundle ID, which Accessibility permission and the updater check |
| `app.wheelai.desktop` | Rune's app ID: single instance, the tray; on Windows also the AppUserModelID and the Uninstall key |
| `("app", "WheelAI", "WheelAI")` | The preferences folder |
| `wheelai` | The Windows Run value for Open at login |
| `app.WheelAI.Test` | The updater's test bundle |

Don't change one that has shipped: macOS would forget Accessibility permission, Windows would
lose the tray icon's place and leave a second Uninstall entry.

## Windows

The same app, built from the same views, with a Windows platform layer underneath. The plan and
every decision are in [docs/windows](../windows/README.md); what has been checked against real
apps is in [compatibility.md](../windows/compatibility.md). Windows is released with macOS: a
`setup.exe` and zip for x64 and arm64, made by `rune bundle`, and `scripts/install.ps1`.
The exe is its own installer and uninstaller (`setup.rs`).

**Reading and writing text** (`wheelai-platform/src/windows/`):

- `worker.rs`: one thread owns UI Automation. Every call another app answers runs there with a
  timeout, so a hung app can only hold up that thread, and the caller fails closed.
- `target.rs`: refuses WheelAI itself, apps running as administrator, terminals (`terminals.rs`,
  shared with macOS, which now refuses them too) and excluded apps, by executable or package
  name, before any text is read.
- `text.rs`: the focused element's `TextPattern` selection, after checking that it belongs to the
  window in front and isn't a password. Only the selected range is read. A read from VS Code's
  editor that may be cut short (`monaco.rs`, shared with macOS) is refused, and one that shows
  nothing because VS Code's accessibility support is off says how to turn it on.
- `write.rs`: rung R1 sends `EM_REPLACESEL` to classic edit windows, an undoable edit; anything
  else, and all formatted text, gets rung R3, a paste. Before writing, the selection must still be the captured one; after,
  the field is read back, and for a paste read again a moment later to make sure it stayed.
  WheelAI's own Ctrl+C (to read formatting) and Ctrl+V carry a marker (`INJECTED`) and wait for the
  person to let go of modifier keys; if they're still held after half a second, nothing is
  copied or pasted.
- `clipboard.rs`: the paste saves the clipboard first and restores it once the edit is
  confirmed, unless something new was copied meanwhile. A clipboard that can't be put back
  exactly isn't touched: the result is offered to copy instead.
- `mod.rs`: the overlay never takes the foreground from a click (`WS_EX_NOACTIVATE`), and when
  the wheel lets go of the keyboard, the app that had it gets it back (`return_keys`).
- `system.rs`: installed keyboard layouts (the CJK check), what a chord types on the current
  layout (the AltGr warning when recording) and opening `ms-settings:` pages.

**Providers** (`wheelai-ai/src/win.rs`): each Codex, Copilot or Antigravity run, and the warm
ACP processes, lives in a Job Object that kills everything it started when the run ends or WheelAI
exits. The job holds one process, so an AI CLI can't start any other program; only sign-in,
which opens the browser, may. An executable runs only with a valid Authenticode signature from
its maker ("OpenAI OpCo, LLC", "GitHub, Inc." or "Google LLC"), checked with revocation; npm
copies, signed by none of them, are refused. Codex runs in its MXC Windows sandbox (`windows.sandbox="mxc"`), which needs Windows 11
24H2 and a recent Codex; otherwise Codex shows why and Copilot stays available. The API AIs use
the signed `curl.exe` in System32 and keep keys in Credential Manager as generic credentials
named `WheelAI/<id>`, readable only by the signed-in user.

**The app** keeps one copy running (`rune::single_instance`; a second launch opens the window
through `on_reopen`), re-registers shortcuts every 60 s, after sleep and on a keyboard-layout
change (`shortcuts::keep_armed`), and turns Open at login on through the Run key only when
running from `%LOCALAPPDATA%\Programs\WheelAI\`. Under a contrast theme, or with Transparency
effects off, `ui::for_system` swaps the palette for the system colours or opaque fills.
