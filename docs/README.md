# WheelAI documentation

New here? Start with the [README](../README.md) to install and use WheelAI, then
[CONTRIBUTING](../CONTRIBUTING.md) to build and change it.

## Kept current

These describe WheelAI as it is today. A change to the app updates them in the same pull request.

| Document | Read it for |
| --- | --- |
| [Architecture](architecture/README.md) | How a rewrite runs, how each AI is reached and locked down, what every file does, and Orbit |
| [Testing](testing/README.md) | The checks, headless previews of every page, and what to test by hand |
| [Releases](release/README.md) | How versions are chosen, built, signed and published, and how the installers work |
| [Windows compatibility](windows/compatibility.md) | What has been checked on Windows, app by app, and what hasn't |
| [Security policy](../SECURITY.md) | How WheelAI handles text, keys and updates, and how to report a problem |

## The Windows plan

[WheelAI for Windows](windows/README.md) is the plan the Windows app was built from, in three
parts with shared section numbers: the overview, [native integration](windows/native.md) and
[the app and shipping it](windows/app.md). Its [scenarios](windows/app.md#15-scenarios) and
[phases](windows/README.md#17-phases-and-exit-criteria) are kept current, since they list what
still needs testing. The rest explains why things were built as they were; where it differs from
the app, the architecture document is right.

## Plans and reviews, kept as a record

Each was right on its date and is kept for the reasoning. They aren't updated when the app
changes: the Usage page they mention, for one, is now called Insights.

| Document | About |
| --- | --- |
| [Product requirements, v0.4](product/WheelAI_PRD_v0.4.md) | The original product: goals, scope and principles |
| [WheelAI for everyone](product/ai-providers-plan.md) | More AI apps, your own keys and free ways in |
| [Usage page and editable prompts](product/usage-and-prompts-plan.md) | Counting use on your computer, time saved, and rewriting an action's prompt |
| [A flexible wheel](product/flexible-wheel-plan.md) | One to seven actions, Add and Search, and the Actions page |
| [Sign in to Claude with `ant`](product/claude-sign-in-plan.md) | The Anthropic sign-in |
| [Memory](product/memory-plan.md) | Using little memory and no CPU while waiting, with measurements |
| [Logos and menu bar](product/logos-and-menu-plan.md) | Each AI's logo, and the menu bar icon's menu and switch |
| [Update progress and the bubble](product/update-progress-and-bubble-plan.md) | Showing an update download, and the bubble at the bottom of the screen |
| [History](product/history-plan.md) | Keeping results on this computer to copy later, and the privacy wording it changed |
| [Keep formatting](product/keep-formatting-plan.md) | Keeping lists, bold and links in every app, and no false "uncertain" messages |
| [Design and experience review](testing/wheelai-design-experience-review-2026-12-20.md) | A review of 1.0 and its suggestions |
| [Windows hands-on findings](testing/windows-hands-on-findings-2026-12-20.md) | A first round of testing by hand on Windows |
