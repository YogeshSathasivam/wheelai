# Contributing to WheelAI

Thanks for helping. This guide covers setting up, the rules the code follows and how changes
ship.

## Set up

1. Install the Xcode Command Line Tools (`xcode-select --install`) and [rustup](https://rustup.rs).
   `rust-toolchain.toml` pins the Rust version; rustup installs it on first use.
2. Clone the repository and run the app:

   ```bash
   cargo run -p wheelai
   ```

3. Grant Accessibility to the build you run (Home ▸ **Allow…**). To test as an installed app,
   which Open at login needs, run `scripts/install-macos.sh`. It signs with the release
   certificate when that's in your keychain (see [docs/release](docs/release/README.md#signing)), so the permission lasts
   across reinstalls; otherwise each install asks again.

On Windows, install the Visual Studio Build Tools with the C++ workload (it brings the Windows
SDK) and rustup with the default MSVC toolchain, then `cargo run -p wheelai`. No permission is
needed. Open at login works only for a copy at `%LOCALAPPDATA%\Programs\WheelAI\wheelai.exe`.
The Codex live probe in PowerShell is
`$env:WHEELAI_PROBE='codex'; cargo test -p wheelai-ai live_probe -- --ignored --nocapture`.
To try the installer, install `rune-cli` at the Rune revision in `Cargo.lock`, then run
`rune bundle --bin-path ..\..\target\release\wheelai.exe --format win-setup --out-dir <folder>`
from `crates\wheelai` and open the setup.exe. `wheelai.exe --uninstall` removes it again.

[docs](docs/README.md) lists every document and says which describe the app as it is today.
[docs/testing](docs/testing/README.md) explains headless snapshots, the tests that need a real
TextEdit window and the traps of testing a menu-bar app by hand.

## Before you open a pull request

Run the same checks as CI:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
```

CI runs them on macOS and Windows for every pull request, and on Windows also lints the Arm build
(`--target aarch64-pc-windows-msvc`) and renders every page once. Pushing a branch alone doesn't
start it: open a draft pull request to check your work early. On Windows, the macOS code can
be linted too: `rustup target add aarch64-apple-darwin`, then clippy with
`--target aarch64-apple-darwin`. If you can, check the change in a real app as well: select
some text, run an action and undo it.

## Rules the code follows

[AGENTS.md](AGENTS.md) is the short version, for people and coding agents alike:

- **One canonical implementation.** Extend what exists instead of adding a parallel path.
- **Small files.** Aim for 750 lines and never pass 1,000. Keep view nesting to three levels.
- **Privacy first.** Never log drafts, AI output, credentials or window titles. Don't collect
  general keystrokes, clipboard history or the screen. The counts behind Insights hold ids and
  numbers only: recording never takes text, and nothing in `usage.json` leaves the computer.
  History's file is the only place a result may be saved, never while it's off, and never the text
  someone selected. The kind of text
  comes from the app: add an app to `wheelai-core/src/kinds.rs` with one line, by the id a real
  install reports, and note it in `docs/windows/compatibility.md`.
- **Saved files only grow.** In `preferences.json`, `usage.json` and `history.json`, add
  fields with defaults and never rename or remove one. A change to `usage.json` raises `STATS_VERSION`, one to
  `history.json` raises `HISTORY_VERSION`, and a file from
  every released version stays in `crates/wheelai-core/tests/fixtures/`, never edited, so each
  build is tested against it.
- **Fail closed.** On an unknown control, untrusted input or an ambiguous edit, change nothing and
  say why. Never send messages or press Enter in another app.
- **Rune stays pinned.** Move the Rune revision on purpose and test both platforms.
- **Providers stay isolated.** Check the provider's current documentation before changing how
  Codex, Copilot, Antigravity or `ant` is started, how ChatGPT or OpenRouter signs in, or how an
  API is called. WheelAI runs whatever Codex
  is installed; when a release changes its output, run `WHEELAI_PROBE=codex cargo test -p
  wheelai-ai live_probe -- --ignored --nocapture` against it, and after changing a built-in
  prompt, to read what it gives.

## Adding an AI

1. Add it to `Kind` in `crates/wheelai-ai/src/kind.rs`: its id, name, how it's reached
   (`Door`), what it costs (`Billing`), who sees the text, where to get a key and a short note.
   The note says its limit or cost, then what it needs, then who may use the text. Check each
   against the maker's own pages, call a command-line tool a CLI, and don't say "free" without its
   limit.
   `offer` groups it under Add an AI, and its place in `Kind::ALL` follows: free limits, a plan, pay per use.
   The settings file stores only the id, so ids never change.
2. An AI with an OpenAI-style chat API needs only its address, headers and messages in `api.rs`
   and its model filter in `api/catalog.rs`; it should support JSON answers. One whose address
   differs per user returns the fields to ask for from `Kind::ask`, and `place.rs` checks what
   the user types: `https://` only, and the provider's own host names where it has them. An app
   that speaks the Agent Client Protocol is a `Recipe` for `acp.rs`, like `copilot.rs` or `antigravity.rs`: find the maker's signed
   executable, start it with every tool off or denied in a throwaway folder, give each failure its reason and
   words (`Why::Limit.say("…")`, in `fault.rs`: what happens next goes by the reason),
   and give it a warm slot (raise `SLOTS`). Anything else gets its own module, like `codex.rs`.
   A sign-in in the browser uses `loopback.rs`, like `openrouter.rs` and `chatgpt.rs`.
   An app that only hands over a sign-in for a provider's API, like `ant.rs`, reuses that API's
   request in `api.rs` (`wire`) with its token in place of a key. Add the app's install commands
   to `install.rs`.
3. Give it its own logo in `logos.rs`, whose top comment says where logos come from, and a preview
   row in `providers::preview`.
4. Add it to the README, [SECURITY.md](SECURITY.md) and the bug report form's list of AIs.
5. Add its models' published prices to `prices.rs`: the cheapest one is the default. Look them up
   again when a maker changes its prices or brings out a cheaper model. To see what your connected
   AIs would pick, run `cargo test -p wheelai-ai live_defaults -- --ignored --nocapture`.
6. Test model filtering and reply parsing on recorded JSON, never with a real key in the
   repository, then try it by hand with your own key.

## Commit messages and releases

Every push to `main` that changes the app is released automatically, for macOS and Windows
together with one version, and the commit messages decide the version (see
[docs/release](docs/release/README.md)). Use
[Conventional Commits](https://www.conventionalcommits.org):

| Subject | Release |
| --- | --- |
| `fix: keep the caret after Undo` | patch, 0.4.1 → 0.4.2 |
| `feat: search every action from the wheel` | minor, 0.4.1 → 0.5.0 |
| `feat!: new preferences format` | major (minor while the version is 0.x) |
| `perf:`, `refactor:`, `build:`, `ci:`, `test:`, `docs:`, `chore:` | patch, if the app changed |
| A `Release-As: 1.0.0` line in the body | exactly that version, for a deliberate jump |

Write the subject in plain words for users; it becomes a line in the release notes. Keep each
commit to one change, and squash fix-ups before merging. The full rules are in
[.github/commit-message-instructions.md](.github/commit-message-instructions.md), which
`.vscode/settings.json` hands to Copilot's commit message button in VS Code.

## Reporting bugs and ideas

Use the [issue forms](https://github.com/YogeshSathasivam/wheelai/issues/new/choose). For bugs,
include your OS and version, the WheelAI version (on the About page) and the app you were writing
in. Don't paste private text: describe it instead.

Security problems go through [SECURITY.md](SECURITY.md), not public issues.

## Code of conduct

Everyone taking part agrees to the [Code of Conduct](CODE_OF_CONDUCT.md).

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).
