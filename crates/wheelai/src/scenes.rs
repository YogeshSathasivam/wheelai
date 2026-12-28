//! The pages `--snap` can draw without a window, each in the state its name says.
use super::*;

/// Someone new on `tab`, on a computer with none of the AIs on it.
fn new_here(s: &mut State, tab: Tab) {
    s.tab = tab;
    s.settings.onboarding_done = false;
    s.settings.ais.clear();
    s.links = std::array::from_fn(|_| {
        providers::Link::Failed(ai::Why::Missing.say("Install the AI's app"))
    })
}
/// Headless previews of each page: `wheelai --snap out.png --scene actions`.
type Scene = (&'static str, fn(&mut State));
pub const SCENES: &[Scene] = &[
    ("home", |s| s.tab = Tab::Home),
    // An update waiting to start, and the run after it did.
    ("update-ready", |s| {
        s.tab = Tab::Home;
        s.settings.onboarding_done = true;
        s.update = update::Update::Ready("9.9.9".into())
    }),
    ("updated", |s| {
        s.tab = Tab::Home;
        s.settings.onboarding_done = true;
        s.updated = true
    }),
    // History with a few results, one of them with a warning over it, empty and switched off.
    ("history", |s| {
        s.tab = Tab::History;
        #[cfg(debug_assertions)]
        history::preview(s);
        s.history.open = s.history.kept.items().get(1).map(|i| i.id)
    }),
    ("history-warning", |s| {
        s.tab = Tab::History;
        #[cfg(debug_assertions)]
        history::preview(s);
        s.ask(history::Ask::TurnOff)
    }),
    ("reset", |s| {
        s.tab = Tab::Settings;
        s.ask(history::Ask::Reset)
    }),
    ("history-empty", |s| s.tab = Tab::History),
    ("history-off", |s| {
        s.tab = Tab::History;
        s.settings.keep_history = false
    }),
    ("actions", |s| s.tab = Tab::Actions),
    ("ai", |s| {
        s.tab = Tab::Ai;
        s.settings.ais = ["codex", "openrouter", "copilot"]
            .map(wheelai_core::Ai::new)
            .into();
        #[cfg(debug_assertions)]
        providers::preview(s)
    }),
    // Codex dragged partway down past OpenRouter.
    ("drag", |s| {
        s.tab = Tab::Ai;
        s.settings.ais = ["codex", "openrouter", "copilot"]
            .map(wheelai_core::Ai::new)
            .into();
        #[cfg(debug_assertions)]
        providers::preview(s);
        s.reorder = Some(reorder::Reorder {
            list: reorder::List::Ais,
            from: 0,
            to: 1,
            dy: 70.,
            shift: 57.,
        })
    }),
    // Codex out of uses until later, with OpenRouter standing in.
    ("spent", |s| {
        s.tab = Tab::Ai;
        s.settings.ais = ["codex", "openrouter"].map(wheelai_core::Ai::new).into();
        #[cfg(debug_assertions)]
        providers::preview(s);
        if let providers::Link::Ready(a) = &mut s.links[ai::Kind::Codex.index()] {
            a.usage = Some(ai::Usage {
                used: 100,
                resets_at: Some(ai::now() + 12_000),
                window: Some(300),
            })
        }
    }),
    // The first run on a computer with no AI on it.
    ("start", |s| {
        new_here(s, Tab::Home);
        s.links[ai::Kind::ChatGpt.index()] =
            providers::Link::Failed(ai::Why::SignedOut.say("Sign in to ChatGPT"))
    }),
    // Each other step of the setup.
    ("guide-welcome", |s| {
        new_here(s, Tab::Home);
        guide::preview(s, guide::Step::Welcome)
    }),
    ("guide-reach", |s| {
        new_here(s, Tab::Home);
        guide::preview(s, guide::Step::Reach)
    }),
    ("guide-sign-in", |s| {
        new_here(s, Tab::Home);
        guide::preview(s, guide::Step::Connect);
        s.settings.ais = vec![wheelai_core::Ai::new("openrouter")];
        s.links[ai::Kind::OpenRouter.index()] = providers::Link::SigningIn
    }),
    ("guide-test", |s| {
        new_here(s, Tab::Home);
        guide::preview(s, guide::Step::Test)
    }),
    ("guide-test-failed", |s| {
        new_here(s, Tab::Home);
        guide::preview(s, guide::Step::Test);
        let busy = ai::Why::Busy.say("OpenRouter is busy. Try again soon.");
        s.set_tested(ai::Kind::OpenRouter, Some(connect::Tested::Failed(busy)))
    }),
    ("guide-rewrite", |s| {
        new_here(s, Tab::Home);
        guide::preview(s, guide::Step::Rewrite)
    }),
    ("guide-done", |s| {
        new_here(s, Tab::Home);
        guide::preview(s, guide::Step::Done)
    }),
    // The first run with Codex installed but signed out.
    ("start-found", |s| {
        new_here(s, Tab::Home);
        s.links[ai::Kind::Codex.index()] =
            providers::Link::Failed(ai::Why::SignedOut.say("Sign in to Codex"))
    }),
    // Setup's sign-in to ChatGPT.
    ("guide-chatgpt", |s| {
        new_here(s, Tab::Home);
        guide::preview(s, guide::Step::Connect);
        s.settings.ais = vec![wheelai_core::Ai::new("chatgpt")];
        s.links[ai::Kind::ChatGpt.index()] = providers::Link::SigningIn
    }),
    // ChatGPT waiting for the browser, above Codex.
    ("chatgpt", |s| {
        s.tab = Tab::Ai;
        s.settings.ais = ["chatgpt", "codex", "openrouter"]
            .map(wheelai_core::Ai::new)
            .into();
        s.links[ai::Kind::ChatGpt.index()] = providers::Link::SigningIn;
        #[cfg(debug_assertions)]
        providers::preview(s)
    }),
    // The AI page with nothing on the list, and Codex found signed out.
    ("ai-empty", |s| {
        new_here(s, Tab::Ai);
        s.links[ai::Kind::Codex.index()] =
            providers::Link::Failed(ai::Why::SignedOut.say("Sign in to Codex"))
    }),
    ("ai-search", |s| {
        new_here(s, Tab::Ai);
        s.ai_search = rune::TextEdit::new("free")
    }),
    // The Anthropic sign-in, signed out, with an Anthropic key below it as its backup.
    ("anthropic-signin", |s| {
        s.tab = Tab::Ai;
        s.settings.ais = ["anthropic-signin", "anthropic"]
            .map(wheelai_core::Ai::new)
            .into();
        let model = ai::Model {
            id: "claude-haiku-5-5".into(),
            name: "Claude Haiku 5.5".into(),
            detail: String::new(),
            cost: 0,
            efforts: vec![],
        };
        s.links[ai::Kind::AnthropicSignIn.index()] =
            providers::Link::Failed(ai::Why::SignedOut.say("Sign in to Anthropic"));
        s.links[ai::Kind::Anthropic.index()] = providers::Link::Ready(ai::Account {
            label: "Key ending 1234".into(),
            models: vec![model],
            usage: None,
        });
        #[cfg(debug_assertions)]
        providers::preview(s)
    }),
    // The Anthropic sign-in with no `ant` CLI installed yet.
    ("anthropic-install", |s| {
        s.tab = Tab::Ai;
        s.settings.ais = ["codex", "anthropic-signin"]
            .map(wheelai_core::Ai::new)
            .into();
        s.links[ai::Kind::AnthropicSignIn.index()] =
            providers::Link::Failed(ai::Why::Missing.say("Install the ant CLI"));
        #[cfg(debug_assertions)]
        providers::preview(s)
    }),
    // A free OpenRouter account first, with a Groq key being pasted as its backup.
    ("keys", |s| {
        s.tab = Tab::Ai;
        s.settings.ais = ["openrouter", "codex", "groq"]
            .map(wheelai_core::Ai::new)
            .into();
        #[cfg(debug_assertions)]
        providers::preview(s);
        s.ask_key(ai::Kind::Groq)
    }),
    // Actions ▸ Library with Friendly's prompt rewritten and open; render it tall to reach it.
    ("prompt", |s| {
        s.tab = Tab::Actions;
        let _ = s
            .settings
            .set_prompt("friendly", "Make this warm, and keep my sign-off.");
        s.open_prompt("friendly")
    }),
    // A wheel action dragged two places down, mid-drag, with room for one more.
    ("wheel-drag", |s| {
        s.tab = Tab::Actions;
        s.settings.wheel.truncate(6);
        s.reorder = Some(reorder::Reorder {
            list: reorder::List::Wheel,
            from: 0,
            to: 2,
            dy: 86.,
            shift: 80.,
        });
    }),
    // The Create action dialog as the wheel's Add opens it, partly filled in.
    ("create", |s| {
        s.tab = Tab::Actions;
        s.settings.wheel.truncate(5);
        s.create_action(action_form::Origin::Wheel);
        s.name = TextEdit::new("Say yes");
        s.icon = "rocket-launch".into();
    }),
    // A full wheel, and a name that's taken.
    ("create-full", |s| {
        s.tab = Tab::Actions;
        s.create_action(action_form::Origin::Library);
        s.name = TextEdit::new("Shorten");
        s.instruction = TextEdit::new("Cut it to one line.");
        s.save_action();
    }),
    ("prompt-translate", |s| {
        s.tab = Tab::Actions;
        s.open_prompt("translate")
    }),
    // The Insights page with a month of sample use, with nothing counted, and switched off.
    ("insights", |s| {
        s.tab = Tab::Insights;
        #[cfg(debug_assertions)]
        insights_page::preview(s)
    }),
    ("insights-empty", |s| s.tab = Tab::Insights),
    ("insights-off", |s| {
        s.tab = Tab::Insights;
        s.settings.keep_usage = false;
        #[cfg(debug_assertions)]
        insights_page::preview(s)
    }),
    // Its apps and kinds of text: a Try › tip open and every app listed, then apps not counted.
    ("insights-apps", |s| {
        s.tab = Tab::Insights;
        s.insights_tip = Some(wheelai_core::Kind::Code);
        s.insights_all_apps = true;
        #[cfg(debug_assertions)]
        insights_page::preview(s);
        // No code yet, so Code offers its tip.
        let st = &mut s.tally.stats;
        for d in st.days.values_mut().chain([&mut st.total]) {
            d.kinds.remove("code");
        }
    }),
    ("insights-no-apps", |s| {
        s.tab = Tab::Insights;
        s.settings.count_apps = false;
        #[cfg(debug_assertions)]
        insights_page::preview(s)
    }),
    ("shortcuts", |s| s.tab = Tab::Shortcuts),
    ("settings", |s| s.tab = Tab::Settings),
    ("updating", |s| {
        s.tab = Tab::Settings;
        s.update = update::Update::Downloading("2.1.0".into(), Some(45))
    }),
    ("about", |s| s.tab = Tab::About),
    // Home once setup is done, and About at Orbit's tenth tap; neither is saved.
    ("ready", |s| {
        s.tab = Tab::Home;
        s.settings.onboarding_done = true
    }),
    // Home after an update that macOS wants Accessibility for again, Settings opened once.
    ("access", |s| {
        s.tab = Tab::Home;
        s.settings.onboarding_done = true;
        s.trusted = false;
        s.asked_access = true
    }),
    ("boop", |s| {
        s.tab = Tab::About;
        s.boops = 10;
        s.boop_at = Some(Instant::now())
    }),
    ("apps", |s| {
        // Settings ▸ Never use in with the picker open, apps read here so the frame has them.
        s.tab = Tab::Settings;
        s.preview_apps();
        s.apps.open = true
    }),
    ("skipped", |s| {
        s.tab = Tab::Settings;
        s.preview_apps()
    }),
];
