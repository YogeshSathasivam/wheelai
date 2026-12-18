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
   seconds (Settings ▸ Undo available for).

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
| `views.rs`, `pages.rs`, `providers.rs`, `shortcuts.rs` | The window's pages |
| `panel.rs` | The overlay: wheel, list, prompt and status |
| `ui.rs` | Palette, type scale, icons and shared controls |
| `login.rs` | Open at login through macOS Login Items |
| `update.rs` | Automatic updates from GitHub Releases |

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
