use super::*;
use rune::{
    Cx, El, ScrollSpec, col, row, text, text_input,
    tok::{self, Theme, type_},
};
pub fn theme(s: &State, cx: &Cx<State>) -> Theme {
    tok::theme(match s.settings.appearance.as_str() {
        "Dark" => true,
        "Light" => false,
        _ => cx.system_dark(),
    })
}
pub fn line() -> El {
    row().gap(8.).center_y()
}
pub fn label(t: Theme, name: impl Into<String>) -> El {
    text(name.into()).font(type_::BODY).color(t.text)
}
pub fn note(t: Theme, name: impl Into<String>) -> El {
    text(name.into()).font(type_::LABEL).color(t.text_secondary)
}
pub fn title(t: Theme, name: &str) -> El {
    text(name.to_string()).font(type_::TITLE).color(t.text)
}
pub fn button(t: Theme, name: impl Into<String>, f: impl Fn(&mut State) + 'static) -> El {
    let name = name.into();
    let accent = tok::accent(0, true);
    row()
        .role("button")
        .label(name.clone())
        .focusable(true)
        .center()
        .h(30.)
        .px(10.)
        .radius(7.)
        .fill(t.card)
        .hover(accent.alpha(0.16))
        .border(1., t.card_border)
        .on_press(f)
        .child(label(t, name))
}
pub fn input(
    t: Theme,
    key: &'static str,
    value: &TextEdit,
    edit: fn(&mut State) -> &mut TextEdit,
) -> El {
    row()
        .h(36.)
        .w_full()
        .px(9.)
        .radius(7.)
        .fill(t.card)
        .border(1., t.card_border)
        .center_y()
        .child(
            text_input(value, type_::BODY)
                .key(key)
                .label(key)
                .placeholder(key, t.text_secondary)
                .color(t.text)
                .on_edit(edit),
        )
}
fn page(t: Theme, name: &str) -> El {
    col().gap(12.).child(title(t, name))
}
fn nav(s: &State, t: Theme) -> El {
    let mut bar = col()
        .w(154.)
        .gap(8.)
        .child(title(t, "wheelai"))
        .child(note(t, "Your AI, one action away."));
    for (tab, name) in [
        (Tab::Start, "Practice"),
        (Tab::General, "General"),
        (Tab::Actions, "Actions"),
        (Tab::Connection, "AI connection"),
        (Tab::Privacy, "Privacy"),
        (Tab::About, "About"),
    ] {
        let mut b = button(t, name, move |s| {
            if s.demo {
                s.cancel()
            }
            s.tab = tab;
            s.status.clear()
        });
        if s.tab == tab {
            b = b.fill(tok::accent(0, true).alpha(0.22)).border(0., t.bg)
        }
        bar = bar.child(b.key(name));
    }
    bar.child(button(t, "Keyboard Shortcuts", State::open_keys))
        .child(button(
            t,
            if s.paused { "Resume" } else { "Pause" },
            State::toggle_pause,
        ))
}
pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = theme(s, cx);
    let body = match s.tab {
        Tab::Start => welcome(s, t),
        Tab::General => general(s, t),
        Tab::Actions => actions(s, t),
        Tab::Connection => connection(s, t),
        Tab::Privacy => privacy(s, t),
        Tab::About => page(t, "WheelAI  0.1.0")
            .child(label(t, "Private development build • Rune + Rust"))
            .child(note(
                t,
                "No automatic updates. Install only verified builds.",
            ))
            .child(note(
                t,
                "For help, see the local README and compatibility guide.",
            ))
            .child(button(t, "Quit WheelAI", |s| {
                s.cancel();
                s.handle().quit()
            })),
    };
    let content = col()
        .grow(1.)
        .gap(10.)
        .child(
            body.key(format!("tab-{}", s.tab as u8))
                .scroll(ScrollSpec::default())
                .grow(1.)
                .min_h(0.),
        )
        .child(note(t, &s.status));
    row()
        .w_full()
        .h_full()
        .px(22.)
        .py(22.)
        .gap(24.)
        .fill(t.bg)
        .child(nav(s, t))
        .child(content)
}
fn welcome(s: &State, t: Theme) -> El {
    let mut view = page(t, "Try WheelAI")
        .child(label(
            t,
            "WheelAI is free. Codex uses your existing plan and limits.",
        ))
        .child(note(
            t,
            "Practice sends only the fixed sample to Codex in the cloud.",
        ))
        .child(note(t, ai::BLOCKED))
        .child(label(t, &s.health))
        .child(label(
            t,
            if wheelai_platform::trusted() {
                "Accessibility available"
            } else {
                "Accessibility required for external selections"
            },
        ))
        .child(button(t, "Permissions and exclusions", |s| {
            s.tab = Tab::Privacy
        }))
        .child(title(t, "Quick Rephrase"))
        .child(note(
            t,
            "Select the whole sample and double-tap Right Shift.",
        ))
        .child(note(t, "Control + Shift + Space opens the wheel."))
        .child(
            text_input(&s.practice, type_::BODY)
                .padding(12.)
                .radius(9.)
                .fill(t.card)
                .border(1., t.card_border)
                .key("practice")
                .label("Practice draft")
                .color(t.text)
                .min_h(74.)
                .on_edit(|s: &mut State| &mut s.practice),
        );
    let controls = if s.job.is_some() {
        button(t, "Cancel", State::cancel)
    } else if s.undo_demo.is_some() {
        button(t, "Undo", State::restore)
    } else {
        button(t, "Run sample", State::sample).fill(tok::accent(0, true).alpha(0.28))
    };
    view = view.child(
        line()
            .child(controls)
            .child(
                row()
                    .h(30.)
                    .px(8.)
                    .radius(7.)
                    .fill(t.card)
                    .role("button")
                    .label("Select sample")
                    .focusable(true)
                    .on_press(|s: &mut State, tx: &mut rune::Tx| {
                        tx.focus("practice", true);
                        s.practice.set_selection(0, s.practice.text.len())
                    })
                    .child(label(t, "Select sample"))
                    .center(),
            )
            .child(button(t, "Reset sample", |s| {
                s.cancel();
                s.practice = TextEdit::new(ai::SAMPLE)
            }))
            .child(button(t, "Try wheel", |s| {
                if s.job.is_none() && !s.paused {
                    s.cancel();
                    s.demo = true;
                    s.wheel()
                }
            })),
    );
    if !s.settings.onboarding_done {
        view = view.child(button(t, "Enable shortcuts and finish setup", |s| {
            s.change(|p| p.onboarding_done = true);
            if s.settings.onboarding_done {
                s.tab = Tab::General;
                s.handle().hide()
            }
        }))
    }
    view
}
fn connection(s: &State, t: Theme) -> El {
    page(t, "AI connection")
        .child(label(t, &s.health))
        .child(note(
            t,
            "Use the official Codex CLI to sign in. WheelAI stores no credentials.",
        ))
        .child(note(t, ai::BLOCKED))
        .child(label(
            t,
            "The test sends a fixed sample and may use your quota.",
        ))
        .child(
            line()
                .child(button(t, "Check again", State::health))
                .child(if s.job.is_some() {
                    button(t, "Cancel", State::cancel)
                } else {
                    button(t, "Test with sample", |s| {
                        s.tab = Tab::Start;
                        s.sample()
                    })
                }),
        )
}
fn general(s: &State, t: Theme) -> El {
    let p = &s.settings;
    let mut styles = line();
    for name in ["System", "Light", "Dark"] {
        styles = styles.child(button(t, name, move |s| {
            s.change(|p| p.appearance = name.into())
        }))
    }
    page(t, "General")
        .child(label(t, format!("Appearance · {}", p.appearance)))
        .child(styles)
        .child(button(
            t,
            if p.login {
                "Disable launch at login"
            } else {
                "Launch at login"
            },
            |s| s.change(|p| p.login = !p.login),
        ))
        .child(button(
            t,
            if p.list {
                "Use radial menu"
            } else {
                "Use accessible list"
            },
            |s| s.change(|p| p.list = !p.list),
        ))
        .child(button(
            t,
            if p.floating {
                "Disable floating button"
            } else {
                "Enable floating button in TextEdit"
            },
            |s| s.change(|p| p.floating = !p.floating),
        ))
        .child(
            line()
                .child(label(t, format!("Selection delay   {} ms", p.delay_ms)))
                .child(button(t, "−", |s| {
                    s.change(|p| p.delay_ms = (p.delay_ms - 50).max(100))
                }))
                .child(button(t, "+", |s| {
                    s.change(|p| p.delay_ms = (p.delay_ms + 50).min(2000))
                })),
        )
        .child(
            line()
                .child(label(t, format!("Undo   {} seconds", p.undo_seconds)))
                .child(button(t, "−", |s| {
                    s.change(|p| p.undo_seconds = (p.undo_seconds - 1).max(3))
                }))
                .child(button(t, "+", |s| {
                    s.change(|p| p.undo_seconds = (p.undo_seconds + 1).min(30))
                })),
        )
        .child(label(t, "Translation language · leave blank to ask"))
        .child(input(t, "Language", &s.language, |s| &mut s.language))
        .child(note(
            t,
            ai::LANGUAGES
                .iter()
                .filter(|v| {
                    v.to_lowercase()
                        .contains(&s.language.text.trim().to_lowercase())
                })
                .copied()
                .take(6)
                .collect::<Vec<_>>()
                .join(" · "),
        ))
        .child(button(t, "Save language", |s| {
            let l = s.language.text.trim().to_string();
            if l.is_empty() || ai::LANGUAGES.iter().any(|v| v.eq_ignore_ascii_case(&l)) {
                s.change(|p| p.language = l)
            } else {
                s.status = "Choose a listed language".into()
            }
        }))
}
fn privacy(s: &State, t: Theme) -> El {
    let mut v = page(t, "Privacy")
        .child(label(
            t,
            "Accessibility identifies and verifies the selected range.",
        ))
        .child(note(
            t,
            "No draft history, clipboard monitoring or content analytics.",
        ))
        .child(note(t, "Only use approved accounts for work content."));
    #[cfg(target_os = "macos")]
    {
        v = v.child(button(t, "Open Accessibility Settings", |_| {
            let _ = std::process::Command::new("/usr/bin/open")
                .arg(
                    "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
                )
                .spawn();
        }));
    }
    v = v
        .child(label(t, "Excluded app name or bundle identifier"))
        .child(input(t, "Excluded app", &s.exclusion, |s| &mut s.exclusion))
        .child(button(t, "Exclude application", |s| {
            let name = s.exclusion.text.trim().to_string();
            s.change(|p| {
                if !p.excluded.contains(&name) {
                    p.excluded.push(name)
                }
            });
            s.exclusion = TextEdit::new("")
        }));
    for (i, e) in s.settings.excluded.iter().enumerate() {
        v = v.child(
            line()
                .child(label(t, e))
                .child(button(t, "Remove", move |s| {
                    s.change(|p| {
                        p.excluded.remove(i);
                    })
                })),
        )
    }
    v.child(button(t, "Reset local preferences…", |s| {
        if s.status == "Click reset again to confirm" {
            s.cancel();
            s.change(|p| *p = Preferences::default());
            s.tab = Tab::Start;
            s.language = TextEdit::new("")
        } else {
            s.status = "Click reset again to confirm".into()
        }
    }))
}
fn actions(s: &State, t: Theme) -> El {
    let mut v = page(t, "Action library").child(label(
        t,
        "Select a wheel position, then choose an action to pin.",
    ));
    let mut slots = line();
    for i in 0..8 {
        slots = slots.child(button(t, format!("{}", i + 1), move |s| s.slot = i))
    }
    v = v.child(slots).child(note(
        t,
        format!(
            "Position {} · {}",
            s.slot + 1,
            s.settings.name(&s.settings.wheel[s.slot])
        ),
    ));
    v = v
        .child(input(t, "Action name", &s.name, |s| &mut s.name))
        .child(input(t, "Instruction", &s.instruction, |s| {
            &mut s.instruction
        }))
        .child(button(
            t,
            if s.editing.is_some() {
                "Update action"
            } else {
                "Save custom action"
            },
            save_action,
        ));
    for (id, name) in s.settings.actions().into_iter().skip(2) {
        let b = button(t, "Pin", move |s| {
            let slot = s.slot;
            s.change(|p| {
                if let Some(old) = p.wheel.iter().position(|v| v == &id) {
                    p.wheel.swap(old, slot)
                } else {
                    p.wheel[slot] = id.clone()
                }
            })
        });
        v = v.child(line().child(label(t, name).grow(1.)).child(b))
    }
    for (i, a) in s.settings.saved.iter().enumerate() {
        let row = line()
            .child(label(t, &a.name).grow(1.))
            .child(button(t, "Edit", move |s| {
                let a = &s.settings.saved[i];
                s.name = TextEdit::new(&a.name);
                s.instruction = TextEdit::new(&a.instruction);
                s.editing = Some(a.id.clone())
            }))
            .child(button(t, "↑", move |s| {
                s.change(|p| p.saved.swap(i, i.saturating_sub(1)))
            }))
            .child(button(
                t,
                if a.enabled { "Disable" } else { "Enable" },
                move |s| {
                    s.change(|p| {
                        let a = &mut p.saved[i];
                        a.enabled = !a.enabled;
                        if !a.enabled {
                            let id = a.id.clone();
                            p.unpin(&id)
                        }
                    })
                },
            ))
            .child(button(t, "Delete", move |s| {
                let confirm = format!("Confirm deletion of {}", s.settings.saved[i].name);
                if s.status == confirm {
                    s.change(|p| {
                        let a = p.saved.remove(i);
                        p.unpin(&a.id)
                    });
                    s.editing = None
                } else {
                    s.status = confirm
                }
            }));
        v = v.child(row)
    }
    v
}
fn save_action(s: &mut State) {
    let id = s.editing.clone().unwrap_or_else(|| {
        format!(
            "user-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        )
    });
    let name = s.name.text.trim().to_string();
    let instruction = s.instruction.text.trim().to_string();
    s.change(|p| {
        if let Some(a) = p.saved.iter_mut().find(|a| a.id == id) {
            a.name = name;
            a.instruction = instruction
        } else {
            p.saved.push(wheelai_core::Saved {
                id,
                name,
                instruction,
                enabled: true,
            })
        }
    });
    if s.status == "Saved" {
        s.editing = None;
        s.name = TextEdit::new("");
        s.instruction = TextEdit::new("")
    }
}
