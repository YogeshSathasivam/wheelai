//! Reads what the built-in prompts really give, by a signed-in AI. Nothing here runs by itself.
use super::*;
use std::time::Instant;

/// Every built-in prompt on every message of a file, for judging the prompts side by side.
/// `WHEELAI_PROBE` names one AI, `WHEELAI_PROBE_MODEL` one of its models instead of the cheapest,
/// and `WHEELAI_PROBE_ACTIONS` some actions, as `expand,friendly`.
/// `WHEELAI_PROBE_FAST` asks for a model's faster answers, which use more of the plan.
/// `WHEELAI_PROBE_FILE` is an HTML file, read as an app's copy, or plain messages with a line of
/// `===` between them; without it, the samples below are used. Use text of your own making.
#[test]
#[ignore = "Sends samples using the signed-in accounts"]
fn live_probe() {
    let samples = [
        "hey can u send me the report by 5pm thx, i need it for the call tmrw",
        "Dear Ms Rao, I am writing to inform you that the invoice which was sent on 3 March has not \
         yet been paid, and we would be grateful if this matter could be looked into.",
        "// loop over users and skip the ones who's account is disabled, then save",
        "Hola equipo, mañana la reunión empieza a las 10 y necesitamos el informe antes.",
        "write me a blog post about remote work make it good and not too long",
        "Thanks for the update. I'll review the draft today and reply by Friday.",
    ];
    let var = |k: &str| std::env::var(k).ok();
    let file = var("WHEELAI_PROBE_FILE").map(|p| std::fs::read_to_string(p).unwrap());
    let (html, plain) = match &file {
        Some(f) if f.trim_start().starts_with('<') => (Some(f.as_str()), vec![]),
        Some(f) => (None, f.split("\n===\n").map(str::trim).collect()),
        None => (Some(tests::FORMATTED), samples.to_vec()),
    };
    let rich = html.map(|h| Rich::read(h).unwrap());
    let (only, actions) = (var("WHEELAI_PROBE"), var("WHEELAI_PROBE_ACTIONS"));
    let prefs = wheelai_core::Preferences::default();
    let cancel = AtomicBool::new(false);
    for kind in Kind::ALL {
        if only.as_deref().is_some_and(|o| o != kind.id()) {
            continue;
        }
        let Ok(account) = account(kind, &cancel) else {
            continue;
        };
        let model = match var("WHEELAI_PROBE_MODEL") {
            Some(id) => account
                .models
                .iter()
                .find(|m| m.id == id)
                .unwrap_or_else(|| {
                    let ids = account.models.iter().map(|m| (&m.id, m.cost));
                    panic!("Choose one of {:?}", ids.collect::<Vec<_>>())
                }),
            None => cheapest(&account.models).unwrap(),
        };
        let model = &Model {
            fast: model.fast && var("WHEELAI_PROBE_FAST").is_some(),
            ..model.clone()
        };
        for (id, _) in wheelai_core::DEFAULTS {
            if actions
                .as_ref()
                .is_some_and(|a| a.split(',').all(|a| a != id))
            {
                continue;
            }
            let instruction = prefs.instruction(id, "French").unwrap();
            let condense = wheelai_core::condenses(id);
            let texts = plain.iter().map(|t| (*t, None));
            for (text, rich) in texts.chain(rich.iter().map(|r| (r.text(), Some(r)))) {
                let start = Instant::now();
                let ask = || rewrite(kind, model, &instruction, text, rich, condense, &cancel);
                // An AI that asks for a pause gets one.
                let out = match ask() {
                    Err(e) if e.why == crate::Why::Busy => {
                        thread::sleep(Duration::from_secs(60));
                        ask()
                    }
                    out => out,
                };
                let count = |t: &str| t.split_whitespace().count();
                let (words, kept) = out.as_ref().map_or((0, false), |e| {
                    (count(&e.text), e.html.is_some() == rich.is_some())
                });
                eprintln!(
                    "## {kind:?} {} {id}: {} to {words} words, formatting kept {kept}, {:?}",
                    model.id,
                    count(text),
                    start.elapsed()
                );
                match out {
                    Ok(e) => eprintln!("{}\n", e.text),
                    Err(e) => eprintln!("REFUSED: {e}\n"),
                }
            }
        }
    }
    shutdown();
}

/// The model each connected AI would use by default, among those it offers. Sends no text.
#[test]
#[ignore = "Reads the models of the signed-in accounts"]
fn live_defaults() {
    let cancel = &AtomicBool::new(false);
    thread::scope(|t| {
        for kind in Kind::ALL {
            t.spawn(move || match account(kind, cancel) {
                Ok(a) => {
                    let of = a.models.iter().map(|m| (m.id.as_str(), m.cost));
                    let picked = cheapest(&a.models).map(|m| m.id.as_str());
                    eprintln!("{kind:?}: {picked:?} of {:?}", of.collect::<Vec<_>>())
                }
                Err(e) => eprintln!("{kind:?}: {e}"),
            });
        }
    });
    shutdown();
}
