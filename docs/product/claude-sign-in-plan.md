# Plan: sign in to Claude with the `ant` app

Status: approved and built. The entry is named **Anthropic sign-in**: it sits next to **Anthropic** in
the list and says plainly what sets it apart.

## What the user asked for

Anthropic's Console now offers a sign-in in place of an API key:

1. Install Anthropic's `ant` command-line app.
2. Run `ant auth login`. The browser opens, the person picks an organization and workspace, and
   the sign-in is saved on the computer. If `ANTHROPIC_API_KEY` is set, it is used instead.
3. Anything that uses Anthropic's tools, such as `ant messages create`, now works without a key.

Today WheelAI reaches Claude only through a pasted key. This plan **keeps that Anthropic entry
exactly as it is** and adds a second entry, **Anthropic sign-in**, that uses the `ant` app's
sign-in instead of a key. The person can add either one, or both.

## What I checked (22 December 2026)

Upstream, from Anthropic's own pages and release:

- **The documented route for other programs** ("CLI scripting and automation"):
  `ant auth print-credentials --access-token` prints the signed-in account's access token,
  renewing it first when it has expired or is about to. The token goes in an
  `Authorization: Bearer` header. `x-api-key` is only for keys. `/v1/messages` needs no extra
  header with a token. Other routes, `/v1/models` among them, may need
  `anthropic-beta: oauth-2025-04-20`.
- **Where the sign-in lives:** `~/.config/anthropic/` on macOS (`%APPDATA%\Anthropic` on
  Windows), one profile per sign-in. The token file is the `ant` app's own, and its format isn't
  a published contract.
- **How the sign-in runs:** `ant auth login` opens the browser and waits for the approval.
  Without a browser it asks for a pasted code, and with no keyboard that fails
  (`read code from stdin: EOF`). Sign-ins expire some weeks after login, however much they're
  used. `ant auth logout` signs out every Anthropic tool on the computer that shares the
  profile, the SDKs included.
- **Which credential wins inside `ant`:** `ANTHROPIC_API_KEY`, then `ANTHROPIC_AUTH_TOKEN`, then
  the profile named by `ANTHROPIC_PROFILE`, then the active profile on disk.
- **Billing:** the sign-in bills the Claude Console organization per use, exactly like a key.
  It is not a Claude Pro or Max plan. Max, Ultra and Team plans include monthly API credits the
  owner can claim for one Console organization.
- **Install and signature (macOS):** `curl -fsSL https://platform.claude.com/install/ant.sh | sh`
  installs to `~/.local/bin/ant` (`/usr/local/bin` as root), or through Homebrew
  (`brew install anthropics/tap/ant`) in Homebrew's bin folder. The script refuses any binary
  not signed with Developer ID team `Q6L2SF6YDW`. `go install` builds are unsigned.
- **Windows:** the install script doesn't run on Windows, and the docs offer only WSL. Release
  2.23.0, published 21 December 2026, has `ant_*_windows_*.zip` files but no installer and no
  fixed install folder. Its release config (`.goreleaser.yml`) signs and notarizes only the
  macOS build, so the Windows build isn't signed at all.
- **From `ant`'s source** (`pkg/cmd/cmd_auth.go`):
  - `auth login` races the browser's callback against a code pasted on stdin. With stdin closed
    the callback path carries on alone, so another app can run it. It waits five minutes by
    default.
  - `print-credentials --access-token` renews the token when less than two minutes are left,
    prints it on one line, and fails when no one is signed in.
- **Another `ant`:** Apache Ant, a Java build tool, installs a command with the same name, often
  in Homebrew's folder.
- **Terms:** the docs call the sign-in "intended for local development and scripting on your
  own machine". They don't say whether another app may use it. See Open questions.

In WheelAI:

- `Kind::Anthropic` already sends Messages API requests with `x-api-key`,
  `anthropic-version: 2026-10-21`, a JSON schema for the answer, and no tools (`api.rs`). Its
  models come from `/v1/models` and are listed cheapest first (`api/catalog.rs`). **It stays
  unchanged.**
- Apps WheelAI runs (Codex, Copilot, Antigravity) have `Door::App`: they're found at fixed
  paths, their signature is checked, and they run with a cleared environment.
  - `codex::sign_in` runs `codex login` for up to five minutes.
  - `forget` leaves an app's sign-in alone.
  - `install.rs` shows the makers' install commands when an app is missing or unsigned.
- `docs/architecture/README.md` says no more AIs are planned. This plan adds one entry by your
  request, so that line changes. The new entry needs no new provider code: it reuses the
  Anthropic request.

## Decisions (my recommendations)

1. **Two entries.**
   - **Anthropic** (id `anthropic`) stays as it is today: a pasted key, kept in the Keychain.
   - **Anthropic sign-in** (new id `anthropic-signin`, which never changes once shipped) uses the
     `ant` sign-in.
   - Each entry has its own place in the AI list, its own model choice and its own row on the
     Usage page.
   - Neither entry ever uses the other's credential. If both are on the list, the person's
     order decides which runs first. A signed-out entry hands the action to the next one, which
     can be the key.
2. **The sign-in entry is an app, like Codex.** It has `Door::App`: **Add** looks for the app,
   offers the install sheet when it's missing, signs in through it, and removing the entry
   leaves the app's sign-in alone. Unlike the other apps, it's billed per use (`Billing::PerUse`),
   so **Use free options first** places it with the paid AIs.
3. **Get the token from `ant auth print-credentials --access-token` and call the API directly.**
   It uses the same request code as the key entry, through WheelAI's own checked HTTPS path
   (`net.rs`). Only the header differs.
   - Not by running `ant messages create` for each action: that means a second request path,
     the body squeezed into flags, and provider errors as text on stderr to parse.
   - Not by reading `~/.config/anthropic/credentials/*.json`: that file belongs to `ant`, its
     format can change, and WheelAI would have to renew tokens itself. "Never touches their
     credentials" stays true, as it is for the other apps.
   - Not by running our own OAuth with Anthropic's client id: undocumented for other apps.
4. **WheelAI never reads `ANTHROPIC_API_KEY` and never passes the environment to `ant`.**
   - An app opened from the Dock doesn't see variables set in a shell, so reading them would
     work one day and not the next.
   - A stale variable must not quietly take the place of the sign-in.
   - `ant` runs with the same cleared environment as the other apps (`PATH=/usr/bin:/bin`,
     `HOME`), so it uses the active profile in its default folder.
   - Someone who wants a key uses the **Anthropic** entry.
5. **WheelAI never signs out of `ant`.** Removing **Anthropic sign-in** only takes it off the
   list. `ant auth logout` would also sign out the SDKs and other tools that share the profile.
6. **Windows: the sign-in entry isn't offered yet.** It comes when Anthropic ships a Windows
   installer with a fixed folder and a signer WheelAI can check. Until then the Windows AI page
   leaves it out, and a settings file that lists it skips it, as it does any AI it can't use.
   The key entry works on Windows as today. Unknown controls fail closed, as AGENTS.md asks.
7. **The token lives only in memory.**
   - It is never saved to the Keychain, settings or logs.
   - It goes to curl on stdin, as keys do.
   - It is kept for at most ten minutes. On a 401 it is fetched once more and the request is
     tried once more.
   - `ant`'s output is capped at 4 KB, and only a single line shaped like a token is accepted.
     Anything else, and everything `ant` writes to stderr, is dropped unread.

## What the person sees

**AI page, Add an AI (macOS)** lists both:

| Entry | Button | Note |
| --- | --- | --- |
| Anthropic | Add key… | Claude, pay per use with an API key, billed apart from Claude plans. (Today's wording, with "with an API key" added.) |
| Anthropic sign-in | Add | Claude, pay per use through your Claude Console sign-in in the ant app. No key needed. Billed apart from Claude plans. |

Both say "Your text goes to Anthropic." The sign-in entry gets its own icon, not the key, so the
two rows tell apart at a glance.

**Add** on Anthropic sign-in:

1. WheelAI looks for a signed `ant`.
   - **Missing:** the install sheet opens with Anthropic's installer and Homebrew, the way
     Codex's does. "Run one of these in Terminal. WheelAI notices ant by itself, then you can sign
     in here." When `ant` is a `go install` build: "This copy of ant isn't Anthropic's signed
     build…".
2. WheelAI asks `ant` for a token.
   - **Already signed in** (for example in Terminal, as on Anthropic's page): the entry is added
     at once. No browser opens.
3. Otherwise the row offers **Sign in**, which runs `ant auth login`. The browser opens to
   Anthropic's sign-in, and WheelAI waits up to five minutes, like Codex.
   - **Approved:** the entry is ready.
   - **No browser could open, or it timed out:** "Finish signing in in Terminal with
     `ant auth login`." The command can be copied.

One line under the entry says that the sign-in is shared with Anthropic's other tools on this Mac
and is billed to the Console organization.

**Added:** the row's detail reads "Signed in with ant". The key entry keeps "Key ending 1234".
Models, order, the model picker and Use free options first work for each as today.

**Errors.** They are fixed words, as today, and none of `ant`'s or Anthropic's own text is shown:

| What happened | What the person reads |
| --- | --- |
| `ant` missing | Install the ant app |
| `ant` not Anthropic's signed build | ant signature verification failed |
| No sign-in, or `ant` can't renew it | Sign in to Anthropic |
| Still refused after a fresh token | Sign in to Anthropic again |
| Out of credit | Anthropic is out of credit (the message used today) |

"Sign in to Anthropic" starts with "Sign in", so the action passes to the next AI, as it does
for signed-out apps. The status message offers **Open AI settings**. The key entry's messages
don't change.

## The work, in order

Each step leaves the app building and the tests passing, and gets its own commit.

### 1. `wheelai-ai`: the sign-in entry (`feat(ai): reach Claude through the ant sign-in`)

- **`kind.rs`:**
  - `Kind::AnthropicSignIn` goes right after `Kind::Anthropic` in `Kind::ALL`, which grows to
    15. Id `anthropic-signin`, name "Anthropic sign-in", company "Anthropic", `Door::App`,
    `Billing::PerUse`, no key page, its note.
  - The `Door::App` doc says "signed in with the user's account" instead of "plan".
  - `Kind::offered()` leaves the sign-in entry out on Windows.
- **New `ant.rs`** (about 150 lines):
  - `binary()` checks `~/.local/bin/ant`, `/opt/homebrew/bin/ant` and `/usr/local/bin/ant`,
    resolves each real path, and takes the first one signed with a Developer ID certificate of
    team `Q6L2SF6YDW`. That is the same requirement Anthropic's install script checks. The
    release config sets no signing identifier to pin, so none is required. A copy that isn't
    Anthropic's, such as Apache Ant or a `go install` build, is skipped.
  - Windows returns "Sign in with ant isn't available on Windows yet".
  - `token()` runs `ant auth print-credentials --access-token`: cleared environment, 15-second
    deadline, stdout capped and shape-checked, stderr dropped. It caches the token in memory.
  - `sign_in()` tries `token()` first, then runs `ant auth login` with a five-minute deadline
    and no stdin.
- **`api.rs`:**
  - `Client` holds `Auth::Key(..)` or `Auth::Token(..)`.
  - `Client::saved` gives the key entry its Keychain key, exactly as today, and the sign-in
    entry `ant::token()`.
  - Both use Anthropic's address, request body and answer reading: the `Kind::Anthropic` arms
    match both kinds.
  - `headers()` sends `x-api-key` for a key and `Authorization: Bearer` for a token, never
    both. It adds `anthropic-beta: oauth-2025-04-20` on every token call: `/v1/models` may need it, and
    `/v1/messages` accepts it.
  - On a 401 with a token, the token is dropped, fetched once more and the call tried once
    more.
  - The account label is "Signed in with ant".
- **`lib.rs`:**
  - `account`, `sign_in` and `rewrite` send the sign-in entry to `api` and `ant`.
  - The model check in `rewrite` treats it as an API AI, though its door is `App`.
  - `forget` leaves it alone, as it does every app.
  - The handover test in `api.rs` covers it.
- **Unit tests:**
  - ids round-trip, with the new id included;
  - token shape: a single line, no spaces, size limit;
  - headers: Bearer or `x-api-key`, never both;
  - the oauth header on `/models` only;
  - the key entry never runs `ant`, and the sign-in entry never reads the Keychain;
  - one retry on a 401, never two;
  - the error mapping.
- **`live_probe`:** learns `WHEELAI_LIVE=anthropic-signin`. It stays `#[ignore]` and runs only
  when asked, because it is billed.

### 2. The app (`feat(app): add Anthropic sign-in`)

- `ai_page.rs`:
  - the new row and its icon;
  - "Signed in with ant" when it's ready;
  - the shared-sign-in line;
  - the add list built from `Kind::offered()`.
- `install.rs`: the sign-in entry's setup (installer and Homebrew, unsigned-build lead, docs
  link `https://platform.claude.com/docs/en/cli-sdks-libraries/cli/quickstart`).
- `status.rs`: **Open AI settings** for "Sign in to Anthropic".
- `native_tests.rs`:
  - adding with `ant` missing opens setup;
  - both entries can sit on the list, and a signed-out sign-in hands over to the key;
  - removing the sign-in entry leaves the key entry and its key alone;
  - Windows doesn't offer the sign-in entry.
- Previews: an `anthropic-signin` scene for the row and setup, rendered in light and dark.

### 3. Docs (`docs: describe the Anthropic sign-in`)

- `docs/architecture/README.md`, Providers:
  - **Anthropic sign-in** under Apps: how `ant` is found, what's checked, the cleared
    environment, the token kept in memory only, and that WheelAI never signs out;
  - the APIs bullet on Bearer versus key;
  - the "no more AIs planned" line updated for this addition;
  - "Looked at, not added" keeps Claude Code, which is a different question (a Claude plan, not
    the Console).
- README: a row for Anthropic sign-in in the AI table. The Anthropic row stays.
- CONTRIBUTING, Adding an AI: an app entry can reuse an API AI's request.
- `docs/testing/README.md`: the live check, including signing out in Terminal while WheelAI is
  running.

### 4. Check and install

- Run the four checks from AGENTS.md, plus clippy for `x86_64-pc-windows-msvc`.
- Install the dev build with `scripts/install-macos.sh`.
- Live check with your Console account, after you say yes, since it bills:
  1. install `ant`;
  2. add Anthropic sign-in and sign in from WheelAI;
  3. run one action;
  4. add the Anthropic key entry below it;
  5. sign out in Terminal and confirm the action passes to the key entry;
  6. remove the sign-in entry and confirm `ant` is still signed in.

## Decided

1. **Name:** "Anthropic sign-in".
2. **Windows:** the entry isn't offered there yet, as in decision 6.
3. **Terms.** Anthropic documents this exact route for "another HTTP client", but describes the
   sign-in as meant for "local development and scripting on your own machine". WheelAI runs on
   the person's own machine, for their own requests, billed to their own Console organization,
   so it is built on that reading. It isn't stated for apps people download, so this stays
   worth confirming with Anthropic before a public release.

## Not in this plan

- Any change to the existing Anthropic key entry beyond the words "with an API key" in its note.
- Choosing an `ant` profile or workspace inside WheelAI (it uses the active one).
- Claude Code and Claude plans. They're unchanged and still listed under "Looked at, not added".
- Changing which Claude model is the default. The cheapest is still offered first, as for every
  AI. The models come from Anthropic's live list, so new ones appear without a release.
