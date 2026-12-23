# Plan: History

**Open WheelAI and copy something it wrote earlier, on Mac and Windows**

*Written 23 December 2026 from user feedback ("History, so i can open the app and copy any old
things"), read from `feat/usage-and-prompts` at `e3c9519`. Status: **built** on 23 December 2026, with
History **on by default** and kept in **a plain file**. The checks by hand in section 9 and the
website's wording are still to do.*

## 1. The short version

- A new **History** page lists the results WheelAI wrote, each with a **Copy** button.
- It's **on by default**. It keeps **results only**, for **30 days**, **200 at most**, in one
  file on this computer.
- **Turning it off deletes everything**, after a warning that says so. While it's off, no text is
  stored.

## 2. What happens today

| Moment | What WheelAI holds | Until |
| --- | --- | --- |
| While an action runs | The selected text and its formatting, in memory | The action ends |
| Result written | The original, for Undo, in memory | 8 seconds by default, 30 at most |
| Result that couldn't be written | The result, behind **Copy result** | 15 seconds, then it's **lost** |
| Afterwards | Counts, action, AI and app names in `usage.json`. No text | Cleared by the person |

So nothing can be copied later, and a result that couldn't be written is easy to lose.

## 3. What people will see

**Where.** History gets its own place in the sidebar, right under Home, since the request is to open
the app and copy.

**From the start,** it's on. Home says so once, for new people and after the update that brings it:
"WheelAI now keeps your results for 30 days, on this computer only", with **Open History** and
**Got it**.

```
Search history

Today
 (icon)  Thanks for sending the designs. The header still           [Copy] [Delete]
         feels off to me. Could we talk tomorrow?
         Rephrase · Slack · 2:14 PM
 (icon)  Here are the three things we agreed…                       [Copy] [Delete]
         Shorten · Outlook · 11:02 AM · Not placed
Yesterday
 …

Keep history on this computer                                       [on]
Keep for                                              [1 day | 7 days | 30 days]
Clear history                                                       [Clear…]
```

| Part | How it works |
| --- | --- |
| A row | The first two lines of the result, then the action, app and time. Clicking it shows the full text |
| **Not placed** | Marks a result the app didn't take, or that WheelAI couldn't confirm |
| **Copy** | Copies with lists, bold and links when they were kept, plus plain text for apps that need it. The button says "Copied" |
| Search | Looks through the results and the action and app names |
| **Delete** | Removes that item at once |
| **Clear…** | Warns first, in the same dialog. Removes everything |
| Long lists | 20 at a time, with **Show more**, so the switch below stays easy to reach |
| Switch off | Warns first, then stops keeping **and deletes everything** (below). With nothing saved, it just turns off |
| Keep for | Choosing fewer days deletes what's older. If that would delete anything, it warns first too |
| Nothing yet | Orbit and "Results you get from now on show up here." |
| Switched off | "History is off. Nothing is stored." and **Turn on history** |

**The warning** is a dialog like Create action's, because this can't be undone:

> **Turn off history?**
> This deletes all 24 saved results from this computer. You can't get them back.
> **[Cancel]** **[Turn off and delete]**

Cancel is the safe choice: Escape does the same, and Return never deletes. If the file can't be
deleted, the dialog says so and History stays on, so "off" always means nothing is stored.

## 4. What is kept

**Each item:** the result's words, its formatting if there is any, the action's name, the app's name
and id, the time, and whether it was placed.

**Never kept:** the selected text, the action's prompt, window titles, web addresses of the page,
or which field it was. Links inside a formatted result are kept, because they're part of it.

| How the action ended | Kept? | Why |
| --- | --- | --- |
| Result written | Yes | The main case |
| Result offered to copy, copied or not | **Yes, as "Not placed"** | This is the one people lose today |
| Undone | No, the item is removed | They said they didn't want it. Insights does the same |
| Cancelled, failed, turned down by WheelAI's checks, "Already looks good" | No | There's no result to use |
| **Try it here** on Home | No | It's practice text |

**Limits.** 30 days by default, and 200 items or 1 MB, whichever comes first. The oldest go first.
Formatting over 64 KB, as Word can produce, is left out and that item copies as plain text.
Expired items go as soon as they're too old. If WheelAI isn't running, they go the next
time it starts.

**Apps and sensitive text**
- **Never use in:** WheelAI refuses these apps before reading anything, so they can't reach History.
  Adding an app there also removes its items from History, and the page says how many.
- **Password fields:** never read, so never kept.
- **Count which apps** switched off on Insights: History leaves app names out too, so that switch
  stays true. Those items can't be matched to an app later.
- **Everything else can't be recognised.** WheelAI can't tell a private message from any other, and
  guessing would give false comfort. What protects people is that History is short-lived, stays on this
  computer and is easy to delete.

## 5. Privacy: the promises this changes

These say, in some form, that no text is kept. They must change **in the same release**.

| Where | What it says now | What it should say |
| --- | --- | --- |
| `README.md:224` | "It keeps no history of your text" | "It keeps the results it writes for 30 days, on your computer only. Turn History off to delete them and keep nothing" |
| `README.md:227` | "It never keeps your text, the AI's answers… or the time of day" | The same, but clearly about **Insights** only |
| `SECURITY.md:22` | Text is "never logged or stored" | "never logged. Results are kept in History on your computer until they expire or you turn it off". The selected text is never stored |
| App, About ▸ Privacy (`views.rs:633`) | "Nothing kept. No history…" | Follows the switch: "Results kept for 30 days, on this computer only" when on, "Nothing kept" when off |
| App, Insights (`insights_page.rs:481`) | "Your text, the AI's answers and what you type are never kept." | "Insights never keeps your text…" |
| `CONTRIBUTING.md:57` and `AGENTS.md:6` | "Never log drafts, AI output…" | Stays, plus: "History's file is the only place a result may be saved, and never when it's off" |
| `docs/architecture` (Done) and `reaction.rs:3` | Text before and after is never "kept or logged" | "not kept for this" |
| Website: home page, its questions, and `/privacy` | "keeps no history of your text", "never keeps your text" | As the README. **It isn't in this repository**, so it needs its own change |

**Promises that don't change:** nothing goes to a WheelAI server, text goes only to the AI running
the action, nothing is logged, and password fields are never read. History is never sent to an AI.

The product requirements ask for no stored writing by default (principle 8, FR-13) and "No persisted
text history" (section 11). On by default goes against both. That document is kept as a record, so
it stays as written, and this plan records the change.

### On by default

**Decided by the owner on 23 December 2026:** there are no users yet to surprise, and History is
useful only if it was already on when something is needed.

What makes that fair: Home says it once, the privacy wording changes in the same release, and
turning it off deletes everything. Installed copies update themselves, so anyone who does have
WheelAI gets History on with that update. The note on Home is for them.

## 6. How it's stored

**One plain file, like Insights' `usage.json`,** written by the same guarded code: never through a
link, at most 1 MB, and replaced whole or not at all. No encryption, no key and no new dependency.

| | Mac | Windows |
| --- | --- | --- |
| File | `~/Library/Application Support/app.WheelAI.WheelAI/history.json` | `%LOCALAPPDATA%\WheelAI\WheelAI\data\history.json` |
| Who can read it | Your account only | Your account only, as Windows sets for that folder |

On Windows, preferences are in the *Roaming* folder, which some workplaces copy between computers.
History goes in the *Local* one.

**What that means:** anyone or any program using your account can read it, as with your documents,
and backups include it. FileVault and BitLocker protect it when the computer is off. The security
notes will say this plainly.

**Why not encrypt it?** I first planned to, with the key in the system's password store. Tested on
23 December 2026, the Mac Keychain refused the key to a second build signed with the same release
certificate, so macOS would ask for the login password after every update. Keeping the key in a file
beside the history adds little. **The owner chose the plain file.**

**If something goes wrong, nothing is overwritten and rewriting still works:**

| Problem | What happens |
| --- | --- |
| The file is damaged | Nothing is saved. The page says so, and **Start over** deletes it after a warning |
| A newer WheelAI wrote it | Left alone, and nothing is added |
| A save fails | The page says the latest result wasn't kept |

## 7. Settings and older versions

- Three new preferences: `keep_history` (on), `history_days` (30) and whether Home's note was seen.
  Each stays out of the file while at its default, so older settings files load unchanged.
- **If the settings can't be read, nothing is kept.** WheelAI then runs on defaults, which would
  otherwise turn History back on for someone who had turned it off.
- An **older** WheelAI can't read settings once one of these has changed. It leaves the file alone
  and says settings are unavailable, as already happens with a hidden menu bar icon.
- The history file has its own version number and follows the "saved files only grow" rule.
- **Reset all settings** deletes the history and leaves History on, as it is by default.
  Its description says so.
- **Uninstalling on Windows** deletes it. Dragging the Mac app to the Trash can't, so the README
  will say to turn History off first.

## 8. Steps to build it

Each step is its own commit on `feat/usage-and-prompts`, with the dev build installed after steps
4 and 5.

1. **Test the Mac password question.** *Done; it settled section 6.*
2. **Storage** (new `wheelai-core/src/history.rs`, plus `settings.rs`): items, limits, expiry,
   versions and the new preferences.
3. **Recording** (new `wheelai/src/history.rs`, hooks in `workflow.rs`): save once the edit is
   finished, so it never slows a rewrite. Hooks go where the result is written or
   offered (`finish`, `unkept`) and where Undo succeeds (`restore`).
4. **The page** (new `wheelai/src/history_page.rs`): list, search, Copy, Delete, Clear, the switch
   with its warning, and every state above. `main.rs` is at 746 lines, so its preview scenes move to
   their own file first.
5. **Everything around it:** Reset, Never use in, Windows uninstall, Home's note, and all the
   wording in section 5.
6. **Check by hand** on both systems and record it in `docs/testing`.

## 9. Testing

**Automatic, on every change**
- On by default for new and existing settings. Off, or with settings that can't be read, a full run
  creates no file.
- Turning off: Cancel and Escape change nothing, confirming deletes the file, and a failed
  delete leaves History on and says so. Choosing fewer days warns only when it would delete
  something.
- Each ending in section 4 is kept or left out as listed, and Undo removes only its own item.
- Limits: day 30 against day 31, item 201, and the 1 MB cap.
- A damaged, linked, oversized or newer file is refused and left as it was.
- Old settings load and are written unchanged. A fixture of the first history format always loads.
- Items can't be printed in logs or error messages. Previews and tests never touch the real history.
- The page comes to rest, and its colours pass the contrast check.

**By hand, on each system**
- Copy a list with bold and a link into Teams, Word and a plain field.
- Restart, update and reinstall WheelAI, then open History.
- Use the page with only the keyboard, and with VoiceOver and Narrator.

## 10. Limits and risks

| Risk | What we do |
| --- | --- |
| Stored messages are more sensitive than anything WheelAI keeps today | Results only, short life, this computer only, said once on Home, and turning it off deletes all |
| The History page shows messages while someone shares their screen | Closing the window leaves History, so WheelAI never opens on it by itself |
| Copying puts the result on the clipboard, where clipboard managers may keep it | The same as **Copy result** today. The security notes will say so |
| Clear can't reach old backups | The README will say so |
| A workplace may not allow stored text | It can be turned off, but each person has to do it. There's no setting for a whole workplace |

**Not included:** syncing, exporting, pinning, putting an old item back into its app, a lock with
Touch ID or Windows Hello, and results from before the update that brings History.

## 11. Documents to update with the build

`README.md` (features, Use, Updates, Privacy), `SECURITY.md`, `CONTRIBUTING.md`, `AGENTS.md`,
`docs/README.md`, `docs/architecture`, `docs/testing` and `docs/windows/compatibility.md`, plus the
website's home and privacy pages.

## 12. Decisions for you

**Decided:** on by default, a plain file, results only, 30 days with 1 and 7 as choices, a warning
before turning off, and the documents in section 11 updated with the build.

**Still open:** who changes the website? It promises "no history of your text" on two pages, so it
must change on release day.

## Sources

Checked on 23 December 2026.

- Apple: [Mac keychains, TN3137](https://developer.apple.com/documentation/technotes/tn3137-on-mac-keychains)
- Microsoft: [known folders](https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid)
- Copying with formatting: `copy_rich_then` in the pinned Rune, which writes HTML and plain text on
  both systems
