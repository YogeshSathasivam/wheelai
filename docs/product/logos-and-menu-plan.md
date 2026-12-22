# Logos and menu bar plan

Status: waiting for review. Nothing in the app has changed yet.

Goal: act on three pieces of user feedback without changing anything else.

1. Show each AI's real logo, in its own colours.
2. Clicking the menu bar or system tray icon opens the options menu, not the main window. The menu
   gains **Check for Updates…** and **Restart WheelAI**.
3. A setting hides that icon while WheelAI keeps running.

## 1. Real logos

### Today

The AI page and the Usage page's AIs list share one function, `ai_page::glyph_for`. It returns
one-colour line icons, and ten of the fifteen AIs get a stand-in: a key, a cloud or a terminal.

### The change

A new `logos.rs` holds the logos, and `glyph_for` returns them. They show in all three places an AI
is listed: **Your AIs**, **Add an AI**, and **Usage ▸ AIs**.

| AI | Logo | Colour |
| --- | --- | --- |
| Codex | Codex | Blue to violet, without its white tile |
| GitHub Copilot | GitHub Copilot | One colour: dark in light mode, white in dark mode |
| Google Antigravity | Antigravity | Multicolour |
| OpenRouter | OpenRouter | Its purple in light mode, its lime in dark mode |
| Groq | Groq | Orange-red |
| Google Gemini | Gemini | Multicolour |
| OpenAI | OpenAI | One colour, as Copilot |
| Anthropic, Anthropic sign-in | Claude | Coral |
| Mistral | Mistral | Yellow to red |
| DeepSeek | DeepSeek | Blue |
| xAI Grok | Grok | One colour, as Copilot |
| Azure OpenAI | Azure | Blue |
| Cloudflare Workers AI | Cloudflare | Orange |
| Other (OpenAI-compatible) | None: it can be any service | Keeps the plain cloud |

- **OpenAI, GitHub Copilot and Grok stay black or white.** Those are their real logos. Colouring
  them would make them less real.
- **Size** goes from 18 to 20 points on the AI page, so the detailed logos read well.
- **On the Usage page** the logos lose the teal circle behind them, which would clash.
- **Source:** [Lobe Icons](https://github.com/lobehub/lobe-icons) 1.107.0 (MIT), except
  OpenRouter's, which come from [its brand page](https://openrouter.ai/brand). They're copied into
  the source as the Phosphor icons are: no new dependency and nothing downloaded at run time.
- **Tried already:** a throwaway copy of the app drew all of them correctly, in light and dark.
- **To confirm while building:** Groq's exact colour. Its brand page returned "not found".

### What stays as it is

- Icons for actions, pages and buttons. They aren't brands, and one colour keeps the wheel calm.
- App icons under **Never use in** and **Usage ▸ Where you use it**. They're already real.
- The menu bar icon. macOS and Windows tint it to suit the bar.

### Logo permission

The logos belong to their companies, and Lobe Icons' licence doesn't cover trademarks. Read on
22 December 2026:

| Company | What its page says |
| --- | --- |
| GitHub | A permitted logo may show an integration |
| Mistral | Partners are welcome to use the brand with care |
| OpenRouter | Don't stretch or recolour; says nothing about listings like this |
| OpenAI, Google, Anthropic, Cloudflare | Ask for permission or approval first |
| Microsoft | Azure icons are for diagrams, training and documentation |
| Groq, xAI | Page couldn't be read |
| DeepSeek | No rules found |

Many apps show these logos to name a service, but that isn't permission, and this isn't legal
advice. The plan is to use them only beside the AI's name, unaltered, and to add a line to the
README and the About page saying the logos belong to their owners and WheelAI isn't affiliated with
them. Each logo is one entry, so any of them can go back to a plain icon if a company objects.

## 2. The menu opens on click

### Today

A click opens the main window. Only a right-click opens the menu.

### The change

Either click opens the same menu, on macOS and Windows. Rune supports this directly
(`TraySpec::menu_on_primary_click`).

| Item | What it does |
| --- | --- |
| **Restart to Update to 1.2.3** | Only when an update is ready |
| **Open WheelAI** | Opens the main window |
| **Keyboard Shortcuts…** | As now |
| **Pause WheelAI** or **Resume WheelAI** | Says which one it will do. Today it always reads "Pause or Resume" |
| **Check for Updates…** | New |
| **Restart WheelAI** | New |
| **Quit WheelAI** | As now |

**Check for Updates…**

- Runs the same check as **Settings ▸ Updates ▸ Check now**, which also installs what it finds.
- The answer shows in Orbit's small message, not in the main window: "WheelAI is up to date", why
  the check failed, or "WheelAI 1.2.3 is ready" with a **Restart** button.
- While it runs, the item reads **Checking for Updates…** and can't be clicked.
- If an action is running when the answer arrives, the message is skipped so it never covers a
  result. The menu still shows an update that's ready.
- A development build says that it doesn't update itself.

**Restart WheelAI**

- Stops any running action as Quit does, then opens WheelAI again.
- `State::restart` works today only for an update on Windows, or for an installed app on macOS. The
  other cases will use Rune's own `relaunch`.
- When an update is ready, **Restart to Update** replaces both new items, since it does the same job.

The menu code moves from `main.rs` to a new `tray.rs`. `main.rs` is 772 lines, over the 750 target,
and this brings it back under.

## 3. Hide the icon

### The change

A switch in **Settings ▸ General**, on by default:

- macOS: **Show in menu bar**. "When off, WheelAI keeps running. Open it from Applications to get
  back here."
- Windows: **Show in system tray**. "When off, WheelAI keeps running. Open it from the Start menu to
  get back here."

It takes effect at once. Shortcuts, the wheel and the floating button keep working. Pause is in the
sidebar and Quit is in Settings, so nothing depends on the icon.

### Never getting locked out

With no icon, opening WheelAI again is the only way back, so it has to work every time.

| Situation | What happens |
| --- | --- |
| WheelAI is running and you open it again | The window opens. Windows does this already. On macOS it needs adding: Rune skips it for menu bar apps |
| WheelAI isn't running and you open it | The window opens, since there'd be no other sign that it started |
| WheelAI starts at login | It stays hidden |
| WheelAI can't tell how it was started | The window opens. An extra window is better than none |
| **Reset all settings** | The icon comes back |
| The icon can't be put back | The switch stays off and a message says so |

Telling a login start from a normal one:

- **macOS** marks the launch event of a login item (`keyAELaunchedAsLogInItem`). `wheelai-platform`
  reads it once at launch. I found this in a developer answer, not in Apple's current pages, so it
  must be checked with a real log out and in.
- **Windows** gets a `--login` argument in its startup entry, written when the switch is turned off.

The preference is left out of the file while it's on, like the other recent ones. If you turn it
off, an older WheelAI can't read that settings file. It leaves the file untouched and says that
settings are unavailable.

## Order of work

| Step | Commit |
| --- | --- |
| 1 | `feat(app): show each AI's real logo` |
| 2 | `refactor(app): move the menu bar code to its own file` |
| 3 | `feat(app): open the menu on click, with update and restart` |
| 4 | `feat(app): let people hide the menu bar icon` |
| 5 | `docs: describe the logos and the menu bar options` |

Work stays on `feat/usage-and-prompts`. After step 1 and after step 4 the dev build is installed
for you to try. Nothing is pushed.

## Checks

- **Tests:** every AI has a logo; the menu's items for ready, paused, checking and update-ready; the
  preference loads, saves and resets; when the window opens at launch.
- **All four project checks,** plus the Windows code check from this Mac.
- **Pictures** of the AI, Usage and Settings pages in light and dark.
- **On this Mac:** both clicks, each menu item, hiding and showing the icon, opening WheelAI again
  while hidden, and memory, which should stay at its new level.

Two things need you: one log out and in with the icon hidden, and a try on a Windows 11 PC. A real
update check needs a release build, since development builds don't update themselves.

## Decision for you

Use every logo as listed, given what the companies' pages say? I recommend yes, with the ownership
line. The other choice is to keep plain icons for the ones that ask for permission first (Codex,
OpenAI, Google, Anthropic, Cloudflare and Azure), which leaves most of the list without real logos.
