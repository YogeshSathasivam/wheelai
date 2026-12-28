<p align="center">
  <img src="assets/wheelai.svg" width="88" alt="Orbit, the WheelAI logo">
</p>

<h1 align="center">WheelAI</h1>

<p align="center">
  <strong>Your AI, one action away.</strong><br>
  Select text in any app, pick an action, and WheelAI rewrites it in place. Undo if you change your mind.<br>
  <a href="https://wheelai.yogeshdesign.com/"><strong>wheelai.yogeshdesign.com</strong></a><br>
  <sub>Written with ❤️ by <a href="https://yogeshdesign.com/">Yogesh</a></sub>
</p>

<p align="center">
  <a href="https://github.com/YogeshSathasivam/wheelai/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/YogeshSathasivam/wheelai?label=release"></a>
  <a href="https://github.com/YogeshSathasivam/wheelai/actions/workflows/release.yml"><img alt="Release" src="https://github.com/YogeshSathasivam/wheelai/actions/workflows/release.yml/badge.svg"></a>
  <a href="LICENSE"><img alt="MIT License" src="https://img.shields.io/github/license/YogeshSathasivam/wheelai"></a>
  <img alt="macOS 13+" src="https://img.shields.io/badge/macOS-13%2B-black">
  <img alt="Windows 11" src="https://img.shields.io/badge/Windows-11-0078D4">
</p>

WheelAI is a free, open-source menu-bar app. Draft a message in Teams, Slack, Mail, a browser or a
document, select it, and run an action without copying, switching apps or typing a prompt. It uses
the AI you already have: your paid **ChatGPT** plan, **Codex**, your **GitHub Copilot** plan
(Copilot Free included), **Google Antigravity**, a free **OpenRouter** account, your **Claude Console** sign-in through
Anthropic's `ant` CLI on a Mac, or your own key for **Groq**, **Google Gemini**, **OpenAI**,
**Anthropic**, **Mistral**, **DeepSeek**, **xAI Grok**, **Azure OpenAI**, **Cloudflare Workers
AI** or any OpenAI-compatible service. There is no WheelAI account, server or
subscription.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/wheel-dark.png">
    <img src="docs/images/wheel-light.png" width="380" alt="The action wheel with Orbit's face in the middle. Shorten is picked, and a label reads: Cut it down, keep the meaning.">
  </picture>
</p>

## Features

- **Action wheel.** Press <kbd>⌃ Control</kbd> <kbd>Space</kbd> to open the wheel at the pointer.
  It holds one to seven actions you choose (Rephrase, Shorten, Fix grammar, Professional,
  Friendly, Expand and Translate to start), then **Add**, which creates a new action, and
  **Search**, which lists every action. Every place has a number.
- **Quick rephrase.** Double-tap <kbd>Right ⇧ Shift</kbd> to rephrase the selection straight away.
- **In-place replacement with Undo.** The result replaces your selection. WheelAI checks that the
  text it replaces is still the text you selected, and Undo puts the original back.
- **Keeps your formatting.** Lists, bold, links, mentions and blank lines stay as they were in
  Teams, Word, browsers and other apps with formatted text.
- **Your own actions.** Create an action with its own instruction and icon, put it on the wheel
  and give any action its own shortcut.
- **Your own prompts.** Rewrite the prompt behind any built-in action, such as Rephrase or
  Friendly, and restore the default whenever you like. WheelAI's safety rules and its checks on
  every answer stay the same.
- **Translate.** Pick a language each time or always use one.
- **Works where you write.** Native text fields, browsers and apps built on Chromium, such as
  Teams, Slack and Claude.
- **Choose your AIs and models.** List the AIs you have in the order to try them (drag a row by its
  handle, or use the arrow keys), each with its cheapest model unless you
  pick another. When the first is
  offline, signed out, busy or out of usage, the next one runs the action. **Use free options
  first**, on unless you switch it off, tries plans and free AIs before paid ones.
- **Insights.** See the time WheelAI saved you, how many actions ran and words it rewrote, your
  streak, which actions and AIs you use most and how you start them, what kind of text you
  rewrite (AI prompts, messages, emails, documents, code) and which apps you use it in, over 7
  days, 30 days or all time. Counted on this computer only: switch it off or clear it on the page.
- **History.** Open WheelAI and copy something it wrote earlier, with its formatting. Results are
  kept for 30 days on this computer only; turn it off and they're deleted.
- **Light on your computer.** With its window closed, WheelAI does next to nothing until you use it.
- **Automatic updates.** New releases install themselves, and WheelAI restarts while you're away.

## Install

Paste this into Terminal:

```bash
curl -fsSL https://raw.githubusercontent.com/YogeshSathasivam/wheelai/main/scripts/install.sh | bash
```

It downloads the [latest release](https://github.com/YogeshSathasivam/wheelai/releases/latest),
checks its checksum and signature, installs **WheelAI** into Applications and opens it. Run it
again any time to reinstall. WheelAI runs on macOS 13 or later, on Apple silicon and Intel.

Then:

1. On the **Home** page, click **Allow…** next to Accessibility and turn WheelAI on. WheelAI
   needs it to read and replace the text you select.
2. Connect an AI. WheelAI checks this computer once for AI CLIs you're already signed in to and
   adds the ones that are free or on your plan. If there are none, **Start free with OpenRouter** gets
   you going, or add another on the **AI** page. Any one of these works:
   - **No plan, nothing to install:** sign in to [OpenRouter](https://openrouter.ai) with a free
     account and use its free models (about 50 uses a day). WheelAI never uses its
     paid ones, and reads which are free again every day.
   - **Your paid ChatGPT plan, nothing to install:** add **ChatGPT (Plans)** and sign in with
     your browser. ChatGPT Free can't be used this way.
   - **A plan, through its CLI:** the [OpenAI Codex CLI](https://github.com/openai/codex)
     (`codex`, with a ChatGPT plan), the
     [GitHub Copilot CLI](https://github.com/github/copilot-cli) (`copilot`, Copilot Free and its
     monthly limit included) or the
     [Google Antigravity CLI](https://antigravity.google/docs/cli) (`agy`, with a Google account
     and its free weekly limit).
   - **Your Claude Console sign-in (Mac):** add **Anthropic sign-in** and sign in through
     Anthropic's [`ant` CLI](https://platform.claude.com/docs/en/cli-sdks-libraries/cli/quickstart).
     No key to paste; Claude is billed per use to your Console organization, apart from Claude
     plans. The sign-in is the one `ant` shares with Anthropic's other tools on your Mac.
   - **Your own key:** paste a key from [Groq](https://console.groq.com/keys) or
     [Google AI Studio](https://aistudio.google.com/apikey), which both have a free daily limit, or
     from the [OpenAI API](https://platform.openai.com/api-keys) (a ChatGPT plan doesn't work here),
     [Anthropic](https://platform.claude.com/settings/keys),
     [Mistral](https://console.mistral.ai/api-keys) (needs a paid Mistral plan),
     [DeepSeek](https://platform.deepseek.com/api_keys) or
     [xAI](https://console.x.ai/team/default/api-keys), which charge per use.
   - **Your own service:** [Azure OpenAI](https://ai.azure.com) (its endpoint, a deployment name
     and a key), [Cloudflare Workers AI](https://dash.cloudflare.com/profile/api-tokens) (your
     account ID and an API token for Workers AI; free up to a daily limit, after which free
     accounts stop and paid ones are charged), or **Other**: any service that speaks the OpenAI
     API, at an `https://` address you give.

<details>
<summary>Install by hand instead</summary>

Download **WheelAI-*version*-macos.dmg** from the
[latest release](https://github.com/YogeshSathasivam/wheelai/releases/latest), open it and drag
**WheelAI** onto **Applications**. (A `.zip` of the same app is there too.) WheelAI isn't
notarized by Apple, so before opening it the first time, clear the download flag macOS puts on it:

```bash
xattr -cr /Applications/WheelAI.app
```

Or open it, click **Done**, and choose **Open Anyway** in **System Settings ▸ Privacy &
Security**. Either way you do it once; updates install without it.

</details>

WheelAI lives in the menu bar. While its window is open it also shows in the Dock; close it
with ⌘W whenever you like and the shortcuts keep working. ⌘Q quits WheelAI.

Click the icon for its menu: open the window, pause, check for updates, restart or quit. To hide
the icon, turn off **Settings ▸ General ▸ Show in menu bar** (**Show in system tray** on Windows).
WheelAI and its shortcuts keep running; open WheelAI again to bring the window back.

### Windows

Paste this into PowerShell:

```powershell
irm https://raw.githubusercontent.com/YogeshSathasivam/wheelai/main/scripts/install.ps1 | iex
```

Or download **WheelAI-*version*-windows-x64-setup.exe** (`-arm64-setup.exe` on Arm) from the
[latest release](https://github.com/YogeshSathasivam/wheelai/releases/latest) and run it. Either
way WheelAI installs for you alone, with no administrator rights, and opens. It needs Windows 11,
x64 or Arm. Until releases are code-signed, Windows may warn that it doesn't recognize the app:
choose **More info ▸ Run anyway**. Remove it in **Settings ▸ Apps ▸ Installed apps**.

It works as on the Mac, with Windows keys: <kbd>Ctrl</kbd> <kbd>Space</kbd> opens the wheel,
double-tap <kbd>Right Shift</kbd> to rephrase, and WheelAI lives in the taskbar corner. No
permission is needed, but WheelAI can't edit apps running as administrator, or terminals. Install
Codex with `winget install OpenAI.Codex` (Codex needs Windows 11 24H2 or later), Copilot with
`winget install GitHub.Copilot`, or Antigravity with Google's installer
(`irm https://antigravity.google/cli/install.ps1 | iex`); copies installed with npm aren't signed
by their makers and are refused. ChatGPT, OpenRouter and the key-based AIs need nothing installed.
The Anthropic sign-in is for the Mac only; on Windows, use an Anthropic key.
[Windows compatibility](docs/windows/compatibility.md) lists what has been tested and what hasn't.

## Use

| Do this | To |
| --- | --- |
| Select text, press <kbd>⌃</kbd> <kbd>Space</kbd> | Open the action wheel at the pointer |
| Select text, double-tap <kbd>Right ⇧</kbd> | Rephrase right away |
| On the wheel: arrows or <kbd>Tab</kbd>, <kbd>1</kbd>–<kbd>9</kbd>, <kbd>Return</kbd> | Go round the wheel (→ and ↓ clockwise, ← and ↑ back, past the last place to the first), run a place by its number, run the picked one |
| On the wheel: type a letter | Search every action by name, starting with that letter |
| Click **Undo** in Orbit's bubble | Put the original text back while the button counts down. The bubble sits at the bottom centre of the screen your mouse is on, unless you move it, and says what changed, like "8 words shorter" or "3 fixes" |
| **Shortcuts** page | Change or add shortcuts, including one per action, and turn on the floating button |
| **Actions** page | **Your wheel**: drag the wheel's actions into order by their handles (or use ↑ and ↓ on a handle) and remove them; point at one to see its place on the wheel. **Library**: actions off the wheel show an outlined icon and **Add to wheel**, which adds them in one step; **Create action** makes your own, each with its own icon. **Options**: show the wheel as a list and pick a translation language |
| **History** page | Find a result and **Copy** it again, with its lists, bold and links. Click one to read it all; search looks through the words, actions and apps. **Not placed** marks a result the app didn't take. Keep results for 1, 7 or 30 days (200 at most), delete one, clear them all, or turn History off, which warns you and then deletes everything |
| **Insights** page | See what WheelAI did for you. Time saved is an estimate: each result you keep counts your old way (copying text into an AI chat and back, 30 s unless you change it on the page) minus the time you spent choosing; the AI's wait, undone results, failures and Try it count nothing |
| **Actions ▸ Library**, the pen on a row | Rewrite that action's prompt. <kbd>⌘ Return</kbd> (<kbd>Ctrl</kbd> <kbd>Enter</kbd> on Windows) saves; **Restore default** puts the original back. Translate's prompt keeps `{language}` where the language goes |
| **Settings ▸ General ▸ Orbit's animation** | Choose how much Orbit moves: **Lively**, **Calm** (a gentle nod) or **Minimal** (holds still, and pages appear without sliding). Picking one shows it off on the sidebar's Orbit |
| Drag Orbit's bubble, or **Settings ▸ General ▸ Orbit's bubble** | Move the bubble to the **Bottom** or **Top** of the screen. While you drag, outlines show both places; let go and it settles in the nearest and stays there from then on |
| **Settings ▸ General ▸ Open at login** | On once you finish setting up, so WheelAI is ready when you log in. Switch it off here |
| **Settings ▸ Never use in** | Keep WheelAI out of apps: **Choose apps…** to search your installed apps, each shown with its icon, and tick the ones to skip |

The first time it opens, Home walks you through setup one step at a time: allow Accessibility,
connect an AI, see WheelAI test that it answers, and try a first rewrite. For the second step
WheelAI looks once for Codex, Copilot, Antigravity, `ant`, and keys and sign-ins it saved before; it
reads no other files or apps. Those ready to use go on your list, free ones first. Otherwise **Start free
with OpenRouter** opens its sign-in in your browser: a free account is all it needs. **Sign in with
ChatGPT** uses a plan you already pay for. **I already have an AI** opens the AI page. WheelAI needs
an AI to work, so setup can't be skipped until one has answered; after that, **Skip** leaves out the
first rewrite. Close the window and it keeps your place. **Settings ▸ Set up again** goes through it
once more and changes nothing.
Updating WheelAI keeps your AIs, their order and their models, and never looks again; Reset does.

If Codex, Copilot, Antigravity or `ant` isn't installed, the AI page shows the install
command to copy and picks the CLI up as soon as it's there. Under
**Add an AI**, those with free limits come first, then the ones on a plan, then those that charge
per use. Each says its limits or cost and what it needs, and some warn that their maker may use or
store your text. Point at one to see which company gets the text. Search by name, company or "free",
and **Check this computer** looks for installed AIs again. You can remove any
AI, even the last one. Codex and OpenRouter show how much is left and of which limit, as in
"46% of daily limit left"; Codex shows whichever of its limits is closer to used up. OpenAI doesn't
tell WheelAI how much of ChatGPT is left, so **⋯ ▸ See usage on its website** opens its page.
ChatGPT and Codex on the same account use the same plan, so one may not help when the other runs
out. An AI that is out of uses says when it's back, and the one running actions in its place reads
**Standing in**.

After that, Home greets you and shows a new tip each time you open it.

The menu-bar icon shows what WheelAI is doing: a wedge hops round while it works, a check
appears when the text is replaced, and Orbit's eyes close while it's paused.

If the shortcut can't open the wheel, a short message in Orbit's bubble says why, and any key closes it without
touching your text. In VS Code, set **Editor: Accessibility Support** to **on** in Settings so
WheelAI can read your selection; WheelAI tells you when it's off.

## Updates

Release builds check GitHub every few hours, download a new version, verify it and install it
over the old one. WheelAI then restarts by itself once you've stepped away: its window is closed,
nothing is running or half typed, and the keyboard and mouse have been still for two minutes. It
comes back as it was, still paused if you paused it, and Home says which version you're on. To
start the new version sooner, choose **Restart to Update** in the menu-bar menu (the taskbar corner
on Windows) or on the Home page. Turn all this off in **Settings ▸ Updates**. Check by hand
there, or with **Check for Updates…** in the menu: both show the download's progress. **Hide** puts
the menu's progress away while the download carries on, and clicking the menu item brings it back.

Updates replace only the app: your preferences, edited prompts, insights and history are kept.

If macOS asks for Accessibility again after an update, WheelAI opens with the steps on Home:
remove the old WheelAI from the Accessibility list, then click **Allow…** and switch it on.

## Privacy

- WheelAI reads text only when you run an action, and sends only that text and the action's
  instruction to the AI running it.
- For formatted text it uses the app's own Copy and Paste, then puts your clipboard back. The AI
  sees the words and simple tags such as "list" and "bold"; link addresses stay on your computer.
- **History** keeps the results WheelAI writes for 30 days, on your computer only, with the action,
  the app and the time. It never keeps the text you selected, and an undone result is removed. The
  file, `history.json`, isn't encrypted: like your documents, any program running under your
  account can read it, and backups include it. Turn History off on its page to delete it and keep
  nothing. Deleting can't reach copies in old backups. Uninstalling on Windows deletes it; on a
  Mac, turn History off before you move WheelAI to the Trash.
- It does no clipboard monitoring, keystroke logging or analytics. The Insights page counts actions and AIs on this computer only, as ids and numbers per
  day (`usage.json` beside the preferences), with the name and ID of each app you used WheelAI in.
  The kind of text comes from the app, never from reading the text. Insights never keeps your text, the
  AI's answers, what you type, window titles, web addresses or the time of day. Switch off
  **Count which apps** to keep app names out (and forget those already counted), or switch
  counting off or clear it on that page.
- Every AI runs without tools, web search or access to your files.
- OpenRouter can't run up a bill through WheelAI: only models it gives away are used, each request
  says it may cost nothing, and the key WheelAI asks for is limited to one cent.
- Keys, the OpenRouter sign-in and the addresses you give for Azure, Cloudflare or Other are kept
  in the macOS Keychain or Windows Credential Manager, sent only to their own AI, and deleted when
  you remove that AI or reset WheelAI. That deletes them from your computer; to cancel a key for
  good, delete it on the AI's website too (**⋯ ▸ Manage keys on its website**).
- Your ChatGPT sign-in is kept in the same place. It lets WheelAI use your plan; your name and email
  aren't kept. Removing ChatGPT deletes it and ends it at OpenAI.
- The **⋯** beside an AI tests the connection with a sentence of WheelAI's own, signs in again or
  changes the key. The old key stays until the new one works.
- For the Anthropic sign-in, WheelAI asks `ant` for a short-lived token, holds it in memory only
  and sends it only to Anthropic. `ant` keeps the sign-in itself.
- Password fields are never read.
- Update checks ask GitHub for the latest release; nothing about you or your text is sent.

## Build from source

You need macOS 13 or later, the Xcode Command Line Tools and [rustup](https://rustup.rs). The
Rust version is pinned in `rust-toolchain.toml`.

```bash
git clone https://github.com/YogeshSathasivam/wheelai.git
cd wheelai
cargo run -p wheelai
```

To install your build as `~/Applications/WheelAI.app`:

```bash
scripts/install-macos.sh
```

Source builds are development builds: they don't update themselves. Each new build has a new
signature, so macOS asks for Accessibility again after you reinstall. Remove WheelAI from the
Accessibility list and click **Allow…** again.

### Windows

You need Windows 11, the Visual Studio Build Tools with the C++ workload and
[rustup](https://rustup.rs):

```powershell
git clone https://github.com/YogeshSathasivam/wheelai.git
cd wheelai
cargo run -p wheelai
```

As on the Mac, source builds don't update themselves.

## Project layout

| Path | What's there |
| --- | --- |
| `crates/wheelai` | The app: window, wheel, shortcuts, tray and updater ([Rune](https://github.com/anomalyco/rune) UI) |
| `crates/wheelai-core` | Preferences, actions, usage counts and the edit transaction with verified Undo |
| `crates/wheelai-platform` | Reading and replacing selected text (macOS Accessibility, Windows UI Automation) |
| `crates/wheelai-ai` | The AIs: the ChatGPT sign-in, the Codex, Copilot and Antigravity CLIs, the Anthropic sign-in through `ant`, OpenRouter and the key-based APIs, isolated from tools and your files |
| `docs/` | Start at the [index](docs/README.md): [architecture](docs/architecture/README.md), [testing](docs/testing/README.md), [releases](docs/release/README.md), Windows and the plans behind each feature |
| `scripts/` | Installers, packaging, icons and release helpers |

## Contributing

Bug reports, ideas and pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) first.
Every merge to `main` ships as a release, so commit messages decide the version number.

Please report security issues privately, as [SECURITY.md](SECURITY.md) describes.

## License

[MIT](LICENSE). WheelAI is built with [Rune](https://github.com/anomalyco/rune), and its icons
are [Phosphor Icons](https://phosphoricons.com) (MIT). The AIs' logos come from
[Lobe Icons](https://github.com/lobehub/lobe-icons) (MIT) and
[OpenRouter](https://openrouter.ai/brand). They belong to their owners and only show which service
you're using. WheelAI isn't affiliated with OpenAI, GitHub, OpenRouter, Groq, Google, Anthropic,
Mistral, DeepSeek, xAI, Microsoft or Cloudflare.

<p align="center">Written with ❤️ by <a href="https://yogeshdesign.com/">Yogesh</a> · <a href="https://wheelai.yogeshdesign.com/">wheelai.yogeshdesign.com</a></p>
