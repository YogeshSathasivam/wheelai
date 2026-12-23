# Plan: update progress, and the bubble at the bottom of the screen

**Show an update downloading, and give Orbit's bubble one fixed place, on Mac and Windows**

*Written 23 December 2026 from user feedback, read from `feat/usage-and-prompts` at `dbd626c` and
Rune at the pinned `a2945c9`. Status: **approved and built** the same day, with both recommendations
in section 6. A record of the plan: for how it works today, see
[the architecture](../architecture/README.md).*

> **As built**, it differs from the plan in a few ways:
> - **Hide** is on the bubble at every step, not only while downloading.
> - Progress gives way to the floating button when new text is selected, and comes back after it.
> - The bubble's window is 576 × 166.
> - The bubble can be moved between the bottom and the top of the screen, by dragging it or in Settings,
>   as asked for once it was built. The bottom is where it starts.
> - It slides in from the edge it sits at and back out to it, rather than growing in place.
> - On Windows, the platform crate looked for one overlay window by title; it now knows both.
>
> Still to test by hand: Dock positions, full-screen apps, and everything on Windows.

## 1. What's wrong today

**Check for updates looks stuck.** One state, `Update::Checking`, covers four jobs: asking GitHub,
downloading, verifying and installing. The check is one small request. The download is 39 MB on a
Mac and 19 to 20 MB on Windows (release 2.0.0), so at 5 Mbit/s "Checking…" stays up for about a
minute on a Mac.

From the menu it's worse. The "Checking for updates…" bubble closes after 3.2 seconds while the
download carries on, and the menu item turns grey, so clicking it again does nothing. The same
happens when WheelAI's own timer started the download.

**The bubble opens at the pointer.** It shares one 440 × 440 window with the wheel, so it appears
wherever the wheel was, often over the text just rewritten.

## 2. What people will see

### Updates

| Step | Settings ▸ Updates | Bubble, if asked from the menu | Menu item |
| --- | --- | --- | --- |
| Checking | Checking for updates… | Checking for updates… | Checking for Updates… |
| Downloading | Downloading WheelAI 2.1.0… 45% | Downloading WheelAI 2.1.0… 45%, with **Hide** | Downloading Update… |
| Installing | Installing WheelAI 2.1.0… | Installing WheelAI 2.1.0… | Installing Update… |
| Ready | as today, with **Restart** | as today, with **Restart** | Restart to Update to 2.1.0 |
| Up to date, or failed | as today | as today | Check for Updates… |

- The bubble stays up until the update is ready, fails or is hidden. **Hide** only puts the progress
  away: the result still shows.
- The menu item stays clickable while it works. Clicking it brings the progress bubble up, even for
  a download the timer started.
- Settings shows a spinner in place of today's "Checking…" button, which does nothing.
- An action always comes first. If its bubble is up, the update waits and shows afterwards.
- Checks by the timer stay silent, as today, until there's a version to restart into.

### The bubble

- It always sits at the **bottom centre, 24 points above the Dock or taskbar**, or above the
  screen's edge when there's none.
- It opens on the **screen the mouse is on at that moment**. Each new bubble looks again: start a
  rewrite on one screen, move to another, and "Done, Undo" appears on the second. It doesn't chase
  the mouse while it's showing.
- This covers every status bubble: working, done with Undo, copy result, failed, copied, and
  messages such as "Select some text first".
- **Unchanged:** the wheel, its list form, Search, the language picker and the small floating button
  still open at the pointer, with the same opening and closing.

## 3. How to build it

### Phase A: update progress

1. **States** (`update.rs`). Add `Downloading { version, percent: Option<u8> }` and
   `Installing(version)`, plus `Update::working()` for the places that test for `Checking` today.
2. **Reporting.** The macOS `install` and the Windows `download` take a callback and report each
   step. Verification, signing checks and rollback don't change.
3. **Percentage.** Keep `curl`. Start it without waiting, and every 200 ms compare the file's size
   with the `size` GitHub lists for that asset. Report only whole-number changes, and hold at 99%
   until `curl` succeeds. With no size, show the words without a number. The size is only for
   display: SHA-256 still decides whether the file is good.
4. **Slow connections.** The download is cut off after 300 seconds, so anything under about
   1 Mbit/s can never update a Mac. For the zip only, give up when it stalls (under 1 KB/s for
   30 seconds) or after 30 minutes.
5. **Bubble** (`workflow.rs`, `status.rs`). Add `Mode::Updating` and `Stage::Updating`, which
   doesn't time out. The percentage is a `LiveText`, as Undo's countdown is, so the view isn't
   rebuilt and the words don't slide at every percent.
6. **Menu and faces** (`tray.rs`, `reaction.rs`, `views.rs`). Add the new words, with Orbit thinking
   while it works. The menu has no percentage, so it's rebuilt only when the step changes.

### Phase B: the bubble's place

1. **A second overlay.** Moving the shared window would carry the wheel's closing animation to the
   bottom of the screen. So the wheel keeps its window, and the bubble gets its own, "WheelAI
   status", about 520 × 170 to fit the longest message, its button and the shadow. Both use the same
   `Panel` and `view`, so there's still one implementation.
2. **Handing over** (`State::present`). A status mode fades the wheel out where it is, in the
   140 ms used when it's dismissed, and shows the bubble; a picking mode does the reverse. The one
   visible change is that an action's icon no longer glides from the wheel into the bubble, since
   they're now in different places.
3. **Placement.** Set Rune's `OverlayPlacement::Edge` (bottom, centred) with
   `DisplayTarget::UnderPointer` each time a bubble shows, so the screen is chosen afresh.
4. **The Dock.** On Windows, Rune already measures from above the taskbar. On a Mac it measures from
   the bottom of the full screen and would cover the Dock. Add `wheelai_platform::bottom_inset()`:
   on a Mac, the gap between `frame` and `visibleFrame` for the screen under the mouse; on Windows,
   zero. The window's own shadow room comes off the margin so the visible gap is 24 points.
5. **Keyboard.** The bubble needs the same key handling as the wheel. When a shortcut can't open the
   wheel, its message holds the keyboard so Return can't type over the selection. `return_keys` must
   work whichever window had the keys.
6. **Other users of the overlay.** `beat.rs` (blinking) and the waiting words in `tick` must reach
   the window that's showing.

`main.rs` is at 749 lines and `macos.rs` at 757 against the 750 target, so the overlay setup goes in
a new `bubble.rs` and the Mac inset in a new `macos/screen.rs`.

### Phase C: docs

README (Updates), architecture, testing (new preview modes, and "WheelAI status" as the window name
for bubble previews) and Windows compatibility. The README's pictures show only the wheel, Actions
and Insights, so they stay.

## 4. Testing

**Automated**

- The updater tests on both platforms also check the order of steps: downloading, then installing;
  neither when up to date; no installing after a damaged download.
- Percentages never go down, never pass 99 early, and cope with a missing or wrong size.
- Menu words and clickability for each state, and Orbit's face for each message.
- Which window each mode uses, and that an update never covers an action's bubble.
- Headless previews of the new bubble in light and dark, and of the longest message with a button.
- The four checks in `AGENTS.md`.

**By hand, on both platforms**

- One screen, then two with different scaling: wheel on one, mouse moved to the other before the
  result.
- Dock at the bottom, at the side and hidden; a full-screen app; the taskbar shown and auto-hidden.
- The wheel opens and closes as before, by choosing, Esc and clicking away.
- After an action, typing goes back to the app. Undo, Cancel and Copy result work in the new place,
  and clicks beside the bubble reach the app below.
- A real update on a slowed connection, from the menu and from Settings. Development builds can't
  update, so this needs a release build with an older version number.
- Memory with the window closed stays at 40 MB or less. Preparing the wheel at launch cost about
  6 MB, so expect no more than that for the bubble.

## 5. Risks

| Risk | What we do |
| --- | --- |
| Two overlay windows upset keyboard focus on a Mac | Test this first in Phase B. It has broken before, with Teams. |
| Progress looks frozen when GitHub sends no size | Orbit keeps moving, and the words say Downloading |
| The bubble covers a chat box at the bottom of the screen | 24-point gap, clicks pass round it, and it closes by itself as today |
| A full-screen app still reports the Dock's space | The bubble sits a little higher; check by hand |

## 6. Decisions to confirm

1. **Should "Working…" move to the bottom too, or only the result?** Recommended: both, so there's
   one place to look and it doesn't jump halfway.
2. **Should the download bubble stay up the whole time?** Recommended: yes, with **Hide**. Closing it
   early is what makes the check look broken today.

Build A, then B, each as its own `feat:` commit, with its docs, and install the dev build after each.
