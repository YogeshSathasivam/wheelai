//! What a rewrite costs with each model, so that the cheapest is the default. Only OpenRouter
//! lists prices with its models; for the other AIs they're kept here, as their makers published
//! them in December 2026.

/// Dollars for a million tokens in and a million out: a rewrite reads and writes about as much.
/// An id is matched by its longest start here, up to a dash, with dots read as dashes.
/// Prices that depend on the hour or the prompt's length are the lowest ones.
const PUBLISHED: &[(&str, f64)] = &[
    // OpenAI. Codex's credits per model keep to the same order.
    ("gpt-6-luna", 0.6),
    ("gpt-5-6-luna", 1.4),
    ("gpt-4o-mini", 0.75),
    ("gpt-5-4-nano", 1.45),
    ("gpt-4-1-mini", 2.),
    ("gpt-5-4-mini", 5.25),
    ("gpt-6-1-terra", 6.),
    ("gpt-5-6-terra", 14.),
    ("gpt-4-1", 10.),
    ("gpt-4o", 12.5),
    ("gpt-5-1", 11.25),
    ("gpt-5-2", 15.75),
    ("gpt-5-2-pro", 189.),
    ("gpt-5-3-codex", 15.75),
    ("gpt-5-4", 17.5),
    ("gpt-5-4-pro", 210.),
    ("gpt-5-5", 35.),
    ("gpt-5-5-pro", 210.),
    ("gpt-5-6-sol", 35.),
    ("gpt-6-sol", 12.),
    ("gpt-6-1-sol", 12.),
    ("gpt-6-2-sol", 12.),
    ("gpt-6-astra", 60.),
    ("gpt-6-2-astra", 48.),
    ("gpt-6-3-astra", 48.),
    // Copilot's own, until May 2027; then twice that, still the lowest there.
    ("mai-code-2-flash", 0.3),
    // Anthropic.
    ("claude-haiku-5-5", 0.6),
    ("claude-haiku-4-5", 6.),
    ("claude-sonnet-5", 12.),
    ("claude-sonnet-4", 18.),
    ("claude-opus-5", 30.),
    ("claude-opus-5-5", 24.),
    ("claude-opus-5-6", 24.),
    ("claude-opus-4", 30.),
    ("claude-fable-5", 60.),
    ("claude-fable-5-2", 48.),
    ("claude-mythos-5", 60.),
    ("claude-mythos-5-2", 48.),
    // Google.
    ("gemini-2-5-flash-lite", 0.5),
    ("gemini-3-1-flash-lite", 1.75),
    ("gemini-3-5-flash-lite", 2.8),
    ("gemini-3-flash-preview", 3.5),
    ("gemini-3-6-flash", 4.5),
    ("gemini-3-8-flash", 4.5),
    ("gemini-helium", 9.),
    ("gemini-4-hydrogen", 9.),
    ("gemini-3-1-pro", 14.),
    ("gemini-4-neon", 18.),
    ("gemini-4-carbon", 24.),
    // Mistral.
    ("ministral-3b", 0.2),
    ("ministral-8b", 0.3),
    ("mistral-5-nano", 0.405),
    ("mistral-5-0-nano", 0.405),
    ("mistral-small", 0.75),
    ("mistral-5-flash", 0.81),
    ("mistral-5-0-flash", 0.81),
    // DeepSeek.
    ("deepseek-flash", 0.75),
    ("deepseek-v4-flash", 0.75),
    ("deepseek-v4-pro", 2.64),
    // xAI.
    ("grok-4-3", 3.75),
    ("grok-4-20", 3.75),
    ("grok-4-5", 8.),
    ("grok-4-6", 8.),
    ("grok-4-7", 8.),
    // Groq.
    ("gpt-oss-20b", 0.53),
    ("gpt-oss-120b", 1.04),
    ("qwen3-8-27b", 4.8),
];
/// Families, for a model that isn't above: a guess on the high side, so a model whose price is
/// known goes first. Whole words only: "gemini" isn't a "mini".
const FAMILIES: &[(&[&str], f64)] = &[
    (&["pro", "astra", "opus", "max", "fable", "mythos"], 45.),
    (&["luna", "nano", "lite", "haiku", "ministral"], 3.),
    (&["mini", "flash", "small", "llama"], 5.),
    (&["auto", "terra"], 6.),
];
const UNKNOWN: f64 = 15.;

/// What a model costs, by its id: see [`PUBLISHED`].
pub(crate) fn price(id: &str) -> f64 {
    let id = id.rsplit('/').next().unwrap_or(id).replace('.', "-");
    let starts = |start: &str| {
        id.strip_prefix(start)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(['-', ':']))
    };
    let published = PUBLISHED.iter().filter(|(start, _)| starts(start));
    if let Some((_, price)) = published.max_by_key(|(start, _)| start.len()) {
        return *price;
    }
    let has = |words: &[&str]| id.split(['-', '_', ':']).any(|w| words.contains(&w));
    let family = FAMILIES.iter().find(|(words, _)| has(words));
    family.map_or(UNKNOWN, |(_, price)| *price)
}
/// A price as [`crate::Model::cost`] shows it.
pub(crate) fn level(price: f64) -> u8 {
    match price {
        p if p < 6. => 0,
        p if p < 12. => 1,
        p if p < 40. => 2,
        _ => 3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prices_follow_the_longest_start() {
        assert_eq!(price("claude-haiku-5.5"), price("claude-haiku-5-5"));
        assert_eq!(price("claude-haiku-4-5-20251001"), 6.);
        assert_eq!(price("gpt-5.4-nano"), 1.45);
        assert_eq!(price("gpt-5.4"), 17.5);
        assert_eq!(price("openai/gpt-oss-20b"), 0.53);
        assert_eq!(price("grok-4.20-0309-non-reasoning"), 3.75);
        // Not a longer number, such as gpt-6.2 for a gpt-6.25.
        assert_eq!(price("grok-4.35"), UNKNOWN);
    }
    #[test]
    fn a_new_model_never_passes_for_the_cheapest() {
        assert_eq!(price("gemini-5"), UNKNOWN);
        assert_eq!(price("sao10k/l3-lunaris-8b"), UNKNOWN);
        assert!(price("gpt-7-luna") > price("gpt-6-luna"));
        assert!(price("gpt-7-luna") < price("gpt-7-sol"));
        assert!(price("gemini-5-flash-lite") < price("gemini-5-pro"));
        assert_eq!([0.6, 6., 12., 48.].map(level), [0, 1, 2, 3]);
    }
}
