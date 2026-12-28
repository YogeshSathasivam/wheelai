# Plan: WheelAI for everyone

**More AI apps, your own keys, and free ways in, on Mac and Windows**

*Version 2, written 20 December 2026. Status: **finished.** Phases 0–3 are built on the
`feat/ai-providers` branch; Phase 4 was dropped and no more AIs are planned (owner's decision,
20 December 2026). Windows is tested by hand; the Mac compiles but isn't tested by hand yet.
See "Progress" in section 11 for what was built and what was left out. Every fact about a
provider was checked against that provider's own, current documentation on this date; links are
at the end.*

> **Since then:** the [Anthropic sign-in](claude-sign-in-plan.md) was added on 22 December 2026,
> and [ChatGPT's own sign-in](../architecture/README.md#providers) on 28 December 2026, which makes
> 16 AIs on a Mac and 15 on Windows. For how each one works today, see
> [the architecture](../architecture/README.md#providers).

> **Where it ended up.** This plan finished with 14 AIs:
> - **AI apps:** Codex, Copilot (Copilot Free included) and Google Antigravity.
> - **Sign-in:** OpenRouter.
> - **Keys:** Groq, Gemini, OpenAI, Anthropic, Mistral, DeepSeek, xAI, Azure OpenAI,
>   Cloudflare Workers AI and Other (OpenAI-compatible).
>
> Claude Code, Kiro, the watch-list apps and the cage were looked at and **not added**. The
> sections below are the original plan, kept for the reasoning; where they say "Phase 2" for
> those, read "not added".

This plan is written in plain words. A glossary is at the end, and a technical appendix for
whoever builds it is in section 18.

---

## 0. The short version

- **Keep the AI apps we support today** (OpenAI Codex and GitHub Copilot) **and add more**:
  Claude Code, Google Antigravity, Amazon's Kiro and others, each one as soon as it passes
  WheelAI's safety checks.
- **Add "bring your own key"** for about ten providers: OpenAI, Claude, Gemini, OpenRouter, Groq
  and more, plus a "Sign in with OpenRouter" button so nobody has to paste a key.
- **Make WheelAI usable for free by anyone**, with or without an AI subscription. The plan finds
  **eight free routes**: free plans of AI apps, free sign-in models and free API keys. A
  **"Free mix"** setting chains several of them, so when one runs out for the day the next one
  takes over. Every route runs in the cloud, so WheelAI stays light on your computer.
- **Everything works the same on Mac and Windows**, except where the operating system itself
  differs (noted in section 10).
- **WheelAI stays free, has no server and never sees your text on the way.**

The decisions I asked you for, all now answered, are in section 13.

## 1. What users told us

1. **"I don't have Codex or Copilot installed."** Today WheelAI only works with one of those two
   command-line apps, so most people can't use it at all.
2. **"Give us more AIs."** People want Claude, Gemini and the other big names.
3. **"Let me use my own key" (BYOK).** People with a developer account want to paste a key and go.
4. **"I don't pay for any AI. Can I still use it?"** WheelAI itself is free, but today it's only
   useful to people who already pay for ChatGPT or Copilot, or who happen to have Copilot's free
   plan and know how to install a command-line app.

## 2. Where we are today

| | Today |
|---|---|
| AIs supported | 2: OpenAI Codex and GitHub Copilot |
| How WheelAI talks to them | Runs their command-line app on your computer, with every tool switched off |
| What you must install | That command-line app, from its maker |
| Keys or passwords | WheelAI never sees any; you sign in with the maker's own app |
| Backup AI | "The other one": if Codex fails, try Copilot, and the other way round |
| Platforms | Same on Mac and Windows |

**Why it's built this way.** Codex and Copilot are *coding agents*: they can read files and run
programs. WheelAI switches all of that off, checks that the app really comes from its maker
(its digital signature), and runs it in a throwaway folder. The product requirements also say
WheelAI should **never handle anyone's keys** (PRD §3 and §9.1). Allowing keys is therefore a
change of direction; section 8 explains why it's safe and the rules that keep it so.

**Two things I found while researching, worth fixing first:**

- **Copilot's free plan already works with Copilot's command-line app**, but only with its "Auto"
  model choice. WheelAI currently hides "Auto", so a Copilot Free user sees "No Copilot models
  available". A small fix makes WheelAI free for every GitHub user today.
- **Codex on ChatGPT's free plan:** OpenAI's help pages disagree about whether the free plan
  includes Codex's command-line app. We'll test it with a real free account and say so plainly.

## 3. Three doors to an AI

Every way of using WheelAI fits one of three "doors". The **Add an AI** screen shows them in plain
words, and WheelAI finds what's already on the computer by itself.

| Door | For people who… | Cost | Where your text goes | Setup |
|---|---|---|---|---|
| **1. An AI app you have** (command-line apps) | already use Codex, Copilot or Antigravity | Your existing plan; several have free plans | That maker's cloud | Install the maker's app once, sign in |
| **2. Sign in with an account** | want the easiest start, no key | Free models, or pay per use | OpenRouter, then the model's maker | One button |
| **3. Your own key** (BYOK) | have, or will make, a developer key | Pay per use; some have free daily limits | That provider's cloud | Paste a key |

AI that runs on your own computer is **parked for now** (section 7).

## 4. Free for everyone

This section answers "I don't pay for any AI. Can I still use WheelAI?" **Yes, in several ways.**

### 4.1 Free routes that work

"Free limit" is what the provider gives without paying. Limits change, so WheelAI never promises
"unlimited".

| # | Free route | What you need | Free limit | Privacy | Mac | Windows | When |
|---|---|---|---|---|---|---|---|
| 1 | **Copilot Free** (door 1) | A GitHub account, Copilot's app | A monthly allowance (GitHub doesn't publish the number); "Auto" model only | GitHub's cloud | ✅ | ✅ | **Built** (Phase 0) |
| 2 | **ChatGPT Free with Codex** (door 1) | An OpenAI account, Codex's app | To be confirmed by testing | OpenAI's cloud | ✅ | ✅ | Not tested yet: needs a ChatGPT Free account |
| 3 | **Google Antigravity** (door 1) | A Google account, Antigravity's app | A weekly allowance (Google publishes no number) | Google's cloud. Google may collect what you send to improve its products; its settings can limit this | ✅ | ✅ | **Built** (Phase 2) |
| 4 | **Kiro by Amazon** (door 1) | A free AWS Builder ID, Kiro's app | 50 credits a month | Amazon's cloud | ✅ | ✅ | **Not added** (failed the safety gate) |
| 5 | **OpenRouter free models** (door 2) | Sign in with OpenRouter (free account) | 50 requests a day; 1,000 a day after a one-time $10 top-up | OpenRouter doesn't train on it; the model's maker may keep it under its own terms | ✅ | ✅ | **Built** (Phase 1) |
| 6 | **Groq free key** (door 3) | A free Groq account | About 100 requests a day per model | Groq doesn't train on it | ✅ | ✅ | **Built** (Phase 1) |
| 7 | **Gemini free key** (door 3) | A Google AI Studio key | Daily limits shown in AI Studio; only models Google marks as free (the others need a paid key) | Google may read and use free-tier text to improve its products. Google's terms say the API is for professional or business use | ✅ | ✅ | **Built** (Phase 1), with warnings |
| 8 | **Cloudflare Workers AI** (door 3) | A free Cloudflare account, an account ID and a token | A daily free allowance | Cloudflare doesn't train on it | ✅ | ✅ | **Built** (Phase 3) |

### 4.2 Free routes that **no longer exist** (so we don't promise them)

Many online guides still recommend these. They stopped in 2026:

- **Gemini CLI's free tier** ended on 18 June 2026. Google moved free personal use to
  Antigravity (route 3). Gemini CLI still works for company accounts and paid Gemini keys, but
  people with a paid key are better served by door 3.
- **GitHub Models** was retired on 30 July 2026.
- **Mistral's free API plan** and **Hugging Face's free monthly credits** are gone.
- **Cerebras, NVIDIA and SambaNova** offer trials or "evaluation only" use, not a lasting free
  tier. **Together** needs a purchase first.
- **Claude's free plan** doesn't include Claude Code.

### 4.3 The "Free mix"

One switch on the AI page: **"Use free options first"**. WheelAI then puts the free routes the
user has connected at the top of the backup list, for example *Copilot Free → Groq → OpenRouter free*.
When one runs out for the day, the next takes over automatically, and the row says
"Out for today, back at 05:30".

Rules: each route uses the user's **own** account, once. WheelAI never creates accounts, rotates
keys or hides from a provider's limits; that would break their terms and get users banned.

### 4.4 What we suggest to someone with nothing

The first-run screen asks no technical questions. It checks the computer and suggests, in order:

1. **Already have an AI app (Codex, Copilot, Antigravity)?** It's used automatically.
2. **Otherwise:** "Sign in with OpenRouter (free, 50 rewrites a day)" and, optionally, "Add a
   free Groq key for 100 more". Both take about two minutes.
3. **Have a ChatGPT, Claude or Google plan, or a key?** Shown below as "More ways".

## 5. Door 1: AI apps you already have (keep and grow)

### 5.1 What stays

Codex and Copilot keep working exactly as today, with the same safety. Phase 0 adds the Copilot
Free fix and the Codex Free check from section 2.

### 5.2 The safety gate every AI app must pass

These AI apps are powerful agents that can read files and run programs. WheelAI only uses one
when it can **prove** all of this, by testing, not by asking nicely in the prompt:

1. **It's the real app.** It carries its maker's digital signature (checked on every launch).
   Copies installed through npm or Python packages are refused, as today, because nothing proves
   who made them.
2. **Every tool is off.** No reading or writing files, no running programs, no web browsing, no
   plug-ins (MCP), no "hooks", no skills, no helper agents, no project instruction files.
3. **It runs in an empty throwaway folder** with nothing private nearby.
4. **It talks in a format WheelAI can check** (structured messages), and WheelAI stops it the
   moment it tries to use a tool.
5. **The maker allows it.** Their terms permit an app like WheelAI to run their app with the
   user's own sign-in.
6. **It works on both Mac and Windows**, or the platform it doesn't pass on says so clearly.

### 5.3 Which AI apps, and where each stands

| AI app | Maker | Free plan? | Signed? | Tools fully off? | Terms allow it? | Plan |
|---|---|---|---|---|---|---|
| Codex | OpenAI | To confirm | ✅ | ✅ | ✅ | **Kept** |
| Copilot | GitHub | ✅ Copilot Free | ✅ | ✅ | ✅ | **Kept; "Auto" fixed** |
| **Claude Code** | Anthropic | ❌ (needs Pro or Max) | ✅ Published by Anthropic | Almost: plug-in tools, settings, commands and hooks can all be switched off, except policies a company pushes to its computers | ⚠️ Unclear: Anthropic forbids apps using Claude plans "on behalf of users" but allows users to run the unmodified app themselves | **Not added**; Claude works with an Anthropic key |
| **Google Antigravity** | Google | ✅ Weekly allowance | ✅ Signed by Google LLC (Windows) and Google's Apple team EQHXZ8M8AV (Mac) | ✅ Passed on Windows: a throwaway settings folder denies every tool; the user's hooks, plug-ins and MCP servers stay out; one action per copy | ✅ Its terms allow running the unmodified app headless or as a tool. They forbid turning it into a "raw model proxy"; WheelAI's single rewrite per action is the allowed kind | **Built in Phase 2** (Mac not yet tried on hardware) |
| **Kiro** | Amazon | ✅ 50 credits a month | ⚠️ Not verified | ⚠️ Not yet proven | ⚠️ Not verified | **Not added** |
| Grok Build (now includes Cursor's agent) | xAI / Cursor | ✅ Limited | ⚠️ | ⚠️ | ⚠️ | Not added (Grok works with an xAI key) |
| Mistral Vibe | Mistral | ✅ Limited | ❌ Python package | ⚠️ | ⚠️ | Not added (Mistral works with a key) |
| Qwen Code | Alibaba | ❌ Free sign-in no longer advertised | ⚠️ | ❌ "No tools" setting means "default tools" | ⚠️ | Not added |
| OpenCode, Amp, Factory Droid, Kimi Code | Various | Mostly bring-your-own-AI | ⚠️ | ⚠️ | ⚠️ | Not now |
| Gemini CLI | Google | ❌ Free ended June 2026 (company and paid-key use continue) | ❌ npm only | ⚠️ | — | **Replaced by Antigravity**; paid-key users use door 3 |
| Gemini API CLI (`gemini-api`) | Google | Free key, free-marked models only | ❌ Google publishes checksums, not a signature | n/a (a plain API client) | ⚠️ Experimental | **Not needed**: door 3 does the same job directly |

Antigravity's paid plans, for reference (India prices on its pricing page): Pro ₹1,950 a month,
Ultra from ₹6,500 a month. The free plan's weekly allowance is what matters for WheelAI.

"Watch list" meant re-checking every three months. With Phase 4 dropped, no more AI apps are
being added; Claude, Gemini, Grok, Mistral and Qwen models are all reachable through doors 2
and 3.

### 5.4 Making new AI apps quick to add: one shared engine

Copilot already talks to WheelAI through an open standard called the **Agent Client Protocol
(ACP)**. Antigravity, Kiro, Grok Build, Mistral Vibe, Qwen Code and OpenCode speak it too. Phase 2
turns WheelAI's Copilot code into **one shared ACP engine**. After that, adding an AI app is
mostly a short "recipe": where it's installed, whose signature it must carry, and which switches
turn its tools off. Claude Code and Codex use their own formats and keep their own small engines.

### 5.5 The WheelAI cage (a safety net that unlocks more AI apps)

Most AI apps fail the gate on one point: we can't prove *every* tool is off. The fix is to stop
relying on the app's own switches alone. WheelAI would run each AI app inside **its own locked
room**, enforced by the operating system:

- it can't read your documents, desktop, downloads or other apps' data;
- it can't start other programs;
- it can only reach the internet and its own sign-in.

Mac has this built in (the same mechanism Codex and Claude Code use for their own sandboxes).
Windows has "AppContainer" and restricted processes. If a trial shows it works reliably on both
systems, the cage plus the app's own switches plus WheelAI stopping any tool attempt gives three
layers of protection, and Antigravity, Kiro and others can pass. **This trial starts in Phase 1,
alongside other work**, because it decides how fast door 1 can grow.

### 5.6 What we won't do

- Let users point WheelAI at any program they like. Every AI app is reviewed and tested first.
- Accept unsigned, npm or Python copies of AI apps.
- Use an AI app's sign-in outside its app (taking its tokens), or use it as a free pipe to a
  model. Its terms forbid that, and it would put users' accounts at risk.

## 6. Doors 2 and 3: sign in, or your own key

A direct connection sends the text straight to the provider's official web address. **This is
simpler and safer than an AI app:** it's just "here is some text, rewrite it", with no tools,
files or programs involved. It's also faster, because nothing has to start up.

| Provider | Good for | Notes |
|---|---|---|
| **OpenRouter** (sign in) | Easiest start; one account, hundreds of models including Claude, Gemini, Grok, Mistral, Qwen | Official desktop sign-in; free models; prices shown for every model |
| **OpenAI** | ChatGPT's maker | Billed separately from ChatGPT Plus. The cheap fast model costs about 10 US cents per million tokens sent |
| **Anthropic (Claude)** | Claude fans | Claude Haiku is cheap and fast |
| **Google Gemini** | Gemini fans; a free tier outside Europe | Warnings from section 4.1 shown when adding it |
| **Groq** | Very fast answers, free daily allowance | Some models don't support strict answers; WheelAI picks one that does |
| **Mistral** | A European provider | Paid only now |
| **DeepSeek** | Very low prices | Its answer mode can return blanks, so every answer is checked |
| **xAI (Grok)** | Grok fans | WheelAI asks it not to store requests |
| **Azure OpenAI** | Companies on Microsoft | Needs the company's address, model name and key |
| **Cloudflare Workers AI** | A free daily allowance, strong privacy | Needs an account ID as well as a token |
| **Other (OpenAI-compatible)** | Company gateways, advanced users | Any web address and key; must be HTTPS; a clear "you're trusting this service" note |

Nearly all of these speak the same "OpenAI-style" language, so **one shared engine** talks to
all of them. Anthropic needs a second small engine. Gemini also speaks the shared language; if its
strict-answer mode doesn't work through it, it gets its own small engine.

What **isn't** possible: using a ChatGPT, Claude.ai or Google AI subscription directly through
its website login. None of those makers lets another app do that, and ChatGPT Plus doesn't
include API use. Those subscriptions work through door 1 (the makers' own apps) instead.

## 7. Parked for now: AI on your computer

AI that runs on the computer itself (Ollama, LM Studio, Microsoft Foundry Local, Apple
Intelligence, Windows' built-in AI, or a WheelAI offline AI) is **left out of this plan for now**.
It slows most people's computers down, and few users run it. The cloud routes above already give
everyone a free way in. We can revisit it if users ask for it or computers get faster.

## 8. Keys and accounts: the rules

**Recommendation: allow keys and sign-ins, under these rules (non-negotiable):**

1. **Keys live only in the computer's own safe**: the **Keychain** on Mac and **Credential
   Manager** on Windows. Never in WheelAI's settings file, never in plain text.
2. **A key goes only to its own provider's official address**, encrypted (HTTPS). WheelAI refuses
   redirects to other addresses.
3. **Keys are never shown again in full, logged, copied or included in error messages.** The AI
   page shows only the last four characters.
4. **"Remove" deletes a key; "Reset WheelAI" deletes them all.** Uninstalling may leave them in
   the safe, as with most apps, so the README will say to Reset first.
5. **No WheelAI server, no WheelAI account.** Text goes from your computer straight to the AI.
6. **Ask providers not to keep a copy** wherever their API has that switch.
7. **Every answer is checked exactly as today** before it replaces your text, whichever AI
   wrote it. Selected text is still treated as text to rewrite, never as instructions.
8. **Honest labels**: "Free", "Your plan" or "Pay per use", and which company the text goes
   to.

**A Mac catch:** the Keychain recognizes the app that saved a key by its signature. Official
releases use the same project certificate every time, so updates keep access. Builds signed
without a certificate ("ad hoc") look like a new app after every update, and macOS would ask the
user again. **The project signing certificate must be set up before keys ship on Mac.**

## 9. What the user will see

### "Your AIs" page (replaces today's AI page)

- A list of connected AIs, **in order**. The first runs your actions; the others are backups,
  used only when the one above is offline, signed out or out of allowance. Drag to reorder.
- Each row: name, door (app, account or key), model, and a label: "Free · 32 left today",
  "Your plan · 60% left" or "Pay per use".
- **Use free options first** switch (the Free mix, section 4.3).
- **Add an AI…** opens the three doors. WheelAI fills in what it already found ("Found on this
  computer: Copilot, Codex") and shows install help, a "Get a key" link or a sign-in button for
  the rest. A pasted key is checked straight away by asking the provider for its model list.
- **Remove** on each row; for keys it also deletes the key from the safe.

### First run

The "Connect an AI" step follows section 4.4: it recommends what's already there, then the free
routes, and keeps paid options under "More ways". Nobody needs to install a command-line app.

### Everywhere else

- The wheel, shortcuts, Undo and the checks on your text don't change.
- The overlay's "Open AI settings" button covers every new kind of problem.
- Messages stay short and human: "Your OpenAI key was refused.", "Groq's free allowance is used
  up for today; using OpenRouter.", "Copilot is signed out. Open Copilot and sign in."

### Names and icons

Phosphor icons include OpenAI, GitHub and Google logos, but not most others. Use provider names
with neutral icons (key, cloud, app) rather than copying logos, and extend the README's
"not affiliated with" line to every name we show.

## 10. Both platforms

| Part | Mac | Windows |
|---|---|---|
| Key safe | Keychain | Credential Manager |
| Direct connections (doors 2 and 3) | ✅ | ✅ x64 and Arm |
| OpenRouter sign-in (opens the browser) | ✅ | ✅ |
| Codex, Copilot | ✅ | ✅ (Codex needs Windows 11 24H2, as today) |
| Antigravity | Built; not yet tried on a Mac | ✅ Built and tested |
| Claude Code, Kiro | Not added | Not added |
| WheelAI cage | Not added (only option is deprecated) | Not added (tried; breaks sign-in) |
| Company proxies and certificates | Must test | Must test |

WheelAI runs on macOS 13 and later. If an AI app needs a newer system, WheelAI says so and
suggests a route that works.

## 11. The order to build it in

Each phase ships on its own, is useful by itself and is tested on **both** platforms before the
next one ships. Sizes are rough, for one developer.

| Phase | What | Why this order | Size |
|---|---|---|---|
| **0. Groundwork and quick wins** | Copilot Free "Auto" fix; test Codex on ChatGPT Free; a growing list of AIs instead of a fixed pair; ordered backups (old settings carry over); key safe; secure web connection; signing certificate in place | The fix makes WheelAI free for GitHub users at once; everything else depends on the groundwork. **Built**, except the ChatGPT Free test and the Mac certificate (yours to do) | 1–2 weeks |
| **1. Free and keys in the cloud** | OpenRouter (sign-in and free models), Groq, Gemini, OpenAI, Anthropic; "Your AIs" page; three doors; Free mix; new first run. **Cage trial starts in parallel** | Answers all four pieces of feedback for every user on both platforms. **Built**; the cage trial moved to Phase 2 | 2–3 weeks |
| **2. More AI apps** | Shared ACP engine (Copilot moves onto it); Claude Code; Antigravity; Kiro. Each ships only once it passes the gate on both platforms | Needs the cage trial's result and Anthropic's reply. **Built: the shared engine and Antigravity; Claude Code and Kiro not added** | 2–4 weeks |
| **3. More keys** | Mistral, DeepSeek, xAI, Azure, Cloudflare, Other | Mostly a name, an address and a "Get a key" link each, plus testing. **Built**; not tried live yet (no keys) | About 1 week |
| **4. Trials** | Watch-list AI apps | Least certain. **Dropped by the owner on 20 December 2026** | — |

**Things only you can do:**

- Set up the Mac signing certificate (see `docs/release/README.md`, Signing). Needed before keys
  ship on Mac.
- Optional: ask Anthropic, in writing, whether WheelAI may run a user's own Claude Code with
  their Claude plan (a draft is in section 18). Only needed if you ever want Claude Code added.

### Progress (updated 20 December 2026)

**Built in Phase 0 and Phase 1:**

- Copilot Free works (it runs with "Auto").
- A list of AIs in your order, with backups. Drag a row by its handle to reorder it (or use the
  arrow keys). Old settings carry over.
- Sign in with OpenRouter (free, nothing to paste). Keys for Groq, Gemini, OpenAI and Anthropic,
  kept in the Mac Keychain or Windows Credential Manager.
- "Use free options first" (the Free mix): plans and free AIs go before paid keys.
- When an AI is out of uses or busy, it **rests** and the next AI on the list takes every action
  until it's back, with no error in between. The AI page shows "Out of uses · back in 3 h 20 min"
  on the tired AI and **Standing in** on the one doing the work. After a rewrite, the little
  message says "· via OpenRouter" when a backup did it.
- OpenRouter tries another free model when its first free model is busy.
- Copilot gets ready as soon as the wheel opens, so it answers about a second faster.
- First run: with no AI app on the computer, the "Connect an AI" step offers **Sign in free…**
  with OpenRouter.

**Moved out of Phase 1, and why:**

- **The cage trial.** It means building a new safety layer into Mac and Windows; it's its own
  project, best done at the start of Phase 2, which needs it.
- **Testing Codex on ChatGPT Free.** Needs a ChatGPT Free account to test with.
- **A faster Codex** (keeping Codex running between actions, like Copilot). Codex's way of doing
  this is large and still marked experimental, it changes how Codex is kept away from your
  files, and it can't be tested while this account's Codex uses are spent. Revisit in Phase 2
  with the shared engine. Until then, the API AIs (OpenRouter, Groq) are the fastest choice.

**Done since:** the code part that talks to the AIs is now called `wheelai-ai` (it was
`wheelai-codex`, from when Codex was the only AI).

**Built in Phase 2:**

- **One shared engine for AI apps.** Copilot now runs on it, and a new AI app that speaks the
  same language (ACP) is a short "recipe" instead of a new module.
- **Windows safety limit:** an AI app can't start any other program while it works (only the
  browser, for sign-in).
- **Google Antigravity** (free weekly allowance with a Google account). It passed the safety gate
  on Windows: only Google-signed copies run; it gets a throwaway settings folder that refuses
  every file, command, web and plug-in tool, with paid credits and Google's telemetry flag off;
  each copy does one action and is then deleted with its folder. Rewrites take about 3 seconds.
  The AI page says that Google may use the text to improve its models unless "Enable Telemetry"
  is off in Antigravity.

**Phase 2 items that wait, and why:**

- **The full cage.** Tried on Windows with Microsoft's container: inside it, the AI apps can't
  see their sign-in (Windows Credential Manager), Copilot couldn't start, and the container sends
  Microsoft telemetry. On the Mac the only option is deprecated, and macOS already asks before
  any app opens Desktop, Documents or Downloads. The tool lockdown above is the safety net.
- **Claude Code:** still waiting for Anthropic's written OK (Decision 4).
- **Kiro:** its sign-in needs a terminal, its signature isn't checked yet, and Kiro's own plug-ins
  start even in its locked mode. Waits for a way to start it with none (and, ideally, Amazon's OK).
- **A faster Codex:** Codex's "keep running" mode has no switch that turns all its tools off, and
  this account's Codex uses are spent, so it can't be tested. Codex stays as it is.
- **Codex on ChatGPT Free:** needs a ChatGPT Free account to test with.
- **Antigravity on a Mac:** the code checks Google's Mac signature (team EQHXZ8M8AV), but it
  hasn't been run on a Mac yet.

**Built in Phase 3:**

- **Keys for Mistral, DeepSeek and xAI (Grok).** Paste a key and pick a model, like Groq.
  DeepSeek's "thinking" is switched off so it's quick, and it gets one more try if it answers
  with nothing. xAI is asked not to keep a copy, and can't search the web.
- **Azure OpenAI:** for companies with their own Azure. Enter the endpoint (such as
  `https://name.openai.azure.com`), the deployment name and the key. Only Azure's own addresses
  are accepted.
- **Cloudflare Workers AI:** a free daily allowance. Enter the Cloudflare account ID and an API
  token made for Workers AI. WheelAI picks from the Llama models that can answer in the right
  shape.
- **Other (OpenAI-compatible):** any service that works like OpenAI's, at an `https://` address.
  It sees the text and the key, so the AI page says to use one you trust.
- The addresses are kept with the keys in the Mac Keychain or Windows Credential Manager, and
  removing the AI deletes both.
- Not tried live yet: there were no keys for these services to test with. Try any you have.

**Phase 4 dropped.** The owner decided on 20 December 2026 to stop adding AIs after Phase 3. The
watch-list apps aren't trialled, and Claude Code and Kiro (above) aren't being added either; the
list above is what WheelAI offers.

**Decided, not building:**

- **Never asking two AIs at once** to win on speed: that would send your text to two companies.
  Agreed with the owner on 20 December 2026.

**Before this ships:** test on a Mac, and set up the Mac signing certificate (keys stored in the
Keychain need a signed app).

## 12. Safety checklist for every new AI

1. Talks only to the provider's official address, over HTTPS.
2. Sends only the selected text and the action's instruction: no tools, files or history.
3. Asks for a strict `{"text": "…"}` answer where possible, and **checks every answer** as today.
4. Has a time limit, can be cancelled, and caps how much it reads back.
5. Never logs the text, the answer, the key or the provider's raw error.
6. Turns provider errors into short, fixed messages: wrong key, out of allowance, offline, too slow.
7. Labels where the text goes, and whether it's free, your plan or pay per use.
8. AI apps (door 1) also pass the gate in section 5.2.
9. Tested on Mac and Windows, including behind a company-style proxy.
10. Provider documentation re-checked on the day it's built, since several changed in 2026.

## 13. Decisions I needed from you

All answered. Each was decided as recommended below, except number 4: Claude Code isn't being
added, so the letter to Anthropic is optional. Number 3, the cage trial, ran and the cage was
left out (section 11, Progress). Number 11 still holds: keys ship on Mac once the signing
certificate is set up.

| # | Question | My recommendation |
|---|---|---|
| 1 | Allow WheelAI to store and use keys and sign-ins? This changes a founding rule in the PRD | **Yes**, under the rules in section 8 |
| 2 | Keep and grow AI app support (door 1), each app gated as in section 5.2? | **Yes** |
| 3 | Run the WheelAI cage trial? | **Yes**, starting in Phase 1; it decides how fast door 1 grows |
| 4 | Ask Anthropic for written permission before shipping Claude Code? | **Yes.** Claude stays available through keys and OpenRouter meanwhile |
| 5 | Phase 1 providers | **OpenRouter, Groq, Gemini, OpenAI, Anthropic** |
| 6 | Add the Free mix? | **Yes** |
| 7 | How to present Gemini's free key | **Offer it, but not as the headline free route**, with the data-use warning |
| 8 | Replace "the other one as backup" with an ordered list? | **Yes** |
| 9 | Rename the `wheelai-codex` code package to `wheelai-ai`? It moves files | **Yes**, as its own small step in Phase 0 |
| 10 | Change the settings file format? Old settings keep working, nothing is lost | **Yes**; converted the first time you change a setting |
| 11 | Ship keys on Mac only once the signing certificate is set up? | **Yes** |

## 14. Costs and honesty

- WheelAI stays **completely free**. We don't sell AI, add a margin or run a server.
- People pay their provider directly where they choose to. A typical rewrite on a cheap model
  costs a tiny fraction of a cent, but **we only say "free" when it is**.
- "Cheapest available" stays the default model, with a cost label per model as today.
- Free tiers come with limits and sometimes weaker privacy; WheelAI says so where you choose them.
- Work data, as in PRD §11: personal accounts and keys shouldn't be used for company data unless
  the company allows it. Azure and "Other" give companies a route.

## 15. Risks and how we handle them

| Risk | How we handle it |
|---|---|
| An AI app reads files or runs programs | Safety gate, the cage, and WheelAI stopping it at the first tool attempt; apps that can't pass stay off |
| A maker objects to WheelAI running its app | Only apps whose terms allow it, or with written permission |
| A key leaks | Only in the OS safe, sent only to its provider, never logged or shown; security review before release |
| Mac asks for Keychain access after updates | Ship keys only with the stable signing certificate |
| Free tiers shrink or vanish (several did in 2026) | Many routes and the Free mix; a quarterly re-check; never promise a free tier will last |
| Providers change their apps or APIs | Small engines per style, tests with saved sample replies, live checks developers can run with their own accounts |
| An AI changes facts or adds chatter | The same answer checks as today, for every AI |
| Too many choices confuse people | Three plain doors, automatic detection, one recommended free route on first run |
| Surprise bills | Cheapest model by default, "Pay per use" labels, price per rewrite where known |
| Company networks block or inspect traffic | Use the computer's own certificate store and proxy settings; test on both platforms |

## 16. How we'll know it works

**Automatic tests (every change, both platforms):**

- Each engine is tested with saved sample replies: good answers, refusals, wrong key, out of
  allowance, malformed answers, extra chatter, over-long answers, and any attempt to use a tool.
- Key safe: save, read, replace, remove; keys never appear in the settings file or logs.
- Old settings files load with their choices intact.
- Backup order and the Free mix are followed, and stop at an answer that failed the checks.
- For each AI app: the exact switches it's started with, and that a tool attempt stops it.

**Manual checks (both platforms, before each phase ships):**

- Connect each new AI with a real account; run every wheel action in a native text app, a
  browser, Teams or Slack, and Word.
- Wrong key, removed key, no internet, provider down, allowance used up, cancel.
- Copilot Free, and Codex on ChatGPT Free, with real free accounts.
- For AI apps inside the cage: try to make them read a file on the desktop; it must fail.
- Update WheelAI and confirm keys still work without a Keychain prompt (Mac).
- Behind a proxy and with a company certificate.
- Logs and settings file contain no text, answers or keys.

**Signs of success after release:**

- Far fewer "I can't connect an AI" issues and reviews.
- A new user with no AI subscription reaches their first rewrite on first run.

## 17. Documents to update when building

- **PRD** (`docs/product/WheelAI_PRD_v0.4.md`): §1 and §3 (keys, free routes), §9.1 provider table, §10.2 (the cage), §11 privacy, §16 free product, §18
  decisions.
- **README**: features, install (no command-line app required), privacy, "not affiliated" line.
- **SECURITY.md**: key storage, where keys are sent, the cage.
- **Architecture** (`docs/architecture/README.md`): the providers section.
- **Windows docs** (`docs/windows/`): providers chapter and test scenarios.
- **Testing** (`docs/testing/README.md`): the manual checks in section 16.
- **CONTRIBUTING.md**: how to add an AI, and the safety gate.

## 18. Technical appendix (for the builder)

Kept short; follow `AGENTS.md` for everything else, and re-verify upstream docs before changing
provider isolation (AGENTS.md).

- **Registry instead of `Kind`.** `wheelai-ai/src/lib.rs` (then `wheelai-codex`) had a two-value `Kind` with
  `other()`; `crates/wheelai/src/main.rs` stores `links: [Link; 2]`; `providers.rs` maps slots and
  models by `Kind`. Replace with a registry of provider descriptions (id, name, door, cost
  label, help URL, icon) and a map of links by id.
- **Copilot Free.** `copilot.rs::catalog` drops `auto`. Keep it when it's the only option (or
  always, as "Auto (Copilot picks)"), and allow `auto` in `model_id` checks for Copilot.
- **Engines, one canonical each:**
  - `codex.rs`: unchanged.
  - `acp.rs`: generalise `warm.rs` into a shared ACP client (client capabilities: none; any
    `tool_call`, permission request or unknown update ends the action and the process); Copilot,
    then Antigravity (`agy acp`) and Kiro (`kiro-cli acp`) as recipes: binary paths, signer,
    flags, env, home handling.
  - `claude.rs`: `claude -p` with stdin, `--output-format stream-json --verbose`,
    `--json-schema`, `--model`, `--system-prompt`, `--tools ""`, `--disallowedTools "mcp__*"`,
    `--strict-mcp-config --mcp-config '{"mcpServers":{}}'`, `--setting-sources ""`,
    `--disable-slash-commands`, `--permission-mode dontAsk`, temp cwd. Signer: macOS team
    `Q6L2SF6YDW`, identifier `com.anthropic.claude-code`; Windows "Anthropic, PBC". Keep the
    real `CLAUDE_CONFIG_DIR` (the login is tied to it). Detect managed settings / managed hooks and
    refuse, unless the cage makes them harmless. Any `tool_use` event fails the request.
  - Antigravity: Google documents no signing identity or verification steps. Third-party
    metadata suggests macOS team `EQHXZ8M8AV` (Google LLC) and Windows "Google LLC"; confirm
    against real installs on both platforms before pinning. Use `--settings` with deny-all
    permissions plus the cage, and `agy models` for the list. Never use `auto` mode: it may run
    "safe" commands outside its sandbox and, from v1.5.14, reads files outside the workspace without
    asking. `--mode=plan` is only a read-only investigation step, not isolation. Its own sandbox
    covers only shell commands (Windows needs 11 24H2 with the August 2026 update or later), so it
    adds to the cage rather than replacing it. Login is shared with Antigravity's app and IDE
    through the OS keyring, so keep the real home. A Gemini API key needs both
    `modelProvider: "gemini"` and `GEMINI_API_KEY`.
  - **Built (phase 1):** `api.rs` holds both: Chat Completions with a strict `response_format`
    JSON Schema for OpenAI (`store: false`), Gemini's compatible endpoint, OpenRouter
    (`require_parameters`) and Groq (strict only on gpt-oss, `json_object` otherwise), and
    Anthropic's Messages API with `output_config.format`. Later APIs (Mistral, DeepSeek, xAI,
    Azure v1, Cloudflare, Other) slot into the same file or split out once it nears 750 lines.
  - All feed `rewrite()`, so `validate_text`, `reply()`, `fit()` and `validate_output` apply
    unchanged.
- **Cage (trial):** macOS Seatbelt profile applied at spawn (deny reads outside the app bundle,
  its own config and system paths; deny `process-exec` beyond the agent; allow network);
  Windows AppContainer or a restricted token with a low-integrity throwaway folder, inside the
  existing Job Object. Must keep each CLI's login working (Keychain / Credential Manager).
- **HTTPS (built):** `net.rs` uses the system's own curl (`/usr/bin/curl`,
  `System32\curl.exe`), as the updater already does, so no TLS crate ships and the OS
  certificate store and proxy settings apply. The whole request goes to curl on stdin as a
  config file; https only, no redirects, a deadline and a size cap.
- **Keys (built):** `keys.rs` talks to the stores directly: `security-framework` generic
  passwords (service `WheelAI`, account = provider id) on macOS, `CredWriteW` generic
  credentials named `WheelAI/<id>` on Windows. Never in `Preferences`. On macOS, Keychain access
  follows the app's signature, so keys need the signed build before they ship there.
- **OpenRouter sign-in (built):** `openrouter.rs`, OAuth PKCE (S256) with a one-shot listener on
  `127.0.0.1` and `::1`, a random port and path token, five minutes to finish; the key goes
  straight to the key store.
- **Settings:** `wheelai-core/src/settings.rs` has `provider`, `codex_model`, `copilot_model`,
  `fallback` and `deny_unknown_fields`. Add an ordered `ais: Vec<{id, model}>` and
  `free_first: bool` with `serde(default)`, derive `ais` from the old fields when absent, write
  only the new form on the next save, and extend `validate()`.
- **Errors:** an error kind (wrong key, out of allowance, unreachable, signed out, rejected
  answer) instead of matching strings in `workflow.rs`'s handover rule.
- **File sizes:** `providers.rs` (564 lines) and `lib.rs` (547) will outgrow the 750-line
  target; split the "Add an AI" screen, key entry and each engine into their own files.
- **Tests:** offline unit tests with recorded JSON per engine; `#[ignore]` live probes driven by
  environment variables holding test keys (never committed, never printed).

**Draft question to Anthropic:**

> WheelAI is a free, open-source Mac and Windows app (MIT) that rewrites a user's selected text.
> It would run the user's own, unmodified, signed Claude Code installation as a local subprocess
> (`claude -p` with all tools, MCP, settings and slash commands disabled), signed in with the
> user's own Claude plan. WheelAI never reads, stores or forwards Claude credentials and runs no
> server. Is this permitted under your terms for Pro and Max users, and are there conditions?

## Sources (checked 20 December 2026)

- **OpenAI:** [Responses migration](https://developers.openai.com/api/docs/guides/migrate-to-responses), [models](https://developers.openai.com/api/reference/resources/models/methods/list), [ChatGPT Plus and the API](https://help.openai.com/en/articles/6950777-what-is-chatgpt-plus), [Codex with ChatGPT plans](https://help.openai.com/en/articles/11369540-using-codex-with-your-chatgpt-plan), [Codex pricing](https://learn.chatgpt.com/docs/pricing)
- **GitHub:** [Copilot plans](https://docs.github.com/en/copilot/get-started/plans), [GitHub Models retired](https://github.blog/changelog/2026-07-30-github-models-is-now-retired/)
- **Anthropic:** [structured output](https://platform.claude.com/docs/en/build-with-claude/structured-outputs), [pricing](https://platform.claude.com/docs/en/about-claude/pricing), [Claude Code CLI](https://code.claude.com/docs/en/cli-reference), [Claude Code signing](https://code.claude.com/docs/en/setup#binary-integrity-and-code-signing), [credentials](https://code.claude.com/docs/en/authentication#credential-management), [legal](https://code.claude.com/docs/en/legal-and-compliance)
- **Google:** [Gemini CLI to Antigravity](https://developers.googleblog.com/an-important-update-transitioning-gemini-cli-to-antigravity-cli/), [Antigravity plans](https://antigravity.google/docs/plans/), [headless](https://antigravity.google/docs/cli/headless/), [ACP](https://antigravity.google/docs/cli/acp/), [permissions](https://antigravity.google/docs/permissions/), [sandbox](https://antigravity.google/docs/sandbox/), [execution modes](https://antigravity.google/docs/cli/modes/), [sign-in](https://antigravity.google/docs/install/?tab=cli), [pricing](https://antigravity.google/pricing/), [terms](https://antigravity.google/terms/), [Gemini API CLI](https://github.com/google-gemini/gemini-api-cli), [Gemini API pricing](https://aistudio.google.com/docs/pricing), [Gemini API terms](https://aistudio.google.com/docs/terms), [OpenAI-compatible endpoint](https://aistudio.google.com/docs/openai)
- **Amazon:** [Kiro pricing](https://kiro.dev/pricing/), [headless](https://kiro.dev/docs/cli/headless.md), [ACP](https://kiro.dev/docs/cli/acp.md)
- **Others (door 1):** [Grok Build CLI](https://docs.grok.com/build/cli/reference), [Mistral Vibe](https://docs.mistral.ai/vibe/code/cli), [Qwen Code settings](https://github.com/QwenLM/qwen-code/blob/main/docs/users/configuration/settings.md#tools), [OpenCode ACP](https://opencode.ai/docs/acp/), [ACP agents](https://agentclientprotocol.com/get-started/agents)
- **Doors 2 and 3:** [OpenRouter limits](https://openrouter.ai/docs/api_reference/limits), [OpenRouter sign-in](https://openrouter.ai/docs/guides/overview/auth/oauth), [OpenRouter privacy](https://openrouter.ai/privacy), [Groq limits](https://console.groq.com/docs/rate-limits?tab=free), [Groq data](https://console.groq.com/docs/your-data), [Cloudflare pricing](https://developers.cloudflare.com/workers-ai/platform/pricing/), [Cloudflare data](https://developers.cloudflare.com/workers-ai/platform/data-usage/), [Mistral billing](https://docs.mistral.ai/admin/billing-usage/usage-limits), [Hugging Face pricing](https://huggingface.co/docs/inference-providers/pricing), [DeepSeek](https://api-docs.deepseek.com/), [xAI](https://docs.grok.com/developers/rest-api-reference/inference/chat-completions), [Azure OpenAI v1](https://learn.microsoft.com/en-us/azure/foundry/openai/api-version-lifecycle)
- **Rust:** [security-framework](https://docs.rs/security-framework/latest/security_framework/), [CredWriteW](https://learn.microsoft.com/en-us/windows/win32/api/wincred/nf-wincred-credwritew), [curl config files](https://curl.se/docs/manpage.html#-K)

## Glossary

- **AI provider:** the company whose AI does the rewriting (OpenAI, Anthropic, Google…).
- **AI app / command-line app (CLI):** a program you run by typing in Terminal or PowerShell.
  Codex, Copilot, Claude Code and Antigravity are these.
- **Agent:** an AI that can take actions (read files, run programs). WheelAI switches that off.
- **ACP (Agent Client Protocol):** an open standard many AI apps use to talk to other programs.
- **API:** the provider's official "door" for programs.
- **API key / BYOK:** a secret code from the provider that lets a program use your account.
  BYOK means "bring your own key".
- **OpenAI-compatible:** a provider that accepts the same request format as OpenAI's API.
- **Keychain / Credential Manager:** the built-in password safes on Mac and Windows.
- **Sign in with… (OAuth):** logging in on the provider's own website, which then gives the app
  permission, so you never paste a key.
- **Cage (sandbox):** a locked room the operating system enforces around a program, limiting what
  it can reach.
- **Token:** the unit AI providers count and charge by; roughly three-quarters of a word.
