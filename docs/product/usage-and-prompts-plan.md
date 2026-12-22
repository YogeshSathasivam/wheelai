# Plan: a Usage page and editable action prompts

**See what you use most, and make the built-in actions say what you want, on Mac and Windows**

*Version 3, written 22 December 2026. Version 2 added **time saved** (section 3.8) and **kept
across updates** (sections 3.9 and 4.6). Version 3 adds **where you use it**: the apps and the
kinds of text (section 3.10), what to borrow from Wispr Flow's Insights (section 3.11), and sets
the old round trip to **30 s**. Status: **approved** (owner, 22 December 2026: every
recommendation in section 10 accepted) and **built**. A record of the plan: for how it works today,
see [the architecture](../architecture/README.md#insights). The page is now called **Insights**.
Custom, Summarize, Bullet points, Simplify, Improve prompt and Assertive, which it mentions, were
removed later the same day. Every file and line count below was read from `main` at `c7ff0e3`.*

> **Progress.** Phases A1 and A2 (editable prompts) are built: `wheelai-core/src/prompts.rs`,
> `Preferences::prompts`, and the editor in `wheelai/src/prompts.rs`, which opens under the
> action's row in the Library with a pen at the row's end. As built, an edited row's detail reads
> "Your prompt: …" in place of a separate Edited chip, and `Preferences::prompts` allows 32
> entries.
>
> Phase B (usage) is built: `files.rs`, `days.rs` and `usage.rs` in `wheelai-core`, `tally.rs`
> and `usage_page.rs` in the app, `Tab::Usage` and the `usage`, `usage-empty` and `usage-off`
> scenes. As built, it differs from the plan in a few ways:
> - The summary shows four figures: time saved, actions run, words rewritten and the most used
>   action. The AI that did most of the work is the top row of the AIs group.
> - The streak and calendar count days WheelAI was used: any action that ran, Try it included,
>   whether or not it changed the text ("Already looks good", turned down or failed count;
>   cancelled doesn't). Time saved still counts only kept results.
> - Day records already hold `apps` and `kinds` (empty until phase E), so format v1 is complete
>   at release. Any later change, even an added field, raises the version.
> - A newer WheelAI's file is left untouched, but isn't shown.
> - The AIs group links to the AI page instead of repeating each plan's window.
> - Keep usage stats lives only on the Usage page, one control in one place.
> - A copied result counts when it's copied. A result offered to copy and never copied counts as
>   cancelled.
>
> Phase E (apps and kinds of text) is built: `Source` and `Selection::source` in
> `wheelai-core`, filled in by both platforms; `kinds.rs`; `usage_apps.rs` with What you rewrite
> and Where you use it; `Preferences::count_apps` and Forget apps; the `usage-apps` and
> `usage-no-apps` scenes. As built, it differs from the plan in a few ways:
> - `Source` lives in `wheelai-core` (the trait names it) and needs no new native calls.
> - Each app row always shows its kind and two top actions, instead of opening on a press.
> - Keeping an app out is one row, Open Settings, under the list, rather than a button per app.
> - The ids in `kinds.rs` read from real installs are the macOS ones listed in
>   `docs/windows/compatibility.md`; the Windows ids are still to be checked there.
> - "9 apps" in the corner isn't shown; the list says how many more there are.
>
> - The streak calendar fills the card's width, showing as many weeks as fit (16 to 53), with weekday names, today outlined
>   and a Less–More key, under three figures: current streak, best streak and active days.
>
> Both features are built. What's left is testing by hand on both platforms (section 8).

---

## 0. The short version

- **A new Usage page** in the sidebar shows, for the last 7 days, 30 days or all time: how many
  actions ran, which actions are used most, which AIs did the work (and how often a backup stood
  in), how fast each answered, how often a result was undone, and how many words went through.
- **Where you use it.** Which apps you rewrite in most (Slack, Mail, ChatGPT …, with their
  icons), and what kind of text it was: **AI prompts, messages, emails, documents, code, in a
  browser** or other, shown as one bar with a share for each, as Wispr Flow's "Apps on desktop"
  does. The kind comes from the app (and Improve prompt always counts as an AI prompt), never from
  reading what you wrote.
- **Counts and app names only, on this computer only.** No selected text, no AI answers, no typed
  custom instructions, no window titles, web addresses or field names are ever stored. One small
  file next to the preferences, a switch to turn it off, and a **Clear** button.
- **Time saved, estimated honestly.** For every result you keep, WheelAI counts the old copy,
  switch, prompt, paste, copy and paste-back round trip (**30 s** by default, a figure you can
  adjust), minus the time you actually spent on the wheel. It never counts the AI's own wait,
  undone results or failures, and it always says "about".
- **Kept across updates.** Updates replace only the app, never the folder that holds
  preferences and usage, on both platforms. Format rules (section 3.9) make sure every later
  version reads today's file and never throws counts away.
- **Every built-in action's prompt can be edited** on the Actions page: Rephrase, Shorten, Fix
  grammar, Professional, Friendly, Expand, Translate, Summarize, Bullet points, Simplify, Improve
  prompt and Assertive. **Restore default** puts the shipped prompt back. Your own saved actions
  can already be edited today; Custom has no prompt to edit, since you type it each time.
- **The safety rules don't change.** An edited prompt replaces only the action's instruction.
  WheelAI's fixed rules (treat the text as untrusted, keep names, numbers and links, no tools)
  still wrap every request, and every answer is still checked before it is written.
- **Both platforms get the same thing**, built from the same views. Section 6 lists what differs
  underneath and what must be checked by hand on each.
- **About 11–13 working days** in total: 2 for prompts, 5–6 for usage and time saved, 2–3 for
  apps and kinds of text (both platforms report the app), 2 for testing on both platforms and
  docs. Prompts can ship on their own first.

---

## 1. What the user asked

From a user's feedback after their first successful run:

1. *A usage page: the commands they use the most, and how much AI they used.*
2. *Being able to edit the default prompt for commands.*

And from the owner, on reading version 1:

3. *Usage must survive app updates.*
4. *A time saved figure: roughly how much time WheelAI saved compared with the old way of
   going back and forth between an AI and the other app.*

And on reading version 2, with screenshots of Wispr Flow's Insights page:

5. *Which apps WheelAI is used in most.*
6. *What kind of text was rewritten: AI prompts, messages or something else.*
7. *The old round trip is about 30 s.*

"Commands" are what WheelAI calls **actions**. "How much AI I used" can mean two things, and
the page answers both:

- **Which AIs ran my actions, and how often.** New: WheelAI doesn't count this today.
- **How much of my plan is left.** Already known for Codex and OpenRouter on the AI page
  (`ai::Usage`: percent used and when it resets). The Usage page repeats it in one line per AI
  and links to the AI page.

---

## 2. Where we are today

| Topic | Today | Where |
| --- | --- | --- |
| Built-in actions | 15 entries: `wheel`, `pause`, then 13 actions with a fixed name and instruction | `wheelai-core/src/lib.rs` `ACTIONS` |
| Prompt sent | `Preferences::instruction(id, input)` picks the instruction; `translate` is built as `"Translate into {lang}"`, `custom` is the typed text | `wheelai-core/src/settings.rs:195` |
| Safety rules | `RULES` (fixed) + the instruction + the text, as JSON. APIs get `RULES` as their system prompt | `wheelai-ai/src/lib.rs:46`, `api.rs:340` |
| Answer checks | `validate_output`: no commentary, no invented or (unless the action condenses) lost names, numbers, links | `wheelai-core/src/lib.rs:109`, `workflow.rs:40` |
| Saved actions | Name, instruction, icon, on/off, editable on Actions ▸ Your actions | `pages.rs:181` |
| Wheel blurbs | A fixed line per built-in action; a saved action shows the first line of its instruction | `reaction.rs:7` |
| Preferences | One JSON file, `deny_unknown_fields`, validated, written atomically (temp file + rename), 1 MiB cap | `settings.rs:321`, `:379` |
| Preferences folder | macOS `~/Library/Application Support/app.WheelAI.WheelAI/`, Windows `%APPDATA%\WheelAI\WheelAI\config\` (`directories::ProjectDirs`) | `main.rs:128` |
| Usage counting | **None.** README ▸ Privacy promises "no history … or analytics" | `README.md:170` |
| Plan usage | Codex/OpenRouter usage window per AI, shown on the AI page | `wheelai-ai/src/lib.rs:67`, `ai_page.rs:124` |
| Pages | `Tab`: Home, Actions, AI, Shortcuts, Settings, About | `main.rs:42`, `views.rs:15` |
| Multi-line text field | Rune's `text_input` grows to several lines (Home's Try it field) | `views.rs:305` |
| Local date | `rune::LocalTime` (year, month, day, hour, offset) on both platforms | `tips.rs:98` |
| Uninstall | Windows `--uninstall --purge` removes the whole preferences folder | `setup.rs:26` |

Files already close to the 1,000-line ceiling (target 750): `panel.rs` 748, `ui.rs` 744,
`macos.rs` 719, `mascot.rs` 709. This plan adds **nothing** to `panel.rs` or `ui.rs` beyond a
one-word argument change.

---

## 3. Feature A: the Usage page

### 3.1 What the page shows

Top to bottom, as groups on one page (no nested cards, three view levels at most):

```
Usage                                       [ 7 days | 30 days | All time ]

  About 38 min       128 actions        3,410 words        Rephrase        Codex
  saved              run                rewritten          used most       did most of the work

  From shortcut to done in 4.2 s on average.                      [How it's worked out ›]

Streak  5 days · Best 12 days
  Sep      Oct      Nov      Dec
  ▪▫▪▪▫▪▪▪▫▪▪▫▪▪▪▪   (a calendar: one square a day for the last 16 weeks, darker = more)

What you rewrite                                                         9 apps
  [██████████████████████████▓▓▓▓▓▓▓▓▓▒▒▒▒░░]   (one bar, a colour per kind)
  ■ AI prompts       41%
  ■ Messages         27%
  ■ Emails           14%
  ■ Documents        11%
  ■ In a browser      7%
  □ Code                                    Try ›

Where you use it
  [Slack icon]   Slack           ███████████  34
  [Mail icon]    Mail            ██████        19
  [icon]         ChatGPT         █████         16
  [icon]         Google Chrome   ███           11
  …

Your actions
  ✦ Rephrase        ██████████████  52    Undone 3 times
  ✂ Shorten         ███████          24
  ✓ Fix grammar     █████            18
  ⇄ Translate       ███              11    Tamil 8 · French 3
  ★ Standup notes   ██                7    (your action)
  …

AIs
  Codex             ███████████████ 101   answers in 3.1 s on average
  OpenRouter        ████             27   stood in 9 times
  Copilot                             0   couldn't answer 4 times
  Codex plan: 40% used, resets in 2 h                          [Open AI page]

How you start actions
  Wheel 61 · Your shortcuts 48 · Floating button 12 · Try it 7

Time saved
  Your old way took about               [ − 30 s + ]
  Each result you keep counts the old round trip minus the time you spent choosing.
  The AI's wait, undone results, failures and Home's Try it field count nothing.

Keep usage stats on this computer      [switch]
  Counts only. Your text, the AI's answers and what you type are never kept.
Clear usage…                           [danger button, click twice]
```

- **Period** is a segmented control (`ui::segmented`), not saved to preferences.
- **Summary row:** five figures, each a number over a short label. "Used most" and "did most of
  the work" are names, not counts. Time saved comes first, always worded "About …", and opens
  the Time saved group (section 3.8). Under the row, the average time from shortcut to done.
- **Streak:** a calendar of the last 16 weeks, one square per local day, shaded by actions that
  day (four steps: none, a few, some, many, relative to the person's own busiest day). The streak
  is the run of days with at least one kept result, ending today or yesterday; when it has ended,
  "Ended Saturday · Start again today", as Wispr Flow words it. Best streak alongside. It replaces
  version 2's Activity bars, from the same daily counts. It doesn't follow the period control.
- **What you rewrite** and **Where you use it:** section 3.10.
- **Your actions:** every action with at least one run in the period, most used first. Bar
  length is relative to the top action. A second line appears only when there's something to
  say: undo count, or the top translation languages for Translate. Saved actions show their
  current name; a deleted one shows as "Removed action".
- **AIs:** each AI that took or refused at least one action in the period: answers, share,
  average reply time, times it stood in as a backup, times it couldn't answer. Under it, one line
  per AI with a known plan window (reuses `ai_page::wait`) and **Open AI page**.
- **How you start actions:** wheel or list, own shortcut (Quick Rephrase included), floating
  button, Home's Try it field.
- **Empty state:** small Orbit (Idle) and "Run an action and it shows up here." When stats are
  off, the page says so and offers the switch, with counts kept until cleared.
- **Unreadable file:** "Usage couldn't be read." with **Start over** (section 3.5).

### 3.2 What is counted, and what never is

| Counted (numbers and fixed ids only) | Never stored or logged |
| --- | --- |
| Action id (`rephrase`, `user-…`, `custom`) and how it ended | The selected text, before or after |
| Which AI (`codex`, `groq` …) answered, couldn't, or was refused, and its reply time in ms | The AI's answer, or any provider message |
| Word counts of the selection and the result | Custom's typed instruction; an edited prompt's words |
| Time spent choosing (shortcut to action start) and from shortcut to done, in ms, summed per day | When in the day anything happened |
| Translate's target language (a validated language name, as `recent_languages` already keeps) | Window titles, web addresses, document or chat names |
| The app: its id (bundle ID, package family or executable name, as exclusions already keep) and the name it shows, plus the kind of text (section 3.10) | The field's label, its web page classes, or anything else read about the field |
| How the action was started | Clipboard, keystrokes, timestamps finer than a day |

The record function takes only typed values (`&str` ids that pass the existing id checks,
numbers and enums), never a text argument, so a later change can't slip content in by accident.
Nothing leaves the computer: no network code touches the file.

### 3.3 Data model (`wheelai-core/src/usage.rs`, new, ~380 lines with tests)

Named `Stats` so it doesn't clash with `wheelai_ai::Usage` (the plan window).

```rust
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct Stats {
    pub version: u8,                    // 1
    /// Local day the counting started, "YYYY-MM-DD".
    pub since: String,
    /// One entry per local day with any activity, "YYYY-MM-DD" → that day. Kept 400 days.
    pub days: BTreeMap<String, Day>,
    /// Everything since `since`, so All time survives the pruning of old days.
    pub total: Day,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct Day {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub actions: BTreeMap<String, Act>,   // action id → counts
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ais: BTreeMap<String, AiTally>,   // AI id → counts
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub languages: BTreeMap<String, u32>, // Translate's targets
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub apps: BTreeMap<String, AppTally>, // app id → name and counts (section 3.10)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub kinds: BTreeMap<String, u32>,     // "prompts", "messages" … → kept results
    #[serde(default)]
    pub starts: Starts,                   // wheel, shortcut, floating, try_it
    pub words_in: u64,
    pub words_out: u64,
}
pub struct Act { pub replaced: u32, pub copied: u32, pub no_change: u32,
                 pub refused: u32, pub failed: u32, pub cancelled: u32, pub undone: u32,
                 /// Results kept in another app (replaced and not undone, or copied), and how
                 /// many of those were copied: the inputs to time saved (section 3.8).
                 pub kept: u32, pub kept_copied: u32,
                 /// Time spent choosing for the kept results, each capped at 120 s.
                 pub pick_ms: u64,
                 /// Shortcut to done for every replaced or copied result, for the average.
                 pub done_ms: u64 }
pub struct AiTally { pub answered: u32, pub stood_in: u32, pub unavailable: u32,
                     pub refused: u32, pub ms: u64 }
/// The name is the latest one seen, so a renamed app shows its new name.
pub struct AppTally { pub name: String, pub kind: String, pub actions: u32, pub kept: u32 }
pub enum Outcome { Replaced, Copied, NoChange, Refused, Failed, Cancelled }
pub enum Start { Wheel, Shortcut, Floating, TryIt }
```

- **Recording:** `Stats::action(day, id, outcome, words_in, words_out)`, `Stats::ai(day, ai_id,
  attempt)`, `Stats::undone(day, id)`, `Stats::start(day, start)`, `Stats::language(day, lang)`.
  Each adds to the day and to `total` with `saturating_add`.
- **Reading:** `Stats::span(today, days) -> Day` merges the last *n* days (or `total`);
  `Stats::daily(today, n) -> Vec<(String, u32)>` for the Activity bars.
- **Limits (checked by `validate`, like `Preferences`):** day keys must parse as dates; at most
  400 days (older pruned on record); at most 128 action ids, 32 AI ids and 32 languages per day
  (anything past a cap is dropped, never an error); ids are checked for **form only** (short,
  lowercase, digits and dashes, or `user-…`; `language` for languages), never against the actions
  or AIs this build knows, so counts for a deleted action or an AI a later build drops are kept
  (section 3.9). File ≤ 1 MiB. A year of heavy use is about 150 KiB.
- **Days** come from `rune::LocalTime::at(now_ms)` in the app crate and are passed in, so
  `wheelai-core` stays free of Rune and the tests can choose the date.

### 3.4 Where counts are recorded

All recording happens on the app's update thread, so there is one writer and no locks.

| Moment | Place | Records |
| --- | --- | --- |
| The answer comes back (or every AI failed) | `workflow.rs` `run`, inside `h.update(…)` | For each tried AI: `answered` + `ms`, or `unavailable` when `ai::handover(e)`, or `refused` when the answer was rejected. `stood_in` when `via` is set. Errors equal to `"Cancelled"` count for no AI |
| Result was superseded (job token no longer current) | same closure, the early `return` | `Cancelled` for the action |
| Every AI failed | same closure, `Err(e)` arm | `Failed` (`handover(e)`), `NoChange` ("Already looks good…"), else `Refused` |
| Text written | `finish` → `tx.apply` Ok, or the local Try it path | `Replaced`, word counts, language for Translate |
| Field not writable / apply failed | `finish` → `Mode::Copy` / `Mode::Failed` | `Copied` |
| Undo pressed | `restore`, when it succeeds | `undone` for `self.doing.0`, and takes that run back out of `kept` and `pick_ms` on the day it was counted (the day key is kept with `doing`, in case Undo lands after midnight) |
| Shortcut fires or floating button pressed | `activate` | `State::began = Some(Instant::now())`, the start of choosing |
| The selection is captured | `activate`, from `Transaction::source()` | The app's id, name and kind, kept with `doing` until the outcome is recorded (section 3.10). Try it has no source |
| The action starts | `run`, before the AI is called | `pick = began.elapsed()`, kept with `doing`. Covers the wheel, picking a language and typing Custom's instruction |
| An action starts | `activate` / `run` | `Start`: a new `origin` field on `State`, set by `activate` (shortcut or floating button), `Wheel` when run from the panel, `TryIt` when `self.local` is set |

Word counts are `split_whitespace().count()` taken where the text already is, in the worker
thread, and only the numbers cross to the update thread. Reply time is an `Instant` around each
`ai::rewrite` call in that thread.

`activate(id)` gains one argument (`Start`): two call sites, `shortcuts.rs:153` and
`panel.rs:698` (one word changed in `panel.rs`, no growth).

### 3.5 Storage

- **File:** `usage.json` in the same folder as `preferences.json`. Separate from preferences on
  purpose: it changes after every action, and a damaged usage file must never stop settings from
  loading.
- **Load** at startup, beside `Preferences::load`: refuse symlinks and files over 1 MiB, parse,
  `validate`. Missing file → empty `Stats` with `since = today`.
- **Unreadable file:** recording is off for the run and the file is left untouched (fail closed,
  nothing overwritten). The page offers **Start over**, which renames it to `usage.json.bad`
  (replacing an older `.bad`) and starts fresh.
- **Save** with the same atomic write as `Preferences::save` (temp file in the folder, `sync_all`,
  `persist`). Factor that write into one shared `fn write_json(path, &T)` in `wheelai-core` so
  there is one implementation. Saved when dirty, at most every 15 s from `State::tick`, and always
  in `wind_down` (quit, restart, update). A failed save keeps the counts in memory and retries
  on the next tick; it never shows a capsule mid-action.
- **Never written** in `--snap` previews (the same rule as preferences), or when the switch is
  off.

### 3.6 Settings, Reset and Clear

- **`Preferences::keep_usage: bool`**, default `true` (see decision 1), `#[serde(default = "yes",
  skip_serializing_if = …)]` so it stays out of the file while on, as `personality` does. Shown
  on the Usage page's last group and in Settings ▸ General ("Keep usage stats").
- **`Preferences::count_apps: bool`**, default `true` (decision 13), kept out of the file while
  on in the same way. Shown under Keep usage stats as "Count which apps". Turning it off also
  offers **Forget apps**, which removes app ids and names from every day and keeps the kinds.
- **Clear usage…** on the Usage page: click twice to confirm, as Reset does today. Writes an
  empty `Stats` with `since = today`.
- **Reset all settings** also clears usage (decision 2); its line gains "and usage stats are
  cleared".
- **Uninstall:** macOS has no uninstaller; the file sits beside the preferences. Windows
  `--uninstall --purge` already removes the folder.

### 3.7 The page in the app (`usage_page.rs` ~450 lines and `usage_apps.rs` ~250, both new)

- **Sidebar:** new `Tab::Usage` between AI and Shortcuts (`main.rs`, `views.rs`). Icon: Phosphor
  `chart-bar` regular and fill, copied into `icons.rs` from `@phosphor-icons/core`. The `Tab`
  order drives the page-change direction (`tab as u8`), so the new value goes in its sidebar
  position. Menu bar or tray: no new item.
- **Bars** are plain `el()`s: a `control_track` track with an `accent` fill whose width is the
  share. The helper lives in `usage_page.rs`, not `ui.rs` (744 lines). Widths animate with the
  page's existing `GLIDE` spring when the period changes; nothing loops.
- **Accessibility:** each action and AI row is one focusable element labelled like "Rephrase, 52
  times, 41 percent, undone 3 times". Bars are `a11y_hidden`. The Activity strip is one element
  labelled "Busiest day Tuesday, 31 actions". The period control is the existing segmented
  control, so arrow keys work.
- **Contrast:** bars use `accent` on `control_track`, already checked by
  `ui::tests::colours_meet_wcag_contrast` (3:1 for accents). Add the bar fill to that test. Under
  Windows contrast themes `for_system` maps `accent` to `Highlight`; give bars a 1 px border in
  `solid` mode so a track stays visible.
- **Numbers** grouped with commas ("3,410"), seconds to one decimal.
- **Live updates:** finishing an action while the page is open updates it on the next commit; the
  page only reads `State::stats`.
- **Snapshot scenes:** `usage` (a filled month from a `#[cfg(debug_assertions)]` preview
  function), `usage-empty` and `usage-off`.

### 3.8 Time saved

**The question it answers:** how much time WheelAI saved compared with the old way: copying the
text into an AI chat, asking, and bringing the answer back.

**The old round trip, step by step.** Selecting the text and reading the result happen either
way, so they aren't counted. Neither is the AI's own wait: the same AIs answer in both, and
WheelAI doesn't claim a chat app is slower.

| Step in the old way | About | WheelAI instead |
| --- | --- | --- |
| Copy the selection | 1 s | Nothing to copy |
| Switch to the AI app or browser tab, find or start a chat | 5 s | The wheel opens where you are |
| Type what you want ("make this more professional and keep it short"): about 8 words at 40 a minute, less a little for habit | 8 s | One wedge or one shortcut; Custom is typed in both |
| Paste the text and send | 2 s | Nothing |
| Find the answer under the chat's "Sure! Here's…", select it or press its copy button | 5 s | WheelAI takes only the answer |
| Switch back, find the place, select the old text again, paste | 5 s | Written in place, with Undo |
| Tidy what the chat added: Markdown stars and headings, quotes round the answer, lost line breaks | 4 s | WheelAI rejects commentary and keeps the line breaks |
| **Old round trip** (owner's figure, version 3) | **about 30 s** | **The time you spent choosing, measured** |

Version 2 left the tidying out and came to 20 s. The owner put the round trip at about 30 s,
which matches the steps once switching, finding the spot again and tidying are counted at a
realistic pace. Everything else still errs towards saying less: the AI's wait stays out.

**The sum.** For each result kept in another app:

```
saved = max(0, old round trip − time spent choosing)    − 2 s more when it was copied
```

- **Time spent choosing** is measured: from the shortcut firing (or the floating button being
  pressed) to the action starting. It includes moving round the wheel, picking a language and
  typing Custom's instruction. A per-action shortcut is close to zero. Each is capped at 120 s, so
  a wheel left open while the person got a coffee can't push the total below zero.
- **Copied** results (the field couldn't be written) still need a paste, so they count 2 s less.
- **Counts nothing:** undone results (taken back out when Undo is pressed), "Already looks good",
  answers that were refused, AIs that failed, cancelled actions, and Home's Try it field, which is
  practice rather than work.
- **Shown** as "About 38 min saved": under a minute is "Less than a minute"; minutes are rounded
  down; from an hour, "1 h 10 min"; from ten hours, whole hours. Each action's row can add "about
  9 min" when it saved at least a minute.

**Your old way, your number.** The Time saved group has a stepper, "Your old way took about",
from 5 to 120 s in steps of 5 (default 30 s). It's kept in preferences as `old_way_s`, left out
of the file while 30 s, as `personality` is. Because the file keeps the raw inputs (`kept`,
`kept_copied`, `pick_ms`) and not seconds saved, changing the number recalculates all of history
at once: `kept × old way − pick_ms − 2 s × kept_copied`, never below zero.

**Checking 30 s against real timings, before release.** 30 s is the owner's figure and the sum
of the steps above, not yet a measurement. Phase D times the old way by hand: ten round trips
each in ChatGPT on the web and in a desktop AI app, on macOS and on Windows, on short (one
sentence) and long (one paragraph) text, stopwatch from "text selected" to "answer pasted",
minus the AI's answer time shown in the chat. The timings go in `docs/testing` so the number can
be checked. If the median, rounded down to 5 s, is below 30 s, the owner decides whether to lower
the default: an estimate that feels generous stops being believed.

**The words on the page.** "How it's worked out" says, in three lines: what the old round trip
is, that the AI's wait and anything undone or failed count nothing, and that the number is an
estimate the person can adjust. No claims about productivity beyond that.

### 3.9 Kept across updates

**What updates touch today** (read from the code):

| | Where the app lives, which updates replace | Where preferences and usage live, which nothing replaces |
| --- | --- | --- |
| macOS | `/Applications/WheelAI.app`: `update.rs` renames the old bundle aside and the new one into place | `~/Library/Application Support/app.WheelAI.WheelAI/` |
| Windows | `%LOCALAPPDATA%\Programs\WheelAI\`: `update/win.rs` stages beside it and Rune's installer swaps the folder | `%APPDATA%\WheelAI\WheelAI\config\` (a different folder tree) |

The install scripts (`install-macos.sh`, `install.ps1`) also only replace the app. So the file
survives every update and reinstall, as `preferences.json` already does. The only things that
erase it: **Clear**, **Reset all settings** (decision 2), Windows **uninstall with `--purge`**,
and deleting the folder by hand.

**What could still lose counts, and the rule that prevents it:**

1. **A later version changes the format.** Rules for every future change to `usage.json`:
   - New fields are added with `#[serde(default)]`, so older files load. Fields are never renamed
     or removed. A field that's no longer used is still read and written as it is.
   - A change that can't be additive bumps `version` and comes with `Stats::upgrade` from every
     earlier version, as `Preferences::upgrade` does for the old AI fields.
   - **Fixtures:** `crates/wheelai-core/tests/fixtures/usage-v1.json`, a file written by the first
     release, is committed and never edited. A test loads it with every later build and checks the
     totals. Each new version adds its own fixture.
2. **The file names something this build doesn't know** (a deleted saved action, an AI dropped
   later). Ids are checked for form only (section 3.3), so the counts load and stay. The page
   shows them as "Removed action" or "Removed AI".
3. **An older build meets a newer file** (rare: the updater only moves forward, but a person can
   install an older release by hand). A file whose `version` is newer than the build knows is
   shown read-only ("Made by a newer WheelAI") and never written, so the newer build gets it back
   whole.
4. **WheelAI quits for an update mid-save.** Saves are atomic (temp file, then rename), so the
   file is either the old or the new version, never half. Restarting for an update runs
   `wind_down`, which saves first; at most 15 s of counts can be lost by a crash or force quit.
5. **A damaged file.** Never overwritten: recording pauses and the page offers Start over, which
   keeps the old file as `usage.json.bad` (section 3.5).

The same rules cover `old_way_s` and `keep_usage` in preferences, and the edited prompts
(section 4.6).

### 3.10 Where you use it: apps and kinds of text

**What the platform layer already knows.** Every capture identifies the app in front, to refuse
terminals and excluded apps, before any text is read:

| | What capture works out today | Where |
| --- | --- | --- |
| macOS | The `.app` folder name (what Finder shows), the bundle ID and the executable, from the focused field's process | `macos.rs` `app(pid)`, called in `focus` |
| Windows | The name the app gives itself (as Task Manager shows), the Store package family and the executable | `windows/target.rs` `Names`, from `target::reach` in `text.rs` |

It's thrown away after the checks. The only new work is to keep it with the selection.

**The platform change (both platforms, no new native calls):**

- `wheelai-platform` gets `pub struct Source { pub id: String, pub name: String }`.
  - **id:** the bundle ID on macOS (the executable name when there's no bundle). On Windows, the
    package family for Store apps, else the executable name in lower case. The same ids
    Settings ▸ Never use in already keeps.
  - **name:** the name people see, at most 80 characters, control characters removed.
- macOS: `Focus` keeps the `Source` built from `app(pid)`, and `Snapshot` carries it. +~15 lines
  in `macos.rs` (719 → ~734: still under 750, but nothing else may go in that file).
- Windows: `text::capture` returns the `Names` it already has, and `Snapshot` carries a `Source`
  made from them. +~15 lines across `windows/mod.rs` and `text.rs`.
- `wheelai-core`'s `Selection` trait gains `fn source(&self) -> Option<&Source>`, defaulting to
  `None`, and `Transaction::source()` passes it on. The test doubles in `tests/safety.rs` keep the
  default. (`Source` lives in `wheelai-core` so the trait can name it; the platform fills it in.)
- Nothing about the field (its label, its web page classes, its window's title) is added.
  macOS reads a field's label and classes today only to spot VS Code and web terminals; those
  stay inside `wheelai-platform`.

The platform contract changes, so per AGENTS.md this is checked on both platforms before it
lands, and `docs/architecture` ▸ "Windows ▸ Reading and writing text" and the macOS capture
steps are updated with it.

**Kinds of text.** Each result is counted under one kind, decided in this order:

1. **The action says so.** Improve prompt is always **AI prompts**.
2. **The app says so:** a fixed table, `wheelai-core/src/kinds.rs` (~200 lines with tests),
   from app id to kind, matched without regard to case:

| Kind | macOS examples (bundle ID) | Windows examples (package family or exe) |
| --- | --- | --- |
| **AI prompts** | ChatGPT (`com.openai.chat`), Claude, Perplexity, Cursor | ChatGPT, Claude, Perplexity, Cursor |
| **Messages** | Slack (`com.tinyspeck.slackmacgap`), Messages, WhatsApp, Telegram, Discord, Microsoft Teams, Signal | Slack, `ms-teams.exe`, WhatsApp, Telegram, Discord, Signal |
| **Emails** | Mail (`com.apple.mail`), Outlook, Spark, Superhuman, Thunderbird | New Outlook (`olk.exe`), classic Outlook (`outlook.exe`), Thunderbird, Mail |
| **Documents** | Pages, Word, Notion, Obsidian, Notes, TextEdit, Bear, OneNote, Craft | Word, Notion, Obsidian, OneNote, Notepad, WordPad |
| **Code** | VS Code, Xcode, Zed, JetBrains IDEs | VS Code, Visual Studio, JetBrains IDEs |
| **In a browser** | Safari, Chrome, Edge, Firefox, Arc, Brave | Edge, Chrome, Firefox, Brave, Arc |
| **Other** | Anything not in the table | Anything not in the table |

   The table is about 60 apps. **Every id is checked on a real install of that app on each
   platform before it's added**; the examples above show the shape, not checked ids. A new
   app is added with one line and a test.
3. **Otherwise Other.** An unknown app is never guessed from its name.

The kind is decided once, when the result is counted, and stored with it, so a later table
change sorts new results better but never rewrites history.

**Browsers are the gap, and the plan says so.** Gmail, ChatGPT on the web and Google Docs all
show up as "Google Chrome", and WheelAI won't read the web address or the window's title to tell
them apart. So version 1 counts them as **In a browser**, and the page says "Browsers count as
one; WheelAI doesn't look at which site you're on." Looked at and left out:

- *Reading the site's address or the tab's title:* the README and AGENTS.md rule out window
  titles; addresses are as revealing.
- *Guessing the kind from the text (a greeting means an email, say):* WheelAI reads text only to
  rewrite it. Profiling it, even locally, breaks that promise.
- *Matching the field's own label or classes against known sites* (ChatGPT's prompt box, Gmail's
  message body), without storing them: it works without reading content, but a field's label can
  hold a person's or a channel's name, sites change their pages without notice, and it adds native
  work on both platforms. Worth trying as its own change once version 1 is out (section 12).

**What the page shows.**

- **What you rewrite:** one horizontal bar split by kind, in a fixed colour per kind (checked by
  the contrast test, and with each kind's icon in the rows so colour isn't the only cue). Each
  kind's row has its share of kept results in the period. Kinds with nothing this period show with
  **Try ›**, as Wispr Flow does, which opens a tip: "Select a reply in Mail and press" with the
  wheel's own keycaps (`views::binding`), so the tip is right on each platform and after a
  shortcut change. No nudge for In a browser or Other. "9 apps" in the corner counts the apps seen.
- **Where you use it:** the apps, most used first, with their icons and a bar. Icons come from
  the code Settings ▸ Never use in already uses (`apps.rs`: `wheelai_platform::installed_apps` and
  `app_icon` on a background thread, Windows' `windows/apps.rs` list), loaded the first time the
  page opens. An app no longer installed shows a plain icon and its stored name. The top 8 show,
  then **Show all**.
- Each app row can be pressed for its kind and its top actions there ("Slack: Friendly 12,
  Shorten 9"). To keep that, `AppTally` gains `actions_by: BTreeMap<String, u32>`, capped at 16
  per app per day.
- An app can be kept out of WheelAI from its row (**Never use in Slack**), which opens Settings
  ▸ Never use in with it ticked, so the two lists never disagree.

**Privacy.** App names are new to the file: someone with access to the computer could see which
apps a person writes in, and how often. That's the reason for the switch, for **Clear**, and for one more switch
under it, **Count which apps** (on by default, decision 13). Off, no app ids or names are kept:
kinds still are. The README's Privacy section says this plainly.

### 3.11 From Wispr Flow's Insights: what to borrow, and what not to

| Wispr Flow shows | In WheelAI | Why |
| --- | --- | --- |
| Streak with a day calendar | **Yes** (3.1) | The same daily counts, and it rewards coming back |
| Words dictated: "you've written a short novel" | **Yes, as words rewritten**, with one light comparison under the number ("about 7 pages", "a short story", "a novella"), from fixed word thresholds | Makes a dry number fun without inventing anything |
| Hours using Notetaker | **As time saved** (3.8) | WheelAI has no meetings; time saved is the honest equivalent |
| Dictation speed, Top 0.6% | **Partly**: average time from shortcut to done | A ranking needs everyone's data on a server. WheelAI has no server |
| Leaderboard | **No** | Needs a server and other people's data |
| Share card | **Later** (section 12) | A picture of your own numbers would be fine, but it's a picture, not an upload, and needs its own design |
| Apps on desktop, by kind, with Try › | **Yes** (3.10) | The second thing asked for |
| Voice profile, catchphrase, most used and most corrected word | **No** | They come from reading and keeping what people wrote |
| Across your meetings, Most time with (people) | **No** | Nothing like meetings in WheelAI, and people's names are content |

The page follows WheelAI's own design rules, not Wispr Flow's cards: groups on the page, no
nested cards, no oversized type (AGENTS.md). The summary figures use the existing `TITLE` style,
not a display size, and the dark highlight card isn't copied.

---

## 4. Feature B: editable prompts for built-in actions

### 4.1 What can be edited

| Action | Editable | Notes |
| --- | --- | --- |
| Rephrase, Shorten, Fix grammar, Professional, Friendly, Expand, Summarize, Bullet points, Simplify, Improve prompt, Assertive | Yes | Free text, 1–4,096 characters |
| Translate | Yes | Must contain `{language}` exactly once, which becomes the chosen language. Default: `Translate into {language}` |
| Custom | No | You type its instruction each time |
| Your own actions | Already editable | Unchanged |
| Open action wheel, Pause | No | Not prompts |
| `RULES` (WheelAI's safety rules) | **No, never** | They keep untrusted text from steering the AI, and they're the same for every action |

Names and icons of built-in actions stay fixed (not asked for; a saved action covers it).

### 4.2 Data model (`wheelai-core/src/settings.rs`, +~70 lines)

```rust
/// Prompts the user rewrote for built-in actions, by action id. Only changed ones are kept;
/// left out of the file while empty, so files from before it load and are written unchanged.
#[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
pub prompts: BTreeMap<String, String>,
```

- **`validate`** adds: at most 32 entries; each key an action id in form (lowercase letters,
  digits, dashes); each value trimmed non-empty, ≤ 4,096 bytes, no control characters except `\n`
  and `\t`; the `translate` value contains `{language}` exactly once. A key this build doesn't
  list in `EDITABLE` (a new `const` next to `ACTIONS`) is **kept but never used**, as an unknown
  AI id is today, so a later build that drops an action can't make the whole preferences file
  fail to load. The editor only offers `EDITABLE` actions.
- **`Preferences::prompt(id) -> &str`**: the override, else `ACTIONS`' text.
  **`set_prompt(id, text)`**: stores trimmed text, and **removes** the entry when it equals the
  default, so "edited" always means different.
- **`instruction`** reads `prompt(id)` for built-ins, and for Translate replaces `{language}`
  after `language()` has validated it, as today. The 4,096 check still runs on the final
  instruction. Saved actions and Custom are unchanged.

### 4.3 The editor (`crates/wheelai/src/pages.rs`, +~150 lines → ~520)

- **Library row:** each editable built-in gets a pen tool ("Edit prompt"), as Your actions
  rows have. An edited action shows an "Edited" status chip and its prompt as the detail line;
  otherwise the line is the blurb, as today.
- **Editing** opens in place of that row's detail (one row at a time, no card inside the card):
  a multi-line `text_input` (as Home's Try it field, `min_h` 72), the default shown underneath as
  a note ("Default: Improve clarity and natural wording."), and **Save**, **Cancel** and, when
  edited, **Restore default**. For Translate the note says "`{language}` is replaced by the
  language you pick."
- **Keys:** Return adds a line; ⌘Return on macOS and Ctrl+Enter on Windows save; Escape cancels.
  Saving goes through `State::change`, so errors show in the existing status line, such as
  "Keep {language} where the language goes".
- **State:** `prompt_edit: Option<(String, TextEdit)>` on `State`. The draft stays in memory
  until Save or Cancel, also when leaving the page, so nothing typed is lost; it's never written
  anywhere else and never logged.
- **Reset all settings** clears the prompts, since they're preferences. Its wording already
  covers "actions".

### 4.4 What an edited prompt still can't do

- It can't remove the safety rules or turn on tools: they're added by `wheelai-ai` around it.
- Each action keeps its checks, whatever its words: Rephrase, Fix grammar, Professional,
  Friendly, Translate, Assertive and Simplify must keep every name, number and link
  (`workflow::condense`); the others may drop them; none may invent them. So rewriting Rephrase
  into "summarize this" will often end in "Important details changed. Original kept." The
  editor says this in one line under Save: "WheelAI still checks every answer the way it checks
  Rephrase."
- The "what changed" words ("8 words shorter", "3 fixes") and Orbit's cheer follow the action
  id, so they stay right.

### 4.5 Where the edited prompt shows

- **Wheel and list tag** (`reaction::blurb`): an edited built-in shows the first line of its
  prompt, as saved actions do, so a reworded Friendly never claims to be "Warm and
  conversational". One-line change in `workflow::blurb`: pass `Some(prompt)` when edited.
- **Actions page library:** as in 4.3.
- **Usage page:** counts follow the action id, so an edit doesn't reset them.

### 4.6 Kept across updates

Edited prompts live in `preferences.json`, which updates never touch (section 3.9). Only prompts
that differ from the default are kept, so:

- **You edited it:** yours stays, even when a later release improves the default. The editor
  shows the new default under yours, so you can pick it up with Restore default.
- **You didn't:** you get each improved default automatically, since nothing of yours is saved.
- **An action is retired later:** its edited prompt stays in the file, unused (section 4.2), and
  comes back if the action does.
- A committed fixture (`tests/fixtures/preferences-prompts-v1.json`) is loaded by every later
  build's tests, as for usage.

---

## 5. Order to build

Each phase is its own Conventional Commit on local `main`. Every push to `main` that changes the
app is released by CI, so push only with the owner's go-ahead: after phase B for one release, or
after each feature (two minor releases).

| Phase | Commit subject | Scope | Days |
| --- | --- | --- | --- |
| A1 | `feat(core): let built-in action prompts be edited` | `settings.rs` `prompts`, `EDITABLE`, `prompt`, `set_prompt`, `instruction`, `validate`; tests | 0.5 |
| A2 | `feat(actions): edit the prompt of any built-in action` | Library pen tool, editor, Edited chip, blurb change, scenes `prompt`, `prompt-translate` | 1–1.5 |
| B1 | `refactor(core): share the atomic JSON write` | `write_json` used by `Preferences::save` (no behaviour change) | 0.25 |
| B2 | `feat(core): count actions and AIs on this computer` | `usage.rs` with `kept`/`pick_ms`/`done_ms` and `saved(old_way)`, `keep_usage`, `old_way_s`, version and upgrade rules, the v1 fixtures; tests | 1.5 |
| B3 | `feat: record usage as actions run` | `workflow.rs` hooks, `origin`, `began` and pick time, undo take-back, load/save/tick/wind-down in `main.rs` | 1–1.5 |
| B4 | `feat: add the Usage page` | `usage_page.rs`, time saved figure and group, streak calendar, words comparison, `Tab::Usage`, icons, Settings switch, Reset wording, scenes | 2–2.5 |
| E1 | `feat(platform): report which app a selection came from` | `Source` in `wheelai-core`, `Selection::source`, macOS `Focus`/`Snapshot`, Windows `text::capture`/`Snapshot`; tests on both platforms | 1 |
| E2 | `feat(core): sort apps into kinds of text` | `kinds.rs` with the checked id table, `apps` and `kinds` in `Day`, `count_apps`; tests | 0.5–1 |
| E3 | `feat: show the apps and kinds of text on the Usage page` | What you rewrite, Where you use it, Try › tips, app icons, Never use in from a row, `usage-apps` scene | 1 |
| C | `docs: describe the Usage page and editable prompts` | Section 9 | 0.5 |
| D | — | Testing on both platforms (section 8), checking each app id in the table on a real install, timing the old way, an update test from the release before, fixes | 2–2.5 |

Each commit passes the four checks from AGENTS.md before the next starts.

---

## 6. Both platforms

Everything above is shared code. This is what differs underneath, and what to check on each:

| Topic | macOS | Windows |
| --- | --- | --- |
| File location | `~/Library/Application Support/app.WheelAI.WheelAI/usage.json` | `%APPDATA%\WheelAI\WheelAI\config\usage.json` (roams with the profile; fine, it's small) |
| Atomic replace | `rename(2)` | `MoveFileExW` replace via `tempfile::persist`; can fail while antivirus has the file open, so a failed save retries on the next tick (3.5) |
| Removal | No uninstaller; Reset or Clear | `--uninstall --purge` removes it with the folder; plain uninstall keeps it, as it keeps preferences |
| Local day | `rune::LocalTime` (time zone and daylight saving) | Same API; check a day boundary after changing the time zone in Settings ▸ Time |
| Save shortcut in the editor | ⌘Return | Ctrl+Enter. Both through Rune's key events, not the global shortcut layer |
| Text input | Multi-line `text_input`; ⌘Z and the Edit menu via `standard_menus` | Same field; check Ctrl+Z, Ctrl+A, and Japanese and Chinese IMEs, where Return confirms a word and must not save |
| Screen reader | VoiceOver reads each row's label | Narrator reads the same labels through UIA; check the segmented control and the editor's buttons |
| Contrast | Increase Contrast on: bars still distinct | Contrast themes and Transparency off (`ui::for_system`, `solid`): bars get a border; check all four built-in contrast themes |
| Scale and text size | Larger Text in Accessibility | 125–225 % display scale and Text size 150 %: rows wrap, numbers never clip |
| Window size | The new sidebar item must fit at the minimum window (1080 × 780 since this branch, or the `min_window` floor on small screens) | Same, at 1366 × 768 with 150 % scale |
| Reduce motion | Bars appear in place | "Animation effects" off: same |
| Builds | Apple Silicon and Intel | x64 and arm64; CI already renders every scene once on Windows |
| App id | Bundle ID; the executable for apps without a bundle | Package family for Store apps (ChatGPT, WhatsApp, new Outlook may be Store apps), else the executable in lower case |
| App name | The `.app` folder name, as Finder shows it | The FileDescription, as Task Manager shows it; the exe stem when there's none |
| Apps built on Chromium (Slack, Teams, Discord, Notion, Claude, ChatGPT desktop) | Reported as themselves, not as Chrome: the process that owns the field is the app's own | The same, by executable or package; Teams with WebView2 is `ms-teams.exe`, not `msedgewebview2.exe` — check it |
| Browsers | Safari, Chrome, Edge, Firefox, Arc, Brave → In a browser | Edge, Chrome, Firefox, Brave, Arc → In a browser |
| App icons | `app_icon` (NSWorkspace, 64 px, off the main thread), as Never use in | The shell's Applications folder icons, as Never use in |
| Apps that can't be read | Refused before capture (terminals, excluded apps, password fields): counted nowhere | The same, plus apps running as administrator |

**Native code:** no new Accessibility or UI Automation calls. The app identity both platforms
already work out during capture is kept and handed back (section 3.10), which changes the
platform contract, so it's checked on both platforms before it lands. No Keychain, Credential
Manager or provider code changes, so the provider-isolation rule isn't triggered.

---

## 7. Files to change

| File | Lines now | Change | After (est.) |
| --- | --- | --- | --- |
| `wheelai-core/src/usage.rs` | new | `Stats`, `Day`, recording, merging, time saved, upgrade, load/save, tests | ~380 |
| `wheelai-core/tests/fixtures/` | new | `usage-v1.json`, `preferences-prompts-v1.json`, never edited once shipped | — |
| `wheelai-core/src/settings.rs` | 402 | `prompts`, `keep_usage`, `old_way_s`, validation, `prompt`/`set_prompt`, `write_json` | ~500 |
| `wheelai-core/src/lib.rs` | 133 | `mod usage`, `mod kinds`, `EDITABLE` | ~155 |
| `wheelai-core/src/kinds.rs` | new | Kinds of text and the checked app-id table; tests | ~200 |
| `wheelai-core/src/transaction.rs` | 80 | `Source`, `Selection::source` (default `None`), `Transaction::source` | ~100 |
| `wheelai-platform/src/macos.rs` | 719 | `Focus` and `Snapshot` keep a `Source`. **Nothing else may go in this file** | ~734 |
| `wheelai-platform/src/windows/mod.rs`, `text.rs`, `target.rs` | 309, 402, 287 | `capture` returns the `Names` it has; `Snapshot` keeps a `Source` | +~15 in all |
| `wheelai-core/tests/safety.rs` | — | prompts can't carry control characters; usage file refuses symlinks and oversize | +40 |
| `wheelai/src/usage_page.rs` | new | The page: summary, time saved, streak, actions, AIs, starts | ~450 |
| `wheelai/src/usage_apps.rs` | new | What you rewrite and Where you use it, Try › tips, app icons, the stacked bar. Its own file so `usage_page.rs` stays under 750 | ~250 |
| `wheelai/src/pages.rs` | 367 | Prompt editor in the library | ~520 |
| `wheelai/src/workflow.rs` | 491 | Recording hooks, word counts, timing, pick time, undo take-back, `origin` | ~580 |
| `wheelai/src/main.rs` | 616 | `Tab::Usage`, `stats`, `stats_path`, `prompt_edit`, `origin`, `began`, save in `wind_down`, scenes | ~680 |
| `wheelai/src/views.rs` | 618 | Sidebar entry, route to the page, Settings switch, Reset wording | ~640 |
| `wheelai/src/shortcuts.rs` | 637 | Pass `Start::Shortcut` | same |
| `wheelai/src/panel.rs` | 748 | Pass `Start::Floating` (one word) | 748 |
| `wheelai/src/icons.rs` | 79 | `chart-bar` regular and fill; one icon per kind (`robot`, `chat-circle`, `envelope-simple`, `file-text`, `code`, `globe`, `dots-three`) | ~100 |
| `wheelai/src/apps.rs` | 334 | Share its icon loading with the Usage page (one implementation) | ~340 |
| `wheelai/src/native_tests.rs` | 172 | App-level tests (section 8) | ~260 |

---

## 8. Tests

**Automated (`cargo test --workspace --locked`, both platforms in CI)**

- Prompts: an old file with no `prompts` loads and is written back byte for byte; an override
  changes `instruction`; setting the default text removes the entry; Translate without or with
  two `{language}` is refused; unknown keys, `custom`, empty, oversize and control characters
  are refused; Reset clears them; saved actions are untouched.
- Usage: recording adds to the day and `total`; `span` over 7/30/all; pruning past 400 days;
  caps drop, never fail; saturating counts; bad day keys, unknown ids, symlinks and files over
  1 MiB are refused; round trip; an empty `Stats` serialises to a tiny file.
- App (`native_tests.rs`, no AI needed, as the existing ones): `finish_for_test` records
  `Replaced` and words; `restore` records `undone`; a superseded job records `Cancelled`;
  `keep_usage = false` records nothing; a `--snap` state never writes; a damaged file isn't
  overwritten.
- Time saved: `kept × old way − pick_ms − 2 s × kept_copied`; never below zero; a pick over
  120 s is capped; Undo takes its run back out (also across midnight); Try it, refused, failed,
  cancelled and "Already looks good" add nothing; changing `old_way_s` recalculates history; the
  wording ("Less than a minute", "About 38 min", "1 h 10 min", "12 hours").
- Kept across updates: the committed v1 fixtures load and give the same totals; a file with an
  unknown action or AI id loads and keeps it; a newer `version` loads read-only and is never
  written; a preferences file with a `prompts` key this build doesn't know loads.
- Apps and kinds: every table id maps to its kind on its platform, without regard to case;
  Improve prompt is AI prompts in any app; a browser is In a browser; an unknown app is Other; a
  Store package family is matched whole, never by prefix; `count_apps` off keeps kinds but no app
  ids or names; names are cut at 80 characters and stripped of control characters; a renamed app
  shows its latest name; Try it has no app.
- Streak: runs ending today or yesterday; a gap ends it; best streak; across a daylight-saving
  change; across a year end. Words comparison thresholds.
- Platform (`#[ignore]` native tests, run by hand as today): capturing in TextEdit (macOS) and
  Notepad (Windows) reports the expected `Source`; the existing safety tests' doubles still
  compile with the default `source()`.
- `ui::tests::colours_meet_wcag_contrast` covers the bar fill and every kind's colour against
  the card, in both themes.

**Headless snapshots** (`docs/testing/README.md`): `usage`, `usage-empty`, `usage-off`,
`usage-apps` (with icons for apps not installed, so it renders the same anywhere), `prompt`,
`prompt-translate`, in light and dark, on macOS and Windows.

**By hand, on both platforms**

1. Edit Rephrase, run it from the wheel in a real app; the tag shows the new first line.
2. Edit Translate without `{language}`: refused with the message. With it: translates.
3. Restore default; the Edited chip goes and the file has no `prompts`.
4. Run ten actions across two AIs, with the first AI signed out once: counts, "stood in" and
   "couldn't answer" are right; undo one, check "Undone".
5. Quit and reopen: counts kept. Force-quit mid-action: at most 15 s of counts lost, file valid.
6. Damage `usage.json` by hand: the page says so, preferences still load, Start over works and
   leaves `usage.json.bad`.
7. Switch stats off, run an action: nothing recorded. Clear and Reset both empty the page.
8. Keyboard only, then VoiceOver / Narrator, through both features.
9. Windows: a contrast theme, 150 % scale, an IME in the prompt editor, arm64 build.
10. Search the file and the logs for any word of the test sentences: none found.
11. **Time saved:** with the old way at 30 s, five Quick Rephrases (almost no choosing) and one
    wheel action chosen slowly (15 s) add 165 s, shown as "About 2 min". Undo one Quick Rephrase
    and it drops to 135 s. Set the old way to 20 s and it becomes 85 s, "About 1 min", at once.
12. **The old way, timed** (section 3.8): ten round trips per app per platform; record the median
    in `docs/testing` and compare it with 30 s.
13. **Apps and kinds:** rewrite once in each app of the table that's installed, on each platform:
    the app shows with its icon and name, under the right kind. Then in a browser (In a browser),
    in an app not in the table (Other), and Improve prompt in Slack (AI prompts). Turn off Count
    which apps: new results add to kinds only, and the file gains no app names. Press Try › on an
    empty kind: the tip shows the wheel's current shortcut. Press Never use in from an app row:
    Settings opens with it ticked.
14. **No titles or addresses:** with a document and a web page whose titles hold a made-up word,
    rewrite in both, then search `usage.json` and the logs for that word: not found.
15. **An update:** install the release before this one, use it, let it update to the build with
    these features, run actions, then let it update once more to a test build with a higher
    version number. Counts, edited prompts and the old-way number are all still there, on both
    platforms. Also reinstall over the top with the install script: same result.

---

## 9. Docs to update (in the same change, as AGENTS.md asks)

- **README.md:** Features (Usage page with time saved, an estimate, and editable prompts); Use
  (where to edit a prompt, how time saved is worked out in one sentence); Updates (preferences,
  edited prompts and usage are kept); Privacy:
  replace "It keeps no history and does no … analytics" with "It keeps no history of your text
  and sends no analytics. The Usage page counts actions, AIs and the apps you use them in, on this
  computer only. It never keeps your text, window titles or web addresses, and can be switched off
  or cleared."
- **docs/architecture/README.md** also: the platform contract gains `Source` (both platforms'
  capture steps), and `kinds.rs` joins the core crate's description.
- **docs/windows/compatibility.md:** the app ids checked for the kinds table, with the date.
- **docs/architecture/README.md:** app crate table (`usage_page.rs`); a "Usage" section (what's
  counted, the file, the hooks); "Your actions" gains editable built-in prompts and the rule that
  checks follow the action id.
- **docs/testing/README.md:** the new scenes, the manual steps above, and the old-way timings
  behind the default.
- **CONTRIBUTING.md** also gains the format rules from section 3.9: add fields with defaults,
  never rename or remove, bump `version` with an upgrade, never edit a shipped fixture.
- **CONTRIBUTING.md:** "Privacy first" gains "Usage counts hold ids and numbers only".
- **docs/product/WheelAI_PRD_v0.4.md:** line 338 already allows content-free local data; add a
  pointer to this plan.

---

## 10. Decisions

The owner accepted every recommendation below on 22 December 2026.

| # | Question | Decision |
| --- | --- | --- |
| 1 | Usage stats on by default? | **On**, local only, with the switch and Clear on the page. Off by default would leave the page empty for most people |
| 2 | Does Reset all settings clear usage too? | **Yes**: people expect Reset to leave nothing behind |
| 3 | Where does it live? | **Its own Usage tab** after AI. A Home section would crowd the greeting and tips |
| 4 | Translate editable via `{language}`? | **Yes**, with the placeholder required |
| 5 | Keep word counts? | **Yes**: numbers only, and "words rewritten" is the figure people quote |
| 6 | How long to keep daily counts? | **400 days**, plus all-time totals |
| 7 | One release or two? | **Two**: prompts first (small and done sooner), usage after |
| 8 | Tokens and money spent per AI? | **Later** (section 12) |
| 9 | Default old round trip? | **Decided: 30 s** (owner, version 3). Phase D's timings are recorded to back it up; the owner revisits only if they come out well below |
| 10 | Can people change that number? | **Yes**, a stepper from 5 to 120 s on the Usage page; history recalculates |
| 11 | Does the AI's wait count as saved? | **No**: it's the same AI both ways, and claiming otherwise would inflate the figure |
| 12 | Kinds of text from what? | **The app (and Improve prompt), never the text.** Browsers count as one kind |
| 13 | Count which apps by default? | **On**, with its own switch under Keep usage stats |
| 14 | Field hints for websites (ChatGPT, Gmail in a browser)? | **Later**, as its own change after version 1 (sections 3.10 and 12) |
| 15 | Streak calendar, words comparison, Try › tips? | **Yes** to all three: small, and from data already kept |
| 16 | Leaderboard, voice profile, most used words, share card? | **No**, except a share card **later**: the others need a server or people's words |

---

## 11. Risks

| Risk | Handling |
| --- | --- |
| A user turns a prompt into something the action's checks reject, and thinks WheelAI is broken | The one-line note under Save; the rejection message already says the original was kept |
| Someone reads "usage" as tracking | Counts only, local, switch and Clear on the page, Privacy section rewritten in plain words |
| Downgrading to an older build with `prompts` or `keep_usage` in the file | Older builds refuse unknown fields and run on defaults without overwriting the file (the same as with `personality`). Both fields stay out of the file until used |
| The usage file grows or is damaged | Caps, 400-day pruning, 1 MiB limit, never overwritten when unreadable |
| Time saved overclaims and people stop trusting it | Counts only kept results, leaves out the AI's wait and formatting fixes, rounds down, always says "About", explains itself, and the person can change the number |
| Time saved underclaims for people who used to work slowly | They raise the old-way number; it recalculates at once |
| A later release changes the file format and drops counts | Format rules and committed fixtures (section 3.9), tested on every build |
| A save fails on Windows while the file is held open | Retry on the next tick; counts stay in memory |
| App names in the file say more about a person than counts do | Local only, Count which apps switch, Clear, and the Privacy section names it |
| Browser use hides the real kind (Gmail, ChatGPT on the web) and the chart looks wrong | Labelled "In a browser" with a line saying why; field hints considered later |
| The kinds table goes stale (apps rename, move to the Store, change ids) | Unknown apps fall to Other, never break anything; ids checked on real installs and dated in `compatibility.md`; one line to fix |
| `macos.rs` passes 750 lines | `Source` adds about 15 lines (~734); anything more goes in a new file |
| The sidebar gets crowded on small screens | Check at the `min_window` floor before merging |
| `panel.rs` (748) or `ui.rs` (744) creeps past 750 | Nothing added there; bars and the editor live in their own files |

---

## 12. Later, not in this plan

- **Tokens and cost per AI.** APIs return token counts and Codex's `exec --json` reports them,
  but each provider's format must be checked against its current documentation first (AGENTS.md),
  and a cost estimate would need prices WheelAI doesn't have. Worth doing as its own change.
- **Per-model counts** (which OpenRouter model answered).
- **Field hints for websites:** tell ChatGPT's prompt box or Gmail's message body apart from
  other pages by the field's own markers, matched inside `wheelai-platform` and never stored
  (section 3.10). Needs each site checked, a way to notice when a site changes, and the owner's
  view on reading field labels.
- **Share card:** a picture of your own Usage figures to save or copy, made on the computer;
  nothing is uploaded.
- **Choose a kind for an app** that the table doesn't know, from its row.
- **Try an edited prompt** on Home's sample text before saving it.
- **Time it yourself:** a guided stopwatch that times one old round trip and sets the old-way
  number from it.
- **Orbit cheers time-saved milestones** (the first hour, ten hours) on Home.
- **Export** the counts as CSV.
- **Renaming built-in actions.**
