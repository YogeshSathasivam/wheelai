# Plan: keep formatting, and stop false "Edit uncertain" messages

**Rewrite formatted text in Teams and every other app without losing lists, bold or links, on Mac
and Windows**

*Written 23 December 2026 from user feedback, read from `feat/usage-and-prompts` at `1b2cb5d`.
Status: **built** on 23 December 2026, with the three recommendations in section 6 approved.*

**As built.** Checked in Teams, Outlook, Notes, Word, Safari, a Chromium editor and TextEdit on macOS; the results are in
[docs/testing](../testing/README.md#formatting-app-by-app). The Windows side is written to match and
compiles, but hasn't been tried there. Three things came up in testing:

- **Teams puts a pasted link on the selected words** instead of replacing them, and flattens long
  ones, even for its own copies. There WheelAI pastes an empty paragraph over the selection first, then
  the edit at the caret, and puts the original back if that fails. Since 23 December 2026 it does so
  for every formatted edit there: Teams also spreads bold, italic or a colour the selection starts
  with over everything pasted.
- **Office's clipboard points back into its own app,** so what was copied in Word stopped pasting
  there once WheelAI put the clipboard back. Those pointers are now left out.
- **Some things can't go back,** found with real messages in Outlook and Notes: part of a table, a
  picture the copy hasn't got, and a Notes checklist. There the answer is offered to copy.
- **A formatted edit gets 8 seconds to show,** since a Cocoa app's first one starts WebKit.

## 1. What's wrong today

There are two separate problems. Both come from WheelAI treating every selection as plain text.

### The false alarm

After pasting, WheelAI reads the field back and expects the same text, character for character, and
the same length. Editors like the one in Teams don't report text that way. A blank line between two
paragraphs isn't in what they report, so the text looks shorter than expected. WheelAI waits
1.5 seconds, then says "Edit uncertain. The result is on the clipboard." although the edit worked.

I reproduced this in a Chromium editor, the browser engine Teams, Slack, Chrome and Edge use. A
seven-line message with two blank lines went in correctly. The editor reported 65 characters, and
WheelAI wanted 67.

So **any message with a blank line can trigger it**. That's why it looks tied to long or formatted
messages. Automatic changes by the app, such as curly quotes or turning `1.` into a list, can do
the same.

It has side effects too: there's no Undo, the person's own clipboard isn't put back, and Insights
doesn't count the action as a replacement.

### The lost formatting

| Step | What happens | Result |
| --- | --- | --- |
| Reading | A numbered list is read as typed text: `1. first item` | The AI never learns it was a list |
| Writing | The result is written as plain text only | Lists, bold, links and headings are gone |
| Undo | The original is written back as plain text too | Undo doesn't bring the formatting back |

What I measured on this Mac, with throwaway text:

| Test | List | Bold | Link |
| --- | --- | --- | --- |
| TextEdit, WheelAI's current way of writing | Typed numbers | Lost | Lost |
| Mac text view, plain text pasted | Typed numbers | Lost | Lost |
| Mac text view, the same edit pasted as HTML | **Kept** | **Kept** | **Kept** |

**Not tested:** Teams itself, because that means typing in your real chats, and anything on
Windows. The Windows code makes the same exact comparison and pastes plain text only, so I expect
the same two problems there.

## 2. What people will see

- A numbered list stays a numbered list. The same goes for bullets, nested lists, bold, italic,
  underline, strikethrough, links, headings, quotes, code and tables.
- Mentions and pictures inside the selection aren't rewritten.
- The result takes the app's own look, as if the person had copied and pasted it there themselves.
- **Undo** brings the original back with its formatting.
- "Done" appears when the edit worked, including long messages. The person's clipboard is put back.
- "Edit uncertain" goes away. In its place:

| What happened | Message |
| --- | --- |
| The result is in the field, even if the app adjusted spacing, quotes or numbering | Done, with **Undo** |
| The field didn't change | This app didn't take the edit, with **Copy result** |
| The text changed in some other way at the same moment | Check your text, with **Copy result** |
| The AI's answer damaged the formatting twice | Couldn't keep the formatting, with **Copy result** |

Plain fields, such as search boxes and code editors, work as they do now.

## 3. How it will work

1. **Copy.** Once an action is chosen, WheelAI uses the app's own Copy on the selection, then puts
   the person's clipboard back. This gives the formatting exactly as the app writes it.
2. **Mark up.** The formatting becomes a few simple tags, such as `<ol><li>…</li></ol>`. Links,
   mentions, pictures and styles are replaced by numbers and stay on the computer.
3. **Rewrite.** The AI gets the words with those tags, and must return the same tags round the new
   words.
4. **Check.** Only known tags are allowed, and every link and mention must come back once, with
   nothing invented. If not, WheelAI asks once more, then stops without touching the text.
5. **Paste.** WheelAI puts the original styles, links and mentions back, then pastes a formatted
   and a plain version together. Each app picks the one it supports.
6. **Confirm.** WheelAI compares the words, not the spacing or list numbers.

If the copy has no formatting, or the app offers none, the plain path is used as today.

**What gets stricter, not looser:** the checks *before* writing stay exact. If the text, field or
app changed, nothing is written. Only the check *after* writing becomes more tolerant.

## 4. How to build it

Each phase is its own commit. Phase A is useful alone and can ship first.

### Phase A: stop the false alarm (Mac and Windows)

1. **One comparison for both systems** (new `wheelai-core/src/same.rs`). It ignores blank lines,
   repeated spaces, list markers at the start of a line, curly or straight quotes and invisible
   characters. It must still notice missing, extra or reordered words.
2. **Use it after writing**, in `macos.rs` (`shows`) and `windows/write.rs` (`landed`, `kept`). The
   text on either side must still match, and the strict length check goes.
3. **Remember what the app really shows** after the edit, and check that before Undo. Today it
   remembers what WheelAI expected, so Undo would refuse too.
4. **Wait better.** Allow up to 4 seconds for long text, stop as soon as it lands, and check in
   small steps. Today's wait holds up the whole app, bubble included.
5. **New messages** from the table above, in place of the "Edit uncertain" ones.

### Phase B: keep formatting on Mac

1. **Formatting** (new `wheelai-core/src/rich.rs`): read HTML, make the tags, check the answer, and
   rebuild the HTML. It needs a small, established HTML parser as a new dependency.
2. **Copy and paste** (`paste.rs`): press the app's own Copy menu item, found the way Paste is
   today, so no keys are simulated. Paste HTML along with plain text.
3. **Skip the direct write for formatted text.** It's what wiped the formatting in TextEdit.
4. **AI rules** (`wheelai-ai/src/lib.rs`): add the tag rules only when there's formatting. People's
   own prompts don't change. List numbers stop counting as "important details", which can wrongly
   reject an answer today.
5. **Undo** pastes the original copy back.

### Phase C: keep formatting on Windows

1. Read and write Windows' HTML clipboard format in `windows/clipboard.rs`. Saving and restoring
   everything already on the clipboard stays as it is.
2. Copy with a guarded Ctrl+C, with the same checks as today's Ctrl+V (decision 1).
3. Older rich text boxes that accept only RTF stay plain for now. Few apps still use them.

### Phase D: check app by app

Test in each app, fix what differs, and record the results in `docs/testing` and
`docs/windows/compatibility.md`.

## 5. Testing

**Automatic, on every change**
- The comparison: blank lines, renumbered lists, curly quotes, emoji, Tamil, Arabic and Chinese. It
  must also fail when words are missing or changed.
- Formatting there and back: nested lists, tables, links, mentions, and broken or hostile answers.
- Copied HTML samples from each app, with made-up text.
- Undo restores the original formatting.

**By hand, on each system**

| Group | Apps |
| --- | --- |
| Chat | Teams, Slack, Discord, WhatsApp |
| Email | Outlook (new and classic), Mail, Gmail, Zoho Mail |
| Documents | Word, OneNote, Notes, TextEdit, Notion |
| Browsers | Chrome, Edge, Safari, Brave |
| Plain, must not change | VS Code, Notepad, search boxes |

In each: a short line, a long message with blank lines, numbered and nested lists, bold with a
link, a mention, Undo, and that the clipboard comes back. Every action is tried on a list, since
Shorten may merge items and Translate changes every word. The formatting rules are also tried with
the cheapest model of each AI, as small models are the likeliest to break tags.

## 6. Decisions for you

1. **May WheelAI press Ctrl+C on Windows?** It already presses Ctrl+V there, and nothing else.
   *I recommend yes*, only on a checked selection and never in terminals. Without it, Windows gets
   the false alarm fix but still loses formatting.
2. **If the formatting can't be kept after two tries, what then?** *I recommend leaving the text
   alone and offering **Copy result***. The other choice is replacing it as plain text, which is
   what you asked to stop.
3. **Who tests in Teams?** *I recommend that I do, in your chat with yourself*, typing drafts and
   never sending. Otherwise, I'll give you a short checklist.

## 7. Limits and risks

| Risk | What we do |
| --- | --- |
| Some apps change what's pasted, and Teams may drop formatting it doesn't support | The result matches what copying and pasting by hand gives in that app. Phase D records differences |
| Google Docs draws its own page and shows assistive apps little of it | Not promised. It's tested in Phase D and listed if it doesn't work |
| Discord and WhatsApp use typed marks such as `**bold**` | The marks are part of the text, and the AI is told to keep them |
| macOS is adding a permission for apps that read the clipboard | WheelAI already reads it to put it back. If macOS asks, WheelAI explains why, and without permission uses the plain path |
| The clipboard is used twice for each formatted rewrite | Marked private so clipboard managers skip WheelAI's own text. If the person copies something meanwhile, theirs wins |
| Clipboard managers may record the first copy, which the app makes itself | It can't be marked in advance. The security notes will say so |
| Formatted text sends the AI slightly more | Only tags are added. Link addresses, mention details and hidden data stay on the computer |

**Not included:** adding formatting that wasn't there, rewriting text inside pictures or
attachments, and selections across separate table areas.

## 8. Documents to update with the build

`README.md`, `SECURITY.md`, `docs/README.md`, `docs/architecture`, `docs/testing`,
`docs/windows/native.md` (§5.7, §6) and `docs/windows/compatibility.md`.
