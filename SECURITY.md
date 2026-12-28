# Security policy

WheelAI reads and replaces text in other apps and installs its own updates, so we take security
reports seriously.

## Supported versions

Only the [latest release](https://github.com/YogeshSathasivam/wheelai/releases/latest) gets
fixes. Release builds update themselves, so most people already run it.

## Reporting a vulnerability

Please **don't open a public issue.** Report it privately through
[GitHub's security advisories](https://github.com/YogeshSathasivam/wheelai/security/advisories/new).
Include what you found, how to reproduce it and the versions affected.

You can expect an acknowledgement within a few days and a fix or a plan within two weeks for
confirmed issues. We'll credit you in the release notes unless you'd rather we didn't.

## What WheelAI does to stay safe

- **Text:** read only when you run an action, sent only to the AI running it, and never logged.
  The text you select is never stored. Password fields are never read.
- **History:** the results WheelAI writes are kept in `history.json` on your computer for 30 days
  (or 1 or 7), 200 at most, with the action, the app and the time. The file is readable only by
  your account but isn't encrypted, so a program running as you can read it, and backups include
  it. It's never sent anywhere. Turning History off deletes the file, and nothing is kept while
  it's off or if WheelAI can't read your settings. Apps in **Never use in** are never read, so
  nothing from them is kept. Copying a result puts it on the clipboard, where a clipboard manager
  may record it.
- **Insights:** the Insights page's numbers stay on your computer, in `usage.json`: counts, word
  totals and the names of the apps you used WheelAI in, never your text. You can switch them off.
- **Edits:** WheelAI replaces text only after checking that the field still holds what you
  selected, and fails closed on anything unexpected. It never sends messages or presses Enter,
  and never edits terminals, where a line break would run a command.
- **Formatting:** to keep it, WheelAI has the app copy the checked selection, then pastes the result
  over it. On macOS it presses the app's own Copy and Paste menu items; on Windows it sends
  Ctrl+C and Ctrl+V, and no other keys. Your clipboard is saved first and put back afterwards.
  What WheelAI puts there is marked private, so clipboard managers skip it, but the first copy is
  the app's own and a clipboard manager may record it. The AI gets the words with plain tags; link
  addresses, mention details and styles stay on your computer, and its answer is rebuilt from the
  original's formatting, so it can't add links, scripts or anything else of its own.
- **Windows:** WheelAI can't reach apps running as administrator and never runs elevated. When
  an app needs a paste, your clipboard is saved first and put back afterwards; if it holds
  something that can't be put back exactly, WheelAI pastes nothing and offers the result to copy.
  Codex, Copilot and Antigravity run only with their makers' Authenticode signatures, inside a
  Job Object that ends them with WheelAI and stops them starting any other program (except the
  browser for sign-in).
- **AI providers:** Codex and Copilot run with tools, web search and file access turned off, in a
  temporary folder. Antigravity has no switch that removes its tools, so it runs with rules that
  deny every file, command, web and MCP tool, its paid credits off, in a temporary folder deleted
  after each action; WheelAI also stops any CLI the moment it tries a tool. You sign in to these
  three with their own tools, and WheelAI never handles their passwords or tokens. OpenRouter,
  Groq, Gemini, OpenAI, Anthropic, Mistral, DeepSeek and xAI are reached only over HTTPS at their
  official API addresses, through the system's `curl` with redirects refused, and get only the
  instruction and the selected text, never tools. OpenAI and xAI are asked not to store the
  request. Azure OpenAI, Cloudflare Workers AI and **Other** go to the address the user gives:
  `https://` only, with no name, password, query or fragment in it; Azure only at Azure's own
  host names, Cloudflare only at `api.cloudflare.com`. An **Other** service sees the text and the
  key, so the AI page says to use only one you trust.
- **ChatGPT:** you sign in on OpenAI's own page in your browser (OAuth with PKCE, back to a one-time
  port on this computer). WheelAI never sees your password. It keeps a renewal token, the ID OpenAI gave the sign-in and a random name for this
  computer in the Keychain or Credential Manager; access tokens last an hour and stay in memory.
  OpenAI's reply also names who signed in, which WheelAI doesn't keep. Removing ChatGPT or resetting
  deletes all of it and asks OpenAI to end the sign-in; without a connection, it ends by itself
  within 30 days. The sign-in goes only to `auth.openai.com`, and your text only to
  `api.openai.com`, which is asked not to store it.
- **Anthropic sign-in (Mac):** you sign in through Anthropic's own `ant` CLI, and WheelAI runs it
  only if it carries Anthropic's Developer ID signature. WheelAI asks `ant` for a short-lived
  access token, keeps it in memory for ten minutes at most and sends it only to Anthropic's API.
  The token is never saved, shown or logged. WheelAI never sees your password, never reads `ant`'s
  files and never signs you out, since Anthropic's other tools share that sign-in.
- **Keys:** a pasted key is checked with its provider, then kept in the macOS Keychain or Windows
  Credential Manager, never in the preferences file or a log. The field that takes it is masked
  and wiped from memory; the key travels to `curl` on standard input, not the command line.
  OpenRouter's sign-in uses its PKCE flow with a one-time listener on `localhost`. The address
  and model given for Azure, Cloudflare or Other are kept next to the key and checked again each
  time they're read. Removing an AI or resetting WheelAI deletes its key and address, checks
  that they're gone, and ends any sign-in or key check still under way, so none is saved later.
  A key also exists at its provider until it's deleted there. Provider
  error text is never shown or logged.
- **Updates:** downloaded only from this repository's GitHub releases over HTTPS, checked
  against the release's SHA-256 and version. On a Mac the bundle ID and `codesign` signature are
  checked too; on Windows, the Authenticode signature. When the installed app is signed with a
  certificate, an update must come from the same signer, or it isn't installed. Windows releases
  aren't signed yet, so there an update relies on HTTPS and the SHA-256.

Things we'd especially like to hear about: ways to make WheelAI edit text the user didn't select,
leak text or credentials, or install something that isn't a WheelAI release.
