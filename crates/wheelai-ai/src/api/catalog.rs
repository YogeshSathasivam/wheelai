//! Which of a provider's models WheelAI offers: the ones that can rewrite text with a JSON
//! answer, read from the provider's own list, or a fixed list where the provider has none.
use crate::{Kind, Model, cost};
use serde_json::Value;

/// Whether this model can rewrite text with a strict JSON answer, by its id.
fn offered(kind: Kind, id: &str) -> bool {
    let has = |words: &[&str]| words.iter().any(|w| id.contains(w));
    match kind {
        Kind::Groq => !has(&[
            "whisper", "tts", "guard", "orpheus", "playai", "distil", "compound",
        ]),
        Kind::Gemini => {
            id.starts_with("gemini")
                && !has(&[
                    "embedding",
                    "image",
                    "tts",
                    "live",
                    "audio",
                    "robotics",
                    "computer-use",
                ])
        }
        Kind::OpenAi => {
            id.starts_with("gpt-")
                && !id.starts_with("gpt-3")
                && id != "gpt-4"
                && !id.starts_with("gpt-4-")
                && !has(&[
                    "audio",
                    "realtime",
                    "image",
                    "transcribe",
                    "tts",
                    "search",
                    "instruct",
                    "codex",
                ])
        }
        Kind::Anthropic => id.starts_with("claude-") && !has(&["claude-2", "claude-3"]),
        Kind::Mistral => !has(&[
            "embed",
            "ocr",
            "moderation",
            "voxtral",
            "transcribe",
            "codestral",
            "devstral",
        ]),
        Kind::DeepSeek => id.starts_with("deepseek"),
        Kind::Xai => {
            id.starts_with("grok")
                && !has(&[
                    "imagine",
                    "image",
                    "video",
                    "voice",
                    "vision",
                    "multi-agent",
                ])
        }
        Kind::Compatible => !has(&[
            "embed",
            "whisper",
            "tts",
            "image",
            "rerank",
            "moderation",
            "guard",
            "audio",
            "transcribe",
        ]),
        _ => true,
    }
}
/// Models that take a strict JSON Schema for the answer; others are asked for plain JSON.
pub(super) fn strict(kind: Kind, id: &str) -> bool {
    match kind {
        Kind::Groq => matches!(id, "openai/gpt-oss-20b" | "openai/gpt-oss-120b"),
        Kind::DeepSeek | Kind::Cloudflare | Kind::Compatible => false,
        _ => true,
    }
}
/// Workers AI models that keep to a JSON answer, best first, by the ids WheelAI keeps without
/// their leading `@`.
pub(super) const WORKERS: [(&str, &str); 4] = [
    ("cf/meta/llama-3.3-70b-instruct-fp8-fast", "Llama 3.3 70B"),
    ("cf/meta/llama-3.1-8b-instruct", "Llama 3.1 8B"),
    ("cf/meta/llama-3-8b-instruct", "Llama 3 8B"),
    ("hf/nousresearch/hermes-2-pro-mistral-7b", "Hermes 2 Pro 7B"),
];
/// The Workers AI models this account offers, from Cloudflare's model search. All of them when
/// the search lists none the way WheelAI expects.
fn workers(list: &Value) -> Vec<Model> {
    let listed: Vec<&str> = list["result"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m["name"].as_str()?.strip_prefix('@'))
        .collect();
    WORKERS
        .iter()
        .filter(|(id, _)| listed.is_empty() || listed.contains(id))
        .map(|(id, name)| Model {
            id: id.to_string(),
            name: name.to_string(),
            detail: "Free daily allowance".into(),
            cost: 0,
            efforts: vec![],
            fast: false,
        })
        .collect()
}
/// The models this key can use, from the provider's own list.
pub(super) fn models(kind: Kind, list: &Value) -> Vec<Model> {
    if kind == Kind::Cloudflare {
        return workers(list);
    }
    let Some(data) = list["data"].as_array() else {
        return vec![];
    };
    let mut models: Vec<(f64, Model)> = data
        .iter()
        .filter_map(|m| {
            let id = m["id"].as_str()?;
            let id = id.strip_prefix("models/").unwrap_or(id);
            if !wheelai_core::model_id(id) || id.is_empty() || !offered(kind, id) {
                return None;
            }
            // Mistral says which models chat and which are retiring.
            if m["capabilities"]["completion_chat"] == false || !m["deprecation"].is_null() {
                return None;
            }
            let name = m["display_name"]
                .as_str()
                .or(m["name"].as_str())
                .filter(|n| !n.is_empty() && n.len() <= 80)
                .unwrap_or(id);
            let mut model = Model {
                id: id.into(),
                name: name.into(),
                detail: String::new(),
                cost: cost(id),
                efforts: vec![],
                fast: false,
            };
            let mut price = 0.;
            if kind == Kind::OpenRouter {
                let text = |v: &Value| v.as_array().is_none_or(|a| a.iter().any(|x| x == "text"));
                let params = m["supported_parameters"].as_array()?;
                if !params.iter().any(|p| p == "structured_outputs")
                    || !text(&m["architecture"]["input_modalities"])
                    || !text(&m["architecture"]["output_modalities"])
                {
                    return None;
                }
                // Dollars per million tokens sent.
                price = m["pricing"]["prompt"].as_str()?.parse::<f64>().ok()? * 1e6;
                if price < 0. {
                    return None;
                }
                model.cost = match price {
                    p if p < 1. => 0,
                    p if p < 5. => 1,
                    p if p < 15. => 2,
                    _ => 3,
                };
                model.detail = if id.ends_with(":free") {
                    "Free".into()
                } else {
                    format!("${price:.2} per million tokens sent")
                };
            } else if kind == Kind::Groq {
                model.cost = u8::from(id.contains("120b") || id.contains("70b"));
            }
            Some((price, model))
        })
        .collect();
    // OpenRouter offers hundreds: free ones first, then the cheapest.
    if kind == Kind::OpenRouter {
        models.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    // Mistral lists a model once under each of its names; one is enough.
    let mut seen = std::collections::HashSet::new();
    models.retain(|(_, m)| seen.insert(m.name.clone()));
    // A page's worth from the lists that can run to hundreds.
    if matches!(kind, Kind::OpenRouter | Kind::Compatible) {
        models.truncate(60);
    }
    models.into_iter().map(|(_, m)| m).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn catalogs() {
        let list = json!({"data": [
            {"id": "gpt-6-luna"}, {"id": "gpt-4"}, {"id": "gpt-6-audio"}, {"id": "dall-e-3"},
            {"id": "gpt-6.3-astra"}, {"id": "gpt-6-luna\" --x"}
        ]});
        let ids: Vec<_> = models(Kind::OpenAi, &list)
            .into_iter()
            .map(|m| m.id)
            .collect();
        assert_eq!(ids, ["gpt-6-luna", "gpt-6.3-astra"]);
        let list = json!({"data": [
            {"id": "models/gemini-4-flash"}, {"id": "models/gemini-embedding-2"}
        ]});
        assert_eq!(models(Kind::Gemini, &list)[0].id, "gemini-4-flash");
        let list = json!({"data": [
            {"id": "claude-haiku-5-5", "display_name": "Claude Haiku 5.5"},
            {"id": "claude-3-haiku-20240307"}
        ]});
        let m = models(Kind::Anthropic, &list);
        assert_eq!(
            (m.len(), m[0].name.as_str(), m[0].cost),
            (1, "Claude Haiku 5.5", 0)
        );
        let list = json!({"data": [
            {"id": "openai/gpt-oss-120b", "supported_parameters": ["structured_outputs"],
             "pricing": {"prompt": "0.0000001"}},
            {"id": "qwen/qwen3.8-27b:free", "name": "Qwen 3.8 (free)",
             "supported_parameters": ["structured_outputs", "response_format"],
             "architecture": {"input_modalities": ["text"], "output_modalities": ["text"]},
             "pricing": {"prompt": "0"}},
            {"id": "x/image:free", "supported_parameters": ["structured_outputs"],
             "architecture": {"output_modalities": ["image"]}, "pricing": {"prompt": "0"}},
            {"id": "x/loose", "supported_parameters": ["response_format"],
             "pricing": {"prompt": "0"}}
        ]});
        let m = models(Kind::OpenRouter, &list);
        let ids: Vec<_> = m.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["qwen/qwen3.8-27b:free", "openai/gpt-oss-120b"]);
        assert_eq!(m[0].detail, "Free");
        assert_eq!(Kind::OpenRouter.billing(&m[0].id), crate::Billing::Free);
        assert_eq!(crate::cheapest(&m).unwrap().id, "qwen/qwen3.8-27b:free");
        let list = json!({"data": [
            {"id": "mistral-small-latest", "name": "mistral-small-2506",
             "capabilities": {"completion_chat": true}},
            {"id": "mistral-small-2506", "name": "mistral-small-2506",
             "capabilities": {"completion_chat": true}},
            {"id": "mistral-embed", "capabilities": {"completion_chat": false}},
            {"id": "mistral-tiny-2312", "capabilities": {"completion_chat": true},
             "deprecation": "2026-01-01"},
            {"id": "codestral-latest", "capabilities": {"completion_chat": true}}
        ]});
        let ids: Vec<_> = models(Kind::Mistral, &list)
            .into_iter()
            .map(|m| m.id)
            .collect();
        assert_eq!(ids, ["mistral-small-latest"]);
        let list = json!({"data": [
            {"id": "grok-4.7"}, {"id": "grok-imagine-image-2.0"}, {"id": "grok-voice-3.0"},
            {"id": "grok-4.20-multi-agent-0309"}
        ]});
        assert_eq!(models(Kind::Xai, &list).len(), 1);
        let list = json!({"data": [{"id": "deepseek-flash"}, {"id": "deepseek-v4-pro"}]});
        let m = models(Kind::DeepSeek, &list);
        assert_eq!(crate::cheapest(&m).unwrap().id, "deepseek-flash");
    }
    #[test]
    fn services_list_their_own() {
        let list =
            json!({"result": [{"name": "@cf/meta/llama-3.1-8b-instruct"}, {"name": "@cf/x/y"}]});
        let m = models(Kind::Cloudflare, &list);
        assert_eq!(
            (m.len(), m[0].id.as_str()),
            (1, "cf/meta/llama-3.1-8b-instruct")
        );
        let all = models(Kind::Cloudflare, &json!({"result": []}));
        assert_eq!(crate::cheapest(&all).unwrap().id, WORKERS[0].0);
        let list = json!({"data": [
            {"id": "Org/Model-7B"}, {"id": "text-embedding-3"}, {"id": "whisper-1"}, {"id": "bad id"}
        ]});
        let ids: Vec<_> = models(Kind::Compatible, &list)
            .into_iter()
            .map(|m| m.id)
            .collect();
        assert_eq!(ids, ["Org/Model-7B"]);
    }
}
