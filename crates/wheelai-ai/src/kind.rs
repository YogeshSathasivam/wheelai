//! Every AI WheelAI can use, and what the app needs to know about each to list, label and order
//! it. Adding an AI starts here.

/// How someone reaches an AI.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Door {
    /// The maker's own CLI, signed in with the user's account.
    App,
    /// A sign-in in the browser, which WheelAI keeps.
    Account,
    /// A key the user pastes.
    Key,
}
/// What running an action costs the user.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Billing {
    /// Covered by the user's plan, free or paid.
    Plan,
    /// Free, within the provider's allowance.
    Free,
    /// A free allowance on some accounts, pay per use on others.
    Mixed,
    /// Charged per use.
    PerUse,
}
impl Billing {
    /// Short words for the AI page.
    pub fn words(self) -> &'static str {
        match self {
            Billing::Plan => "Your plan",
            Billing::Free => "Free",
            Billing::Mixed => "Free allowance or pay per use",
            Billing::PerUse => "Pay per use",
        }
    }
    /// The order "Use free options first" puts AIs in: plans and free ones first.
    pub fn rank(self) -> u8 {
        match self {
            Billing::Plan | Billing::Free => 0,
            Billing::Mixed => 1,
            Billing::PerUse => 2,
        }
    }
}

/// What an AI without a fixed address asks for besides its key, as the hints of its fields.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ask {
    /// Where the AI lives.
    pub address: &'static str,
    /// The model to use, for services that can't list their own or that name them per user.
    pub model: Option<&'static str>,
}

/// What an AI offers someone choosing one, the free ones first.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Offer {
    /// A free allowance from its maker, whatever else it sells.
    Free,
    /// A plan the person may already pay for.
    Plan,
    PerUse,
}
impl Offer {
    pub const ALL: [Offer; 3] = [Offer::Free, Offer::Plan, Offer::PerUse];
    pub fn title(self) -> &'static str {
        match self {
            Offer::Free => "Free limits",
            Offer::Plan => "Your plan",
            Offer::PerUse => "Pay per use",
        }
    }
}

/// An AI that runs actions.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    OpenRouter,
    Groq,
    Gemini,
    Copilot,
    Antigravity,
    ChatGpt,
    Codex,
    OpenAi,
    Anthropic,
    AnthropicSignIn,
    Mistral,
    DeepSeek,
    Xai,
    Cloudflare,
    Azure,
    Compatible,
}
impl Kind {
    /// Every AI, in the order the AI page offers them: by [`Kind::offer`], free ones first.
    pub const ALL: [Kind; 16] = [
        Kind::OpenRouter,
        Kind::Groq,
        Kind::Gemini,
        Kind::Copilot,
        Kind::Antigravity,
        Kind::ChatGpt,
        Kind::Codex,
        Kind::OpenAi,
        Kind::Anthropic,
        Kind::AnthropicSignIn,
        Kind::Mistral,
        Kind::DeepSeek,
        Kind::Xai,
        Kind::Cloudflare,
        Kind::Azure,
        Kind::Compatible,
    ];
    /// Its place in [`Kind::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }
    pub const fn id(self) -> &'static str {
        match self {
            Kind::ChatGpt => "chatgpt",
            Kind::Codex => "codex",
            Kind::Copilot => "copilot",
            Kind::Antigravity => "antigravity",
            Kind::OpenRouter => "openrouter",
            Kind::Groq => "groq",
            Kind::Gemini => "gemini",
            Kind::OpenAi => "openai",
            Kind::Anthropic => "anthropic",
            Kind::AnthropicSignIn => "anthropic-signin",
            Kind::Mistral => "mistral",
            Kind::DeepSeek => "deepseek",
            Kind::Xai => "xai",
            Kind::Azure => "azure",
            Kind::Cloudflare => "cloudflare",
            Kind::Compatible => "openai-compatible",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Kind::ChatGpt => "ChatGPT (Plans)",
            Kind::Codex => "Codex",
            Kind::Copilot => "GitHub Copilot",
            Kind::Antigravity => "Google Antigravity",
            Kind::OpenRouter => "OpenRouter",
            Kind::Groq => "Groq",
            Kind::Gemini => "Google Gemini",
            Kind::OpenAi => "OpenAI API",
            Kind::Anthropic => "Anthropic",
            Kind::AnthropicSignIn => "Anthropic sign-in",
            Kind::Mistral => "Mistral",
            Kind::DeepSeek => "DeepSeek",
            Kind::Xai => "xAI Grok",
            Kind::Azure => "Azure OpenAI",
            Kind::Cloudflare => "Cloudflare Workers AI",
            Kind::Compatible => "Other (OpenAI-compatible)",
        }
    }
    /// Its name inside a sentence, where the full one of ChatGPT would read badly.
    pub fn short(self) -> &'static str {
        match self {
            Kind::ChatGpt => "ChatGPT",
            _ => self.name(),
        }
    }
    /// The AI with this id; one this build doesn't know is never used.
    pub fn from_id(id: &str) -> Option<Self> {
        Kind::ALL.into_iter().find(|k| k.id() == id)
    }
    /// Whether this system can use it. Anthropic's `ant` CLI has no signed Windows build yet, so
    /// the Anthropic sign-in is offered only on macOS.
    pub fn offered(self) -> bool {
        self != Kind::AnthropicSignIn || cfg!(target_os = "macos")
    }
    pub fn door(self) -> Door {
        match self {
            Kind::Codex | Kind::Copilot | Kind::Antigravity | Kind::AnthropicSignIn => Door::App,
            Kind::OpenRouter | Kind::ChatGpt => Door::Account,
            _ => Door::Key,
        }
    }
    /// What it offers someone who hasn't added it, as its maker published it in December 2026.
    pub fn offer(self) -> Offer {
        match self {
            Kind::OpenRouter | Kind::Groq | Kind::Gemini | Kind::Copilot | Kind::Antigravity => {
                Offer::Free
            }
            Kind::ChatGpt | Kind::Codex => Offer::Plan,
            _ => Offer::PerUse,
        }
    }
    /// What an action costs.
    pub fn billing(self) -> Billing {
        match self {
            Kind::ChatGpt | Kind::Codex | Kind::Copilot | Kind::Antigravity => Billing::Plan,
            // Only its free models are used (`api/free.rs`).
            Kind::OpenRouter => Billing::Free,
            // Cloudflare has a daily allowance too, but its paid plan charges past it unasked.
            Kind::Groq | Kind::Gemini => Billing::Mixed,
            _ => Billing::PerUse,
        }
    }
    /// Who sees the text: the company the request goes to.
    pub fn company(self) -> &'static str {
        match self {
            Kind::ChatGpt | Kind::Codex | Kind::OpenAi => "OpenAI",
            Kind::Copilot => "GitHub",
            Kind::OpenRouter => "OpenRouter and the model's maker",
            Kind::Groq => "Groq",
            Kind::Gemini | Kind::Antigravity => "Google",
            Kind::Anthropic | Kind::AnthropicSignIn => "Anthropic",
            Kind::Mistral => "Mistral AI",
            Kind::DeepSeek => "DeepSeek, in China",
            Kind::Xai => "xAI",
            Kind::Azure => "Microsoft, in your Azure resource",
            Kind::Cloudflare => "Cloudflare",
            Kind::Compatible => "the service at the address you gave",
        }
    }
    /// Where keys are created and cancelled, for AIs that use one.
    pub fn key_page(self) -> Option<&'static str> {
        match self {
            Kind::OpenRouter => Some("https://openrouter.ai/settings/keys"),
            Kind::Groq => Some("https://console.groq.com/keys"),
            Kind::Gemini => Some("https://aistudio.google.com/apikey"),
            Kind::OpenAi => Some("https://platform.openai.com/api-keys"),
            Kind::Anthropic => Some("https://platform.claude.com/settings/keys"),
            Kind::Mistral => Some("https://console.mistral.ai/api-keys"),
            Kind::DeepSeek => Some("https://platform.deepseek.com/api_keys"),
            Kind::Xai => Some("https://console.x.ai/team/default/api-keys"),
            Kind::Azure => Some("https://ai.azure.com"),
            Kind::Cloudflare => Some("https://dash.cloudflare.com/profile/api-tokens"),
            _ => None,
        }
    }
    /// Where its maker shows how much of a plan is used.
    pub fn usage_page(self) -> Option<&'static str> {
        matches!(self, Kind::ChatGpt | Kind::Codex).then_some("https://chatgpt.com/settings/usage")
    }
    /// What an AI needs besides its key, when it has no fixed address.
    pub fn ask(self) -> Option<Ask> {
        match self {
            Kind::Azure => Some(Ask {
                address: "Endpoint, such as https://name.openai.azure.com",
                model: Some("Deployment name"),
            }),
            Kind::Cloudflare => Some(Ask {
                address: "Account ID",
                model: None,
            }),
            Kind::Compatible => Some(Ask {
                address: "Address, such as https://api.example.com/v1",
                model: Some("Model, if the service doesn't list its own"),
            }),
            _ => None,
        }
    }
    /// What to know before adding it: its limits or cost, what it needs, and who may use the text.
    pub fn note(self) -> &'static str {
        match self {
            Kind::ChatGpt => {
                "Uses your paid ChatGPT plan and its limits. Sign in with your browser, nothing to install."
            }
            Kind::Codex => "Uses your ChatGPT plan and its limits. Needs the Codex CLI.",
            Kind::Copilot => {
                "Uses your Copilot plan and its limits. The free plan has a small monthly limit. Needs the Copilot CLI."
            }
            Kind::Antigravity => {
                "Free up to a weekly limit with a Google account. Needs the Antigravity CLI. Google may use your text unless you turn off telemetry."
            }
            Kind::OpenRouter => {
                "About 50 free rewrites a day with a free account. WheelAI never uses paid models."
            }
            Kind::Groq => "Very fast. Free up to a daily limit. Needs an API key.",
            Kind::Gemini => {
                "Free up to a daily limit on some models. Needs an API key. Google may use your text to improve its products."
            }
            Kind::OpenAi => {
                "Needs an API key and is billed separately. Your ChatGPT plan doesn't work here."
            }
            Kind::Anthropic => {
                "Claude, billed per use. Needs an API key. Your Claude plan doesn't work here."
            }
            Kind::AnthropicSignIn => {
                "Claude, billed per use to your Claude Console account. Needs the ant CLI, not an API key. Your Claude plan doesn't work here."
            }
            Kind::Mistral => {
                "Needs an API key and a paid Mistral plan. The free plan doesn't work here."
            }
            Kind::DeepSeek => {
                "Low prices, billed per use. Needs an API key. Your text is stored in China."
            }
            Kind::Xai => {
                "Billed per use. Needs an API key. Your X or SuperGrok plan doesn't work here."
            }
            Kind::Azure => {
                "Billed to your company's Azure account. Needs an endpoint, a deployment name and a key."
            }
            Kind::Cloudflare => {
                "Free up to a daily limit. After that, free accounts stop and paid accounts are charged. Needs an account ID and API token."
            }
            Kind::Compatible => {
                "Any service that works with OpenAI's API. Its own prices and limits apply. It sees your text and key, so use one you trust."
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ids_round_trip() {
        for (i, k) in Kind::ALL.into_iter().enumerate() {
            assert_eq!(k.index(), i);
            assert_eq!(Kind::from_id(k.id()), Some(k));
        }
        assert_eq!(Kind::from_id("future-ai"), None);
        assert!(Kind::ALL.is_sorted_by_key(|k| k.offer() as u8));
    }
    #[test]
    fn cloudflare_counts_as_charged_per_use() {
        let k = Kind::Cloudflare;
        assert_eq!((k.offer(), k.billing()), (Offer::PerUse, Billing::PerUse));
    }
    /// Two ways to the same plan, each on its own row.
    #[test]
    fn chatgpt_and_codex_are_both_a_plan() {
        for k in [Kind::ChatGpt, Kind::Codex] {
            assert_eq!((k.offer(), k.billing()), (Offer::Plan, Billing::Plan));
            assert!(k.usage_page().is_some() && k.key_page().is_none());
        }
        assert_eq!(Kind::ChatGpt.door(), Door::Account);
        assert_eq!(Kind::Codex.door(), Door::App);
    }
    #[test]
    fn the_anthropic_sign_in_is_an_app_billed_per_use() {
        let k = Kind::AnthropicSignIn;
        assert_eq!((k.door(), k.billing()), (Door::App, Billing::PerUse));
        assert_eq!(k.company(), Kind::Anthropic.company());
        assert!(k.key_page().is_none() && k.ask().is_none());
        assert_eq!(k.offered(), cfg!(target_os = "macos"));
        assert!(
            Kind::ALL
                .iter()
                .filter(|k| **k != Kind::AnthropicSignIn)
                .all(|k| k.offered())
        );
    }
}
