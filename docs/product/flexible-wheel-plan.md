# Plan: a flexible wheel, an easier Actions page and better default prompts

Status: approved and built, 2026-12-22. A record of the plan: for how it works today, see
[the architecture](../architecture/README.md#orbit).

This plan covers four changes, planned together because they all touch the wheel:

1. **A flexible wheel.**
   - It holds 1 to 7 actions, chosen by the person.
   - Two fixed places always come after them: **Add** (+), which creates a new action, and
     **Search**, which finds any other action.
   - The places are spaced evenly round the circle, so there are at most 9.
   - Every place has a number, Add and Search included.
   - The arrow keys go round the whole circle.
2. **An easier Actions page.**
   - **Arranging the wheel:** the actions on the wheel become an ordered list. You can drag a
     row, move it with the keyboard, or remove it.
   - **Adding:** you add an action to the wheel from the library in one step.
   - **Creating:** a **Create action** button opens a dialog. It replaces the form that sits
     open at the top of the page today.
3. **Custom goes away.** Creating your own actions replaces it.
4. **Better default prompts.**
   - Rephrase gets the text-improver prompt a user shared.
   - Every other built-in action gets a fuller prompt too.

Everything here is shared code on macOS and Windows: the wheel, its keys, the Actions page and
the dialog. Only the overlay's keyboard hand-off is per platform, and it already exists for
the language search.

## How it works today

- **Always 8 actions.** `Preferences::validate` refuses anything else: "Choose eight distinct
  actions".
- **`unpin` keeps the count.** When a saved action is deleted or switched off, the next unused
  built-in takes its place.
- **Orbit's wedges.** Orbit is drawn with 8 wedges 45° apart. The overlay and the Actions page
  model put one action on each.
- **The arrow keys on the wheel** pull the pick one wedge towards their side of the circle
  (`step_toward`). Once the pick reaches that side, the key stops moving it. Going all the way
  round needs a mix of keys.
- **Digits** 1–8 run an action.
- **Arranging the wheel on the Actions page:**
  1. Pick a position on a small model of the wheel.
  2. Scroll down to the library and press **Use here** on an action.
  3. Repeat for each position.

  There's no way to reorder except by replacing positions one at a time, and the model and
  the library are far apart on the page.
- **Creating an action:** a form for name, instruction and icon sits open on the page all the
  time, between Options and the library. Saved actions are listed under it as "Your actions".
- **Custom** is a built-in action that asks for an instruction each time it runs.
- **Default prompts:** each built-in action's default prompt is one short line in `ACTIONS`.
  The AI always gets WheelAI's fixed `RULES` around it, and every answer is checked by
  `validate_output`.

## Part 1: the flexible wheel

### What people see

- **The places:** the actions they chose, clockwise from the top, then **Add** (+), then
  **Search** (magnifying glass), spaced evenly:

  | Actions | Places | Spacing |
  | --- | --- | --- |
  | 7 | 9 | 40° |
  | 6 | 8 | 45°, today's look |
  | 5 | 7 | about 51° |
  | 1 | 3 | 120° |

- **Removing an action:** the others close up and share the circle. Add and Search can't be
  removed and are always last.
- **Numbers:** every place has one, Add and Search included. With 7 actions, Add is 8 and
  Search is 9. With 5, they're 6 and 7. A number always means the place it's drawn beside.
- **Telling Add and Search apart:** their icons sit in a thin ring, so they read as tools
  rather than rewrites. The numbers still make them quick to reach. Screen readers hear "Add an
  action" and "Search actions".
- **Orbit's wedges:** on the wheel, Orbit has one wedge per place, so the wedges always line up
  with what's on them. Everywhere else Orbit is the logo and keeps 8 wedges: the app icon, the
  busy capsule, onboarding and status messages.
- **List form:** it shows the same places in the same order, with Add and Search as its last
  two rows, numbered the same way.

### Keys

| Key | Does |
| --- | --- |
| → or ↓ | Next place, clockwise |
| ← or ↑ | Previous place, anticlockwise |
| Tab / Shift-Tab | Next / previous place |
| 1–9 | Runs that place: an action, Add or Search |
| Return | Runs the picked place |
| Any letter | Opens Search with that letter typed |
| Esc | Closes |

- **No side stops.** Every arrow keeps going all the way round, past the top and on again. A
  key never stops because the pick reached its side. Held down, it keeps circling at the
  key-repeat rate. Which key you press only sets the direction.
- **Both forms:** the wheel and the list follow the same rule, so there's one thing to learn.
- **Code:** `step_toward` and its "pull towards a side" test are removed.

### Add (+)

Add creates a new action.

1. Choosing it, by click, number or Return, closes the overlay without touching the
   selection. It's the same cancel the Esc key does.
2. It opens the window on the Actions page with the **Create action** dialog already open
   (`open_tab(Tab::Actions)` plus the dialog's state).
3. In the dialog, **Put it on the wheel** is ticked. When the wheel is full it's unticked and
   turned off, with the note "The wheel is full. Remove an action to make room." The action is
   still saved to the library.

The dialog is described in Part 2.

### Search

- **Opening it:** choosing Search turns the overlay into a search field with results under it.
  It reuses the language picker's field, keys and highlight (`choices`, `picked`, `step`,
  `picker_key`), so there's no second picker.
- **With nothing typed:** it lists the actions that aren't on the wheel. Those are the ones it's
  for.
- **Once something is typed:** it matches every action, so "rephrase" never comes up empty.
  Results already on the wheel show their number.
- **Matching:** names and the short line under each name, ignoring case. Name starts rank
  first, then word starts, then anywhere in the name, then the short line. Saved actions are
  included. Their instructions aren't searched.
- **Keys:**
  - ↑ and ↓ move the highlight.
  - Return runs the highlighted action. Translate opens its language step, as from the wheel.
  - Esc closes.
- **Nothing found:** "No action called …", with **Create one**, which does what Add does.

### Usage counts

- Opening the wheel and then choosing Add or closing Search counts as a cancelled start. It
  doesn't add to the streak.
- An action run from Search counts as a wheel action.

## Part 2: an easier Actions page

The page becomes, top to bottom: **Your wheel**, **Library**, **Options**. "Your actions" and
the open form are gone. Your own actions live in the Library, and creating one happens in the
dialog.

### Your wheel

On the left is a live model of the wheel: the actions, then Add and Search, with their
numbers, exactly as the overlay will show them. It only shows, and changes the moment the list
changes.

On the right is the list of the actions on the wheel, in order. The header reads **On the
wheel**, with a count such as "5 of 7". Each row has:

- a drag handle
- the place number
- the action's icon and name
- a **Remove** button (−)

**Under the list:**

- two fixed rows, greyed and without handles: "6 · Add an action" and "7 · Search". Their
  numbers follow the count. A small note says "Always on the wheel".
- an empty slot reading "Add actions from the library below" while there's room

**Reordering**

- **By mouse:** drag a row by its handle. The rows make way as it passes, and it lands when
  released. Esc cancels the drag.
- **By keyboard:** focus a row's handle and use ↑ and ↓, as on the AI page.
- **The code:** the AI page's drag code (`Reorder`, `drag_ai`, `move_ai`, `move_ai_to`) moves
  into a small shared `reorder.rs` that both pages use. That keeps one implementation of
  dragging a list.

**Removing**

- **Remove** takes the action off the wheel. It stays in the library.
- Remove is turned off on the last action, with the help text "The wheel needs at least one
  action".

**Picking a place** is gone. Nothing on the page asks you to pick a position first.

### Library

- **What it lists:** every action, built-in first, then yours under the subheading "Yours".
- **The header** has the **Create action** button.
- **Each row** has its icon, name, what it does, and on the right:
  - **Add to wheel**, while the wheel has room and the action isn't on it. It goes at the end
    of the list, where it can be dragged into place.
  - **On the wheel · 3**, a quiet label instead of a button, when it's there.
  - **Wheel full**, greyed, when the wheel is full and the action isn't on it. Its help text
    says to remove one first.
  - **The pen:**
    - on a built-in action, it opens its prompt under the row, as now
    - on your own action, it opens the dialog to edit it
  - **Your actions** keep their on/off switch and their **Delete** button. Delete asks twice,
    as now. Switching one off or deleting it takes it off the wheel. The rest close up, and
    Rephrase comes back only if it was the last action.

### The Create action dialog

- **What it is:** one dialog for creating and editing. It's centred over the window, with the
  page dimmed behind it. It's Rune's `.modal(...)`, which traps focus, closes on Esc and makes
  the page behind inert.
- **The fields:**
  - **Name:** a single line, at most 40 characters.
  - **What should it do?** Several lines, so a full prompt fits. The limit is the same 4,096
    bytes the AI step takes, and the placeholder gives an example: "Rewrite this as a short
    reply that says yes and asks one question."
  - **Icon:** today's row of icons.
  - **Put it on the wheel:** a checkbox. It's ticked when the dialog opens from the wheel's Add,
    unticked from the Create action button. It's turned off when the wheel is full, with a
    short note why.
- **Buttons:** **Cancel**, and **Create action** (or **Save** when editing). Problems show
  inside the dialog, beside the field, not in the window's status line.
- **Code:** the form and `save_action` move from `pages.rs` into `action_form.rs` and are
  rendered once at the window root in `views.rs`, so the dialog sits over any page. The
  existing `name`, `instruction`, `icon` and `editing` state is reused, with
  `creating: Option<Origin>` added to say whether it's open and where it opened from.

### Options

"Show actions as a list" and "Translate into" stay as they are, moved under the library.
They're set once and rarely touched.

## Part 3: Custom goes away

Creating your own actions does what Custom did, and keeps the instruction for next time. So:

- **Where it goes:** Custom leaves the action table, the wheel, the library, Search and the
  shortcut choices.
- **The code that goes with it:**
  - the overlay's typed-instruction step (`panel.rs::prompt`, `Mode::Input("custom")`)
  - its `instruction` branch
  - its icon and short line
  - its prompt preview scene

  It's all code that only Custom used.
- **Usage history** keeps its old Custom counts. The Usage page already names an action this
  build doesn't have "Removed action".

## Settings and old files

- **The new rule:** `Preferences::wheel` holds 1 to 7 distinct actions (`WHEEL_MAX = 7`). Add
  and Search aren't stored. They're always there, so no file can lose them.
- **New installs:** Rephrase, Shorten, Fix grammar, Professional, Friendly, Expand and
  Translate. That's today's eight without Custom.
- **Upgrading a file when it loads**, before it's checked:
  1. Take Custom off the wheel.
  2. If the wheel still has 8 actions, take off the 8th position. It stays in the library, and
     Search finds it.
  3. Remove any shortcut bound to Custom.

  Today's default wheel ends in Custom, so for most people step 1 alone gives the new default,
  and nothing they chose is lost. The next save writes the new wheel. Nothing else in the file
  changes. **This rewrites people's preferences, so it needs your OK** (Decision 1).
- **Going back to an older version:** an older build refuses a 7-action file and shows
  "Settings unavailable. Original file preserved." Updates only go forward, so only someone
  reinstalling an old build by hand would see this. The release notes should say so, and
  mention that a Custom shortcut was removed.

## Part 4: better default prompts

### How the shared prompt fits

The shared prompt was written for a chat box. Its last lines ("Text to improve: {selection}",
"Improved text:") and "Reply only with the rewritten text" are there to tell the chat what the
text is and how to answer.

WheelAI already does that part. It sends the text separately, asks for the reply as JSON and
checks the answer. So those lines are dropped, and its rules are kept almost word for word.
Its rule "if it's already well written, don't change it" fits what WheelAI already does: it
says "Already looks good. Nothing to change." and leaves the text alone.

### The new defaults

**Rephrase**, from the shared prompt:

```text
Act as a spelling corrector, content writer and text editor. Improve the text:
- Correct spelling, grammar and punctuation errors.
- Make it clearer and more concise without changing the original meaning.
- Split long sentences into shorter, more readable ones.
- Remove unnecessary repetition, keeping every important point.
- Prefer the active voice to the passive voice.
- Choose simpler, more familiar words where possible.
- Always keep the original meaning and intent.
- Always keep the original language.
- Always keep the existing tone and style, such as formal, casual or polite.
- Never wrap the result in quotes or add formatting.
- If the text is already well written and needs no change, return it unchanged.
```

**Shorten:**

```text
Make the text shorter. Cut filler, hedges and repetition, and merge sentences that say the
same thing. Keep every request, name, number and date, and keep the original tone.
```

**Fix grammar:**

```text
Correct spelling, grammar and punctuation only, with the fewest changes needed. Don't reword
sentences that are already correct, and don't change the tone, word choice or formatting. Keep
the writer's regional spelling, such as British or American English. If there are no errors,
return the text unchanged.
```

**Professional:**

```text
Rewrite the text for a workplace reader: clear, polite and confident. Remove slang, filler and
emotional wording, and keep sentences short. Keep every fact, request and commitment as
written, and keep it about as long as the original.
```

**Friendly:**

```text
Rewrite the text to sound warm and conversational, as you would write to someone you like
working with. Use contractions and everyday words. Keep every fact and request, and keep it
about as long as the original. Don't add emoji.
```

**Expand:**

```text
Expand the text so it reads as complete, clear sentences. Spell out what is implied, join
related ideas and turn fragments into full sentences. Don't add new facts, examples, numbers,
promises or opinions.
```

**Translate.** It must keep `{language}` once:

```text
Translate the text into {language}. Keep the meaning, tone and level of formality, and write
it as a native speaker would rather than word for word. Leave names, brands, code and links as
written.
```

**Summarize:**

```text
Summarize the text in a few sentences. Keep only the main points, decisions, requests and
deadlines, in the order they appear, using the text's own terms. Don't add opinions or
anything the text doesn't say.
```

**Bullet points:**

```text
Turn the text into a short list with one idea per bullet. Start each bullet with "- ". Keep
bullets brief and parallel in form, and keep every name, number and date. Don't add a heading
or a closing line.
```

**Simplify:**

```text
Rewrite the text in plain language anyone can follow. Use short sentences and everyday words,
and replace jargon with simpler terms. Keep every fact and the original meaning, without
talking down to the reader.
```

**Improve prompt:**

```text
The text is a prompt someone will send to an AI. Improve it as a prompt: don't answer it or
carry it out. Make the goal clear and specific, and add structure where it helps: context, the
task, constraints and the expected output. Keep every requirement, detail and example given,
and don't invent new ones.
```

**Assertive:**

```text
Rewrite the text to be direct and confident while staying respectful. State requests and
positions plainly, and remove hedges such as "just", "I think" and "maybe", along with
needless apologies. Keep every fact and request.
```

### What changes for people

- **Prompts they rewrote:** they keep their own. Only rewritten prompts are stored, and nothing
  there changes.
- **Prompts they didn't rewrite:** they get the new default. "Restore default" restores the new
  one.
- **The short line under each name on the wheel:** it stays as it is.

### Code and checks

- **Where the defaults live:** they move out of `ACTIONS` into one `DEFAULTS` table in
  `prompts.rs`, so the action table stays readable.
- **Tests:**
  - Every default passes `check_prompt`.
  - Translate keeps `{language}` once.
  - A file with rewritten prompts loads unchanged.
- **Live check before committing:** run each action with Codex and Groq on the same samples,
  and compare old and new results. The samples:
  - a sloppy message
  - a formal email
  - a code comment
  - a non-English paragraph
  - a prompt
  - text that's already good

## Code, file by file

| File | Change |
| --- | --- |
| `wheelai-core/src/lib.rs` | Custom leaves `ACTIONS`; prompts move out |
| `wheelai-core/src/prompts.rs` | `DEFAULTS` with the new prompts |
| `wheelai-core/src/settings.rs` | `WHEEL_MAX`; validate 1..=7; the upgrade; `add_to_wheel`, `remove_from_wheel`, `move_on_wheel`; `unpin` closes up |
| `wheelai/src/mascot.rs` | `Orbit::wedges(n)`: wedge angle `TAU / n`, width scaled from today's and capped when there are few; `turn_to(turn, i, n)` |
| `wheelai/src/panel.rs` | A `Place` per position (`Action(id)`, `Add`, `Search`); `slot(i, n)`; the new keys; Add and Search on both forms; Custom's step removed |
| `wheelai/src/panel_search.rs` (new) | The search view on the language picker's parts |
| `wheelai/src/workflow.rs` | Builds the places; Add opens the dialog; runs from search |
| `wheelai/src/reorder.rs` (new) | The drag and keyboard reorder, moved from `providers.rs` |
| `wheelai/src/wheel_editor.rs` (new) | Your wheel: the model and the ordered list |
| `wheelai/src/action_form.rs` (new) | The Create action dialog and `save_action` |
| `wheelai/src/pages.rs` | The page in its new order; Library rows; the form and model removed |
| `wheelai/src/views.rs` | Renders the dialog at the window root |
| `wheelai/src/ai_page.rs`, `providers.rs` | Use `reorder.rs` |
| `wheelai/src/tips.rs` | "Use the arrow keys to go round, a number to run, or type to search." |
| `wheelai/src/icons.rs` | `MAGNIFYING_GLASS` from `@phosphor-icons/core` |

`panel.rs` is at 748 lines and `pages.rs` at 394. The new files keep every file under 750.

## Tests

- **Settings:**
  - 1 to 7 actions load. 0, duplicates and unknown ids are refused.
  - The upgrade drops Custom first, then the 8th action, and removes Custom shortcuts, keeping
    the order.
  - `unpin`, add, move and remove.
- **Keys:** each arrow goes all the way round in both directions and past the start. 1–9 reach
  every place, Add and Search included. A letter opens Search with it.
- **Search:** the ranking order, and that an empty search shows only actions off the wheel.
- **Reorder:** the shared helper's tests, moved over from the AI page, plus one for the wheel
  list.
- **The dialog:**
  - Create, edit and Cancel.
  - Put it on the wheel when there's room, and turned off when the wheel is full.
  - Problems show in the dialog.
- **Orbit:** one wedge per place for 3 to 9 places. `turn_to` takes the short way round.
- **Snapshots:**
  - The overlay at 3, 7 and 9 places, wheel and list, light and dark.
  - Search empty, with results and with none.
  - The Actions page full, with room, and mid-drag.
  - The dialog, opened both ways.
- **Live, on both platforms:**
  - Go round the wheel with each arrow key, holding and tapping.
  - Run Add and Search by number.
  - Choose Add: the selection is untouched, the window opens on the dialog, and the new action
    lands on the wheel.
  - Search and run.
  - Drag and keyboard-reorder the wheel list.
  - On Windows, check typing reaches the overlay's search field (`request_keys`).

## Order of work

On `feat/usage-and-prompts`, after the Usage page and prompt editor work, which this builds on.
The dev build is installed after each step.

| Step | Commit |
| --- | --- |
| 1 | `docs: plan the flexible wheel` |
| 2 | `feat(core): give the built-in actions fuller default prompts` |
| 3 | `feat(core)!: let the wheel hold one to seven actions and drop Custom`, with the upgrade |
| 4 | `refactor(app): share list reordering between pages` |
| 5 | `feat(app): space the wheel and Orbit's wedges for any number of places` |
| 6 | `feat(app): go round the whole wheel with any arrow key` |
| 7 | `feat(app): add and search from the wheel` |
| 8 | `feat(app): create actions in a dialog` |
| 9 | `feat(app): arrange the wheel as a list on the Actions page` |
| 10 | `docs: describe the flexible wheel and the new Actions page` |

Step 10 updates:

- the README: the wheel, its keys, the Actions page and that Custom is gone
- `docs/architecture/README.md`: Orbit, the wheel and the dialog
- `docs/testing/README.md`: scenes and live steps
- `docs/windows/native.md`: the keys ("1–9, letters")

Each commit passes fmt, clippy (with the Windows target too), the tests and the build.

Step 3 is marked `!` because it removes an action and rewrites old preferences. A `!` means a
major version bump in the release, so it needs your OK. Without `!`, it would be a minor
release.

## Decisions for you

The plan follows these recommendations. Say if you want any changed.

1. **The upgrade of existing wheels:** drop Custom, then the 8th position if needed, and remove
   shortcuts bound to Custom. Needs your OK, since it rewrites preferences.
2. **Custom removed entirely.** The alternative is to keep it in the library and Search but
   never on the wheel. I'd remove it, since creating an action covers it and keeps the
   instruction.
3. **Release type:** a major version (`feat!:`) because Custom goes away, or minor (`feat:`).
4. **The fewest actions:** 1.
5. **Empty search:** shows the actions not on the wheel. Typed searches cover everything.

## Not in this plan

- More than 7 actions or 9 places.
- Hiding Add or Search, or moving them.
- Dragging places on the wheel model itself. The list beside it is the editor, which works
  with the keyboard and screen readers too.
- Running a newly created action on the selection that Add closed.
- Changing the fixed `RULES` or the answer checks.
