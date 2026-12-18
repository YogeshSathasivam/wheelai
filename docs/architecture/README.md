# Architecture

WheelAI is a Rust workspace with four crates. The app is drawn with
[Rune](https://github.com/anomalyco/rune), pinned to one revision in `crates/wheelai/Cargo.toml`.

```
wheelai ──► wheelai-core       preferences, actions, edit transactions
   │   └──► wheelai-platform   read and replace the selection (macOS AX / Windows UIA)
   └──────► wheelai-codex      run Codex or Copilot, isolated
```

## The rewrite flow

`crates/wheelai/src/workflow.rs` drives one action from start to finish:

1. **Capture.** A shortcut fires and `wheelai-platform` reads the focused element's selection
   through the Accessibility API. Password fields and excluded apps are refused.
2. **Choose.** The overlay (`panel.rs`) shows the wheel, a list or the instruction prompt. Quick
   Rephrase and per-action shortcuts skip this step.
3. **Rewrite.** `wheelai-codex` sends only the selected text and the action's instruction to
   the chosen provider, and falls back to the other one if allowed.
4. **Replace.** A `Transaction` (`wheelai-core/src/transaction.rs`) checks that the field
   still holds the captured text, writes the result and confirms it landed. Apps that ignore
   Accessibility edits get a paste fallback (`wheelai-platform/src/paste.rs`) that restores the
   clipboard.
5. **Undo.** The toast's Undo writes the original back under the same checks, for a few
   seconds (Settings ▸ Undo available for). A coral ring round Orbit's face drains over that time, and the button counts
   the seconds down (`State::tick` updates its `LiveText`, so the view isn't rebuilt). Status capsules show Orbit close
   up (`Orbit::close_up`), its face filling the circle with the wedges' tips round the rim, so its
   expression reads at capsule size.

A message that has a known way forward offers it as a button and stays up for seven seconds:
**Open AI settings** when an AI is missing, signed out, out of usage or unreachable, **Allow…**
for Accessibility, and **Resume** when WheelAI is paused. `status::Fix::of` maps only
WheelAI's own messages; anything else shows without a button.

Any step that sees something unexpected stops without editing and says why.

## Providers

`wheelai-codex` runs the providers' own signed command-line tools, never their APIs or
credentials:

- **Codex:** the `codex` CLI, version-checked, with every feature, tool and web search turned
  off, in a temporary folder.
- **Copilot:** the `copilot` CLI with no tools, MCP servers or custom instructions. A warm
  `copilot --acp` process (`warm.rs`) keeps replies to about three seconds.

## The app crate

| File | Role |
| --- | --- |
| `main.rs` | App state, the menu-bar menu, startup and timers |
| `views.rs`, `pages.rs`, `providers.rs`, `shortcuts.rs` | The window's pages. A control lives on the page of the thing it changes: how the wheel shows and where Translate goes on Actions, the floating button with the wheel's shortcut, app-wide choices, Reset and Quit in Settings, and only information on About |
| `panel.rs` | The overlay: wheel, list and prompts, and its keys |
| `status.rs` | The overlay's status capsules, and the step each message offers |
| `reaction.rs` | What each action means to the person using it: its line on the wheel, the words while it runs, what changed once it's done, Orbit's celebration and the face for each message |
| `welcome.rs` | The first run on Home: allow Accessibility, connect an AI, try a first rewrite |
| `icons.rs` | Every icon, from [Phosphor](https://phosphoricons.com) (MIT): regular weight, filled for the sidebar's chosen page. Copy new ones from `@phosphor-icons/core` |
| `ui.rs` | Orbit's palette, type scale, icons and shared controls |
| `mascot.rs` | Orbit, the mascot: drawn from vector parts, its moods and their motion, and the menu-bar glyph |
| `login.rs` | Open at login through macOS Login Items |
| `update.rs` | Automatic updates from GitHub Releases |

## Orbit

WheelAI's mascot and logo is Orbit: the action wheel with a face. Its eight soft wedges are the
eight actions, and the coral one is the action that's picked or running.

| Colour | Hex | Where |
| --- | --- | --- |
| Ink | `#10303B` | App icon plate, primary buttons and text in light mode, dark-mode surfaces |
| Mint | `#7DE3CC` | The wheel, accents and primary buttons in dark mode |
| Teal | `#1A9C82` | Accents in light mode: focus rings, switches, the selected tab |
| Cream | `#FFF4DF` | Orbit's face, text on ink |
| Coral | `#FF8C78` | The picked action in the overlay's wheel |

The overlay's wheel is Orbit itself, on its ink plate in both appearances: each wedge holds an
action, the coral wedge springs the short way round to the one picked, and Orbit's eyes follow
it. The wedges bloom open one after another, and the picked action's name shows on a tag under
the wheel, so the pointer stays at the wheel's centre. The arrow keys pull the pick one wedge
towards their side of the wheel (Tab steps clockwise); once the keyboard is used, each wedge
shows its number. The Actions page uses the same Orbit to arrange the wheel, and the list view
and prompts show a small Orbit looking at them.

`mascot.rs` draws Orbit from vector shapes (plate, wedges, face, eyes) so each part moves on its
own, at any size. Its moods:

| Mood | Looks | Moves | Shown |
| --- | --- | --- | --- |
| Idle | Big eyes, small smile | Blinks every few seconds | Wheel, floating button, sidebar, Home |
| Thinking | Eyes up, flat mouth | The coral wedge hops round the ring; Orbit breathes | While an action runs |
| Happy | Closed smiling eyes, open mouth | Spins once, bounces, sparkles twinkle | Text replaced or copied; tapping Orbit on About |
| Oops | Worried eyes, wavy mouth | Shakes its head; a sweat drop comes and goes | Something failed; Home while Accessibility is off |
| Puzzled | Eyes up to one side, crooked mouth | Tilts its head; a question mark bobs | Nothing to work on yet: no selection, the text moved, a read-only field |
| Sleepy | Closed eyes, "z z" | The z's fade in and out | Paused |

Happy acts out the action that finished (`Cheer`): Shorten, Summarize and Bullet points squish
down and spring back, Expand puffs up, Fix grammar nods twice, Friendly bounces with hearts,
Professional and Assertive tip over and snap upright, Translate turns twice. Other actions spin,
wink or hop, picked at random. In a capsule's close-up the sparkles and hearts sit on the wedges
with a cream outline, clear of the coral one.

## The moment of use

- **Choosing.** The wheel's tag shows the picked action's name and a line on what it does. Moving
  the pick gives a trackpad tick (`Haptic::Selection`), and choosing a firmer one. The chosen
  icon flies from its wedge to a mint badge on Orbit in the busy capsule (`El::matched`, id
  `act-<action>`); under Reduce Motion it just appears there.
- **Waiting.** The capsule's words move on: the action's name, then an action-specific line at
  2.5 s ("Trimming it down…"), "Almost there…" at 5.5 s and "Taking a little longer…" from 9 s.
  `State::tick` advances the phase.
- **Done.** The capsule says what changed instead of "Replaced": "8 words shorter", "3 fixes"
  (a word-level diff), "In Tamil", "2 points", "Friendlier". It's worked out from the text before
  and after when the result arrives, and neither is kept or logged.

Under Reduce Motion the moods hold still, except the thinking hop, which shows work is going on.

## First run

Until it's finished, Home walks through three steps (`welcome.rs`): allow Accessibility,
connect an AI (`State::route` succeeds), and a first rewrite (`State::tried`, set when the overlay
shows Done). Each step reads live state, so a step done in System Settings or on the AI page
ticks here too; `track_first_run` notices it on the next tick and Orbit cheers for a few
seconds. **Skip for now** or **Done** ends it, and Home shows status instead.

When Codex or Copilot isn't installed, or isn't the signed build, the AI page shows the makers'
own install commands to copy: their installer scripts first, which put the command in
`~/.local/bin`, then Homebrew. `watch_ai` looks again every four seconds and only changes the
row when the result does.

## Window motion

A page is a list of sections (`ui::Page`). Each is keyed by the tab and the window's visit, so
switching page or bringing the window forward plays a cascade: the title, then each section
45 ms after the last, rising from below when moving down the sidebar and from above when moving
up (`ui::arrive`). Changes that arrive in the background (an AI connecting, Accessibility
granted, an update, a tick) commit with `Tx::animated`, so they move rather than snap. Status
words crossfade, and the chosen sidebar icon springs up as the highlight slides to it.
Small Orbits sit on an ink plate so they read on light surfaces. `assets/wheelai.svg` is the app
icon; after changing it, run `scripts/make-icon.sh` and commit both it and `assets/WheelAI.icns`.

The Appearance setting is applied app-wide (`ui::scheme`), not just to WheelAI's own colours, so
the parts macOS draws (the overlay's frosted glass, menus, carets and text selection) match when
WheelAI's appearance differs from the system's.

## Updates

`update.rs` runs only in release builds (`WHEELAI_VERSION` set at build time) that run from an
installed `.app`. Every few hours it:

1. asks `api.github.com` for the latest release and compares versions;
2. downloads `WheelAI-<version>-macos.zip` and its `.sha256`, only from this repository's release
   URLs, into a temporary folder beside the app;
3. checks the SHA-256, the bundle ID and version in `Info.plist`, and `codesign --verify`. If the
   installed app is signed with a certificate, the update must meet the installed app's
   designated requirement;
4. moves the running app aside, moves the new one into place (rolling back on failure) and offers
   a restart in the menu-bar menu, the Home page and Settings.

The running process keeps its executable until it restarts, so nothing changes under the user.

## Windows

The platform layer has a Windows UI Automation probe and the app builds and passes its checks on
Windows in CI, but selection capture and replacement aren't finished there yet.
