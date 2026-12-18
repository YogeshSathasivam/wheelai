# Testing

## Automated

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
```

CI runs these on macOS and Windows for every pull request. The updater's test builds two fake
signed apps, publishes one as a local release and checks that a damaged download is refused and a
good one is installed.

Some tests are `#[ignore]` because they edit a real document. Open a TextEdit window, select some
text and run:

```bash
cargo test -p wheelai -- --ignored --test-threads=1
```

## Headless snapshots

Each page can be rendered without a window:

```bash
cargo run -p wheelai -- --snap home.png --scene home --theme light --scale 1 --at 1
```

Scenes: `home`, `actions`, `ai`, `shortcuts`, `settings`, `about`, `ready` (Home after setup)
and `access` (Home when macOS wants Accessibility again). Debug builds can also render
the overlay and play scripted input:

```bash
WHEELAI_CAPTURE=1 WHEELAI_PREVIEW=input target/debug/wheelai \
  --window "WheelAI actions" --script steps.json --at 1 --snap wheel.png --scale 1
```

## Testing by hand

- **Accessibility follows the signature.** Every rebuild is a new app to macOS. After installing
  a new build, remove WheelAI from System Settings ▸ Privacy & Security ▸ Accessibility and click
  **Allow…** again.
- **Shortcuts ignore synthetic input.** Global shortcuts don't fire from automation tools; press
  them on the keyboard.
- **Release builds hide the overlay from screen capture.** Use a debug build with
  `WHEELAI_CAPTURE=1` to record it.
- **Don't test in messaging apps you use.** WheelAI never presses Enter, but test edits belong in
  TextEdit or the Home page's Try it box.
