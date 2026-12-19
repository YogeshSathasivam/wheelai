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
  Codex and Copilot run only with their makers' Authenticode signatures, inside a Job Object that
  ends them with WheelAI.
- **AI providers:** Codex and Copilot run with tools, web search and file access turned off, in a
  temporary folder. You sign in with the providers' own tools; WheelAI never handles your
  passwords or tokens.
- **Updates:** downloaded only from this repository's GitHub releases over HTTPS, checked
  against the release's SHA-256, bundle ID and version, and verified with `codesign`. When releases
  are signed with the project certificate, an update must be signed with the same certificate as
  the installed app, or it isn't installed.

Things we'd especially like to hear about: ways to make WheelAI edit text the user didn't select,
leak text or credentials, or install something that isn't a WheelAI release.
