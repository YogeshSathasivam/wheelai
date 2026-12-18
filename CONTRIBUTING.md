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
   which Open at login needs, run `scripts/install-macos.sh`.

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

CI runs them on macOS and Windows. If you can, check the change in a real app as well: select
some text, run an action and undo it.

## Rules the code follows

[AGENTS.md](AGENTS.md) is the short version, for people and coding agents alike:

- **One canonical implementation.** Extend what exists instead of adding a parallel path.
- **Small files.** Aim for 750 lines and never pass 1,000. Keep view nesting to three levels.
- **Privacy first.** Never log drafts, AI output, credentials or window titles. Don't collect
  general keystrokes, clipboard history or the screen.
- **Fail closed.** On an unknown control, untrusted input or an ambiguous edit, change nothing and
  say why. Never send messages or press Enter in another app.
- **Rune stays pinned.** Move the Rune revision on purpose and test both platforms.
- **Providers stay isolated.** Check the provider's current documentation before changing how
  Codex or Copilot is started. WheelAI runs whatever Codex is installed; when a release changes
  its output, run `WHEELAI_PROBE=codex cargo test -p wheelai-codex live_probe -- --ignored
  --nocapture` against it.

## Commit messages and releases

Every push to `main` that changes the app is released automatically, and the commit messages
decide the version (see [docs/release](docs/release/README.md)). Use
[Conventional Commits](https://www.conventionalcommits.org):

| Subject | Release |
| --- | --- |
| `fix: keep the caret after Undo` | patch, 0.4.1 → 0.4.2 |
| `feat: add a Summarize action` | minor, 0.4.1 → 0.5.0 |
| `feat!: new preferences format` | major (minor while the version is 0.x) |
| `docs:`, `ci:`, `build:`, `refactor:`, `test:` | patch, if the app changed |

Write the subject in plain words for users; it becomes a line in the release notes. Keep each
commit to one change, and squash fix-ups before merging.

## Reporting bugs and ideas

Use the [issue forms](https://github.com/YogeshSathasivam/wheelai/issues/new/choose). For bugs,
include your macOS version, the WheelAI version (About) and the app you were writing
in. Don't paste private text: describe it instead.

Security problems go through [SECURITY.md](SECURITY.md), not public issues.

## Code of conduct

Everyone taking part agrees to the [Code of Conduct](CODE_OF_CONDUCT.md).

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).
