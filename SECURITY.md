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

- **Text:** read only when you run an action, sent only to the AI you chose, never logged or
  stored. Password fields are never read.
- **Edits:** WheelAI replaces text only after checking that the field still holds what you
  selected, and fails closed on anything unexpected. It never sends messages or presses Enter,
  and never edits terminals, where a line break would run a command.
- **Windows:** WheelAI can't reach apps running as administrator and never runs elevated. When
  an app needs a paste, your clipboard is saved first and put back afterwards; if it holds
  something that can't be put back exactly, WheelAI pastes nothing and offers the result to copy.
  Codex, Copilot and Antigravity run only with their makers' Authenticode signatures, inside a
  Job Object that ends them with WheelAI and stops them starting any other program (except the
  browser for sign-in).
- **AI providers:** Codex and Copilot run with tools, web search and file access turned off, in a
  temporary folder. Antigravity has no switch that removes its tools, so it runs with rules that
  deny every file, command, web and MCP tool, its paid credits off, in a temporary folder deleted
  after each action; WheelAI also stops any app the moment it tries a tool. You sign in with the
  providers' own tools; WheelAI never handles their passwords or tokens. OpenRouter, Groq,
  Gemini, OpenAI, Anthropic, Mistral, DeepSeek and xAI are reached only over
  HTTPS at their official API addresses, through the system's `curl` with redirects refused, and
  get only the instruction and the selected text, never tools. xAI is asked not to store the
  request. Azure OpenAI, Cloudflare Workers AI and **Other** go to the address the user gives:
  `https://` only, with no name, password, query or fragment in it; Azure only at Azure's own
  host names, Cloudflare only at `api.cloudflare.com`. An **Other** service sees the text and the
  key, so the AI page says to use only one you trust.
- **Keys:** a pasted key is checked with its provider, then kept in the macOS Keychain or Windows
  Credential Manager, never in the preferences file or a log. The field that takes it is masked
  and wiped from memory; the key travels to `curl` on standard input, not the command line.
  OpenRouter's sign-in uses its PKCE flow with a one-time listener on `localhost`. The address
  and model given for Azure, Cloudflare or Other are kept next to the key and checked again each
  time they're read. Removing an AI or resetting WheelAI deletes its key and address. Provider
  error text is never shown or logged.
- **Updates:** downloaded only from this repository's GitHub releases over HTTPS, checked
  against the release's SHA-256, bundle ID and version, and verified with `codesign`. When releases
  are signed with the project certificate, an update must be signed with the same certificate as
  the installed app, or it isn't installed.

Things we'd especially like to hear about: ways to make WheelAI edit text the user didn't select,
leak text or credentials, or install something that isn't a WheelAI release.
