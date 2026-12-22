# Memory plan

Status: built, with the two-minute limit. See [Results](#results), which also correct two numbers
below.

Goal: WheelAI uses little memory and no CPU while it waits, with every feature kept.

## What was measured

On the dev build, macOS 26.7 (Apple silicon), 22 December 2026, using `footprint` (the number
Activity Monitor shows as Memory).

| State | WheelAI | AI apps it started | Total |
| --- | --: | --: | --: |
| Installed app, 6 minutes after launch, window closed | 50 MB | Copilot 90 MB, Antigravity 123 MB | **about 264 MB** |
| The same app, 15 minutes after launch | 50 MB | none | 50 MB |
| Isolated copy, window never opened | 22 MB | none | 22 MB |
| Isolated copy, window open on Home | 143–195 MB, up to 14% CPU | none | 143–195 MB |
| The same, with Orbit's idle animation off | 43–50 MB, 0.2–2% CPU | none | 43–50 MB |
| Prototype: Orbit blinks, then rests | 37–42 MB, about 142 MB while blinking | none | 37–42 MB |
| Prototype, after closing the window | 35 MB | none | 35 MB |

The app is already light when it rests. Two things stop it from resting.

### 1. It starts AI apps nobody is using

At launch, `refresh_all` checks every AI WheelAI knows, on the list or not. Checking Copilot or
Antigravity means starting its app, and the shared engine then keeps it running for ten minutes.
On this Mac the list is Codex and Copilot, yet Antigravity ran too: 123 MB for an AI that was never
added. **Check again** and **Reset** do the same.

### 2. The open window never stops drawing

Orbit is the sidebar logo, so it is on every page. Its blink is an endless loop, so the window
redraws all the time to show a quarter-second blink every 4.6 seconds. Rune gives memory back once
a window has drawn nothing for two seconds, and that moment never comes. About 100 MB of the total
is graphics memory that is returned as soon as drawing stops.

## The plan

### Step 1. Start only the AI apps on the list

`fix(app): check only the AI apps on the list`

- `State::looked_at` already keeps `ant` alone until its entry is on the list. Extend it to every
  AI reached through an app: Codex, Copilot and Antigravity.
- Key-based AIs are checked as they are now. They start no app.
- What changes: adding Copilot or Antigravity shows "Connecting…" for 2 to 4 seconds. Today that
  work has often already happened at launch.
- Saves 123 MB on this Mac after launch.

### Step 2. Close an AI app once it isn't needed

`perf(ai): end an AI app after a check and sooner when idle`

- **After a check:** `acp::catalog` ends the app it started once it has read the account. An app
  that was already running for actions stays, and so does one the wheel is getting ready.
- **After an action:** `IDLE` goes from ten minutes to two, and the reaper looks every 15 seconds
  instead of every 60.
- Opening the wheel still gets the first AI ready, as it does now.
- **The cost:** an action run straight from its own shortcut, with no wheel, waits for the app to
  start if it hasn't been used for two minutes. Measured without sending a prompt: about 2.2 s for
  Copilot and 3.5 s for Antigravity. Today that wait comes after ten minutes. Codex and the
  key-based AIs don't change, because WheelAI never keeps them running.
- Saves 90 MB after launch on this Mac, and 90 to 123 MB from two minutes after an action.

### Step 3. Let the window rest between blinks

`perf(app): let the window rest while Orbit is idle`

- The blink becomes a one-off animation that the existing 125 ms tick starts every 4.6 seconds, so
  it looks the same and draws only while it plays.
- The marks beside Orbit loop endlessly too: the z's while paused, and the drop when something
  needs you. Each plays once per beat instead. This is the one small visible change.
- The floating button uses the same Orbit, so its panel gets the same beat.
- Loops that show work in progress (Thinking, spinners) stay as they are. They are short.
- `mascot.rs` is 746 lines, so the blink moves to its own small module.
- Saves about 100 MB and most of the CPU use while the window is open. Memory still rises for a
  moment at each blink.

### Step 4. Check it and write it down

`docs: describe how WheelAI stays light`

- Tests:
  - an AI app that isn't on the list isn't looked at, and is once it's added;
  - a check ends the app it started, and leaves one already in use;
  - an idle Orbit has no endless loop, and still blinks.
- Measure again with the same method: after launch, on every page, after closing the window, and
  after 20 wheel openings to catch slow growth.
- By hand: rewrite with Codex, Copilot and Antigravity; add and remove an AI; pause and resume; use
  the floating button.
- `docs/architecture/README.md` gets the two-minute limit and the rest rule. `docs/testing/README.md`
  gets the measuring steps.
- All the usual checks for macOS and Windows, then the dev build is installed.

## Targets

| State | Today | Target, AI apps included |
| --- | --: | --: |
| A minute after launch, window closed | about 264 MB | 40 MB or less |
| Window open and idle | 143–195 MB, plus any AI apps | 60 MB or less between blinks |
| Window closed again | 50 MB | 50 MB or less |
| CPU with the window open and idle | up to 14% | under 2% |

A window filling a large screen needs more than the 1200 × 860 one measured here.

## Results

Measured on the finished build the same day, on a Retina display.

| State | Before | After | Target |
| --- | --: | --: | --: |
| A minute after launch, window closed, AI apps included | about 264 MB | **26 MB** | 40 MB |
| Window open, idle and in plain view | mostly 192 MB | **87 MB**, 191 MB for about a second at each blink | 60 MB, missed |
| CPU with the window open and idle | 6–11% | **mostly 0.2–0.3%**, about 3% at a blink | 2% |
| Window closed after visiting several pages | 50 MB, pages visited not noted | **71 MB**, the same after five more openings | 50 MB, missed |

- **The 60 MB target was wrong.** The 37 to 50 MB measured before with the window open came from
  windows that other windows covered, when Rune gives back nearly everything. A window in plain
  view needs 49 MB for its own picture at this size, which can't be saved. After visiting several
  pages, the open window rests at about 103 MB.
- **After closing**, about 35 MB is what the app keeps for the pages visited, and 17 MB is window
  picture. It doesn't grow.
- **Behind another app** (added later the same day), Orbit doesn't blink. A visible window that isn't
  in use stays at 89 MB with no peaks, and CPU averages 0.1% instead of about 1.5%.
- **Check again** starts only the listed AIs' apps, and they are gone within about three seconds.
- **Not checked:** Windows, repeated wheel openings, and the two-minute limit after a real action.
  Tests cover the limit with a stand-in app.

## Looked at, not planned

- **Not preparing the wheel at launch:** saves 6 MB, and the first wheel would open slower.
- **Fewer frame buffers for the window:** Rune warns that it makes scrolling stutter at 60 Hz.
- **Drawing without the graphics chip:** more CPU, and the glass effects need it.
- **A different memory allocator or a smaller program file:** the app rests at 22 MB, so there is
  little to win.
- **Removing Orbit's animations:** not needed once they stop looping.

## Not known yet

- **Windows wasn't measured.** The causes are in shared code, so the fixes apply there, but the
  numbers will differ.
- **What the 100 MB of graphics memory is.** It looks like working memory the graphics driver holds
  while a window draws. The measurements show that it goes away at rest, not what it is.
- **Pages other than Home** weren't measured one by one. Step 4 covers them.

## Decided

An unused AI app stays running for **two minutes**. Ten minutes, as before, would avoid the 2 to
3.5 second wait for longer, and cost 90 to 123 MB for that time.
