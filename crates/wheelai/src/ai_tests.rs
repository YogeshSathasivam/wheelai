//! Tests of which AI runs an action, and of connecting one.
use super::*;
use crate::native_tests::scratch_state;

pub(crate) fn ready(model: &str, usage: Option<ai::Usage>) -> providers::Link {
    providers::Link::Ready(ai::Account {
        label: String::new(),
        models: vec![ai::Model {
            id: model.into(),
            name: model.into(),
            detail: String::new(),
            cost: 0,
            efforts: vec![],
            fast: false,
        }],
        usage,
    })
}
#[test]
fn tired_ais_wait_while_another_can_run() {
    use ai::Kind::{Codex, OpenRouter};
    let (mut s, _dir) = scratch_state();
    s.settings.ais = vec![
        wheelai_core::Ai::new(Codex.id()),
        wheelai_core::Ai::new(OpenRouter.id()),
    ];
    s.settings.free_first = false;
    let spent = ai::Usage {
        used: 100,
        resets_at: Some(ai::now() + 3600),
    };
    s.links[Codex.index()] = ready("gpt-6-luna", Some(spent));
    s.links[OpenRouter.index()] = ready("a/b:free", None);
    let kinds = |s: &State| {
        s.route()
            .unwrap()
            .into_iter()
            .map(|r| r.0)
            .collect::<Vec<_>>()
    };
    assert_eq!(kinds(&s), [OpenRouter]);
    // When every AI is tired, all are tried in the list's order.
    s.rest(OpenRouter, ai::Why::Busy);
    assert_eq!(kinds(&s), [Codex, OpenRouter]);
    // A window that has reset is usable again.
    let reset = ai::Usage {
        resets_at: Some(1),
        ..spent
    };
    s.links[Codex.index()] = ready("gpt-6-luna", Some(reset));
    assert_eq!(kinds(&s), [Codex]);
}
#[test]
fn codex_hurries_only_when_asked_to() {
    let (mut s, _dir) = scratch_state();
    s.settings.ais = vec![wheelai_core::Ai::new(ai::Kind::Codex.id())];
    s.links[ai::Kind::Codex.index()] = ready("gpt-6-luna", None);
    let asks = |s: &State| s.route().unwrap()[0].1.fast;
    // A model that offers no faster answers is never asked for them.
    s.settings.fast_codex = true;
    assert!(!s.can_hurry() && !asks(&s));
    if let providers::Link::Ready(a) = &mut s.links[ai::Kind::Codex.index()] {
        a.models[0].fast = true
    }
    assert!(s.can_hurry() && asks(&s));
    s.settings.fast_codex = false;
    assert!(s.can_hurry() && !asks(&s));
}
#[test]
fn the_anthropic_sign_in_stands_beside_the_key_and_leaves_it_alone() {
    use ai::Kind::{Anthropic, AnthropicSignIn};
    let (mut s, _dir) = scratch_state();
    s.settings.free_first = false;
    // `ant` isn't asked for anything until the sign-in is on the list.
    s.settings.ais = vec![wheelai_core::Ai::new(Anthropic.id())];
    assert!(s.looked_at(Anthropic) && !s.looked_at(AnthropicSignIn));
    s.settings.ais = vec![
        wheelai_core::Ai::new(AnthropicSignIn.id()),
        wheelai_core::Ai::new(Anthropic.id()),
    ];
    assert_eq!(s.looked_at(AnthropicSignIn), AnthropicSignIn.offered());
    let kinds = |s: &State| {
        s.route()
            .unwrap()
            .into_iter()
            .map(|r| r.0)
            .collect::<Vec<_>>()
    };
    // Signed out, it hands actions to the key below it.
    s.links[AnthropicSignIn.index()] =
        providers::Link::Failed(ai::Why::SignedOut.say("Sign in to Anthropic"));
    s.links[Anthropic.index()] = ready("claude-haiku-5-5", None);
    assert_eq!(kinds(&s), [Anthropic]);
    s.links[AnthropicSignIn.index()] = ready("claude-haiku-5-5", None);
    if AnthropicSignIn.offered() {
        assert_eq!(kinds(&s), [AnthropicSignIn, Anthropic]);
    } else {
        assert_eq!(s.listed(), [Anthropic]);
    }
    // Taking it off the list keeps the key entry as it was.
    s.remove_ai(AnthropicSignIn);
    assert_eq!(s.listed(), [Anthropic]);
    assert!(matches!(s.link(Anthropic), providers::Link::Ready(_)));
}
#[test]
fn an_ai_app_is_looked_at_only_once_its_on_the_list() {
    use ai::{Door, Kind};
    let (mut s, _dir) = scratch_state();
    s.settings.ais = vec![wheelai_core::Ai::new(Kind::OpenRouter.id())];
    for kind in Kind::ALL {
        assert_eq!(s.looked_at(kind), kind.door() != Door::App, "{kind:?}");
    }
    for kind in [Kind::Codex, Kind::Copilot, Kind::Antigravity] {
        s.settings.ais.push(wheelai_core::Ai::new(kind.id()));
        assert!(s.looked_at(kind), "{kind:?}");
    }
}
#[test]
fn a_reset_reads_in_hours_and_minutes() {
    use crate::ai_page::wait;
    let now = ai::now();
    assert_eq!(wait(now + 12_000), "3 h 20 min");
    assert_eq!(wait(now + 90), "2 min");
    assert_eq!(wait(now.saturating_sub(5)), "1 min");
}
#[test]
fn the_clearest_failure_is_shown() {
    use ai::Kind::{Codex, OpenRouter};
    use providers::last_word;
    let busy = ai::Why::Busy.say("OpenRouter is busy. Try again soon.");
    let limit = ai::Why::Limit.say("Codex usage limit reached. Try again later.");
    assert_eq!(last_word(&[(Codex, limit), (OpenRouter, busy)]), busy);
    let sign = ai::Why::SignedOut.say("Sign in to OpenRouter");
    assert_eq!(last_word(&[(OpenRouter, sign), (Codex, limit)]), sign);
    let kept = "Important details changed. Original kept.".into();
    assert_eq!(last_word(&[(OpenRouter, busy), (Codex, kept)]), kept);
}
/// Checking one AI's key takes seconds; another AI's box opened meanwhile keeps what's typed.
#[test]
fn a_key_check_leaves_another_ais_box_alone() {
    use ai::Kind::{Groq, Mistral, OpenAi};
    let (mut s, _dir) = scratch_state();
    s.settings.ais = [Groq, Mistral, OpenAi]
        .map(|k| wheelai_core::Ai::new(k.id()))
        .into();
    let begin = |s: &mut State, kind| {
        s.ask_key(kind);
        let mine = s.begin(kind);
        s.key.check = Some(mine.clone());
        mine
    };
    let account = || match ready("a", None) {
        providers::Link::Ready(a) => Ok(a),
        _ => unreachable!(),
    };
    let first = begin(&mut s, Groq);
    s.ask_key(Mistral);
    s.key.address = TextEdit::new("typed");
    s.key_checked(Groq, &first, account());
    assert!(matches!(s.link(Groq), providers::Link::Ready(_)));
    assert_eq!(s.key.kind, Some(Mistral));
    assert_eq!(s.key.address.text, "typed");
    // A refusal doesn't show under the wrong AI either, nor end that one's own check.
    let second = begin(&mut s, OpenAi);
    s.key_checked(
        Mistral,
        &first,
        Err(ai::Why::KeyRefused.say("Mistral's key was refused")),
    );
    assert!(s.key.error.is_none() && s.key.check.is_some());
    s.key_checked(
        OpenAi,
        &second,
        Err(ai::Why::KeyRefused.say("OpenAI's key was refused")),
    );
    assert!(s.key.error.is_some() && s.key.check.is_none());
    let third = begin(&mut s, OpenAi);
    s.key_checked(OpenAi, &third, account());
    assert_eq!(s.key.kind, None);
}
/// The model someone chose can stop being free while WheelAI runs for weeks.
#[test]
fn a_chosen_model_that_stops_being_free_gives_way_to_auto() {
    let free = ai::Kind::OpenRouter;
    let (mut s, _dir) = scratch_state();
    s.change(|p| {
        p.ais = vec![wheelai_core::Ai::new(free.id())];
        p.ais[0].model = "a/chosen:free".into()
    });
    let uses = |s: &State| s.route().unwrap()[0].1.id.clone();
    let offers = |s: &mut State, ids: &[&str]| {
        let mut link = ready(ids[0], None);
        if let providers::Link::Ready(a) = &mut link {
            let one = a.models[0].clone();
            let named = |id: &&str| ai::Model {
                id: id.to_string(),
                ..one.clone()
            };
            a.models = ids.iter().map(named).collect()
        }
        s.links[free.index()] = link
    };
    offers(&mut s, &["a/first:free", "a/chosen:free"]);
    assert_eq!((uses(&s).as_str(), s.picks(free)), ("a/chosen:free", false));
    offers(&mut s, &["a/first:free", "a/other:free"]);
    assert_eq!((uses(&s).as_str(), s.picks(free)), ("a/first:free", true));
    // Free again, the choice comes back by itself.
    offers(&mut s, &["a/first:free", "a/chosen:free"]);
    assert_eq!(uses(&s), "a/chosen:free");
    // The list is due once a day, and only for someone using it.
    let now = ai::now();
    s.free_read = now;
    assert!(!s.free_due(now + ai::DAY - 1) && s.free_due(now + ai::DAY));
    s.settings.ais.clear();
    assert!(!s.free_due(now + ai::DAY));
}
