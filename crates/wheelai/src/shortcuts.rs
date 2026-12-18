use super::*;
use crate::views::*;
use rune::{Cx, DoublePress, El, Key, KeyEvent, ScrollSpec, Shortcut, ShortcutModifier, Tx, col};
use wheelai_core::{Binding, Check};

pub struct Editor {
    search: TextEdit,
    active: Option<String>,
    candidate: String,
    test: bool,
    deadline: Option<Instant>,
    conflict: bool,
    old: Option<String>,
}
impl Editor {
    pub fn busy(&self) -> bool {
        self.active.is_some() || self.test
    }
}
impl Default for Editor {
    fn default() -> Self {
        Self {
            search: TextEdit::new(""),
            active: None,
            candidate: String::new(),
            test: false,
            deadline: None,
            conflict: false,
            old: None,
        }
    }
}
const MODS: [&str; 8] = [
    "right_shift",
    "left_shift",
    "left_ctrl",
    "right_ctrl",
    "left_alt",
    "right_alt",
    "left_super",
    "right_super",
];
fn show(key: &str) -> String {
    if let Some(m) = key.strip_prefix("double:") {
        return format!(
            "{} × 2",
            m.split('_')
                .map(|word| word
                    .get(..1)
                    .map(|head| format!("{}{}", head.to_uppercase(), &word[1..]))
                    .unwrap_or_default())
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
    if cfg!(target_os = "macos") {
        key.replace("ctrl", "⌃")
            .replace("alt", "⌥")
            .replace("shift", "⇧")
            .replace("super", "⌘")
            .replace('+', " ")
    } else {
        key.to_uppercase()
    }
}
fn chord(key: &str) -> Check<Shortcut> {
    let k: Shortcut = key.parse().map_err(|_| "Invalid key combination")?;
    k.require_modifier().map_err(|_| "Include a modifier")?;
    if k.to_string() != key || k.mods & 11 == 0 {
        return Err("Use Control, Alt or Command with a key");
    }
    Ok(k)
}
impl State {
    fn register(&mut self, p: &Preferences, record: bool) -> Check<()> {
        let h = self.handle();
        for id in self.registered.drain(..) {
            h.unregister_shortcut(id)
                .map_err(|_| "Could not release shortcut")?
        }
        let mut keys: Vec<_> = p
            .bindings
            .iter()
            .filter(|b| b.enabled)
            .map(|b| b.key.clone())
            .collect();
        if record {
            for m in MODS {
                let key = format!("double:{m}");
                if !keys.contains(&key) {
                    keys.push(key)
                }
            }
        }
        for key in keys {
            let k = key.clone();
            let handler = move |s: &mut State, _: &mut Tx| s.dispatch(&k);
            let result = if let Some(m) = key.strip_prefix("double:") {
                if !MODS.contains(&m) {
                    return Err("Choose a left or right modifier");
                }
                let modifier: ShortcutModifier = m.parse().map_err(|_| "Unknown modifier")?;
                h.register_double_press(
                    DoublePress::new(modifier).within(Duration::from_millis(p.tap_ms)),
                    handler,
                )
            } else {
                h.register_shortcut(chord(&key)?, handler)
            };
            self.registered.push(
                result.map_err(|_| "Shortcut unavailable. Check permissions or choose another.")?,
            );
        }
        Ok(())
    }
    pub fn install(&mut self, p: &Preferences) -> Check<()> {
        if let Err(err) = self.register(p, false) {
            let existing = self.settings.clone();
            if self.register(&existing, false).is_err() {
                return Err("Shortcut unavailable. Check system conflicts and permissions.");
            }
            return Err(err);
        }
        Ok(())
    }
    pub fn dispatch(&mut self, key: &str) {
        if self.editor.active.is_some() {
            self.editor.candidate = key.to_string();
            self.editor.conflict = false;
            return;
        }
        if self.editor.test {
            self.status = format!("Recognized  {}", show(key));
            return;
        }
        let Some(b) = self
            .settings
            .bindings
            .iter()
            .find(|b| b.key == key && b.enabled)
        else {
            return;
        };
        let id = b.action.clone();
        if id == "pause" {
            self.toggle_pause();
            return;
        }
        if self.paused || self.job.is_some() {
            return;
        }
        if self.tab == Tab::Start && self.practice.focused && self.practice.selected() == ai::SAMPLE
        {
            self.demo = true;
            if id == "wheel" {
                self.wheel()
            } else {
                self.run(&id, "")
            }
            return;
        }
        if !self.settings.onboarding_done {
            self.status = format!("Recognized {}. Select the full practice draft.", show(key));
            return;
        }
        self.activate(&id)
    }
    fn begin_record(&mut self, id: String, old: Option<String>) {
        self.cancel();
        self.editor = Editor {
            active: Some(id),
            old,
            deadline: Some(Instant::now() + Duration::from_secs(30)),
            ..Default::default()
        };
        if let Err(e) = self.register(&self.settings.clone(), true) {
            self.end_recording();
            self.status = e.into()
        }
    }
    pub fn end_recording(&mut self) {
        let active = self.editor.active.is_some();
        self.editor = Editor::default();
        if active && let Err(e) = self.install(&self.settings.clone()) {
            self.status = e.into()
        }
    }
    pub fn recording_timeout(&mut self) -> bool {
        if self.editor.deadline.is_some_and(|t| Instant::now() >= t) {
            self.end_recording();
            self.status = "Shortcut session ended".into();
            return true;
        }
        false
    }
    fn save_key(&mut self) {
        let Some(action) = self.editor.active.clone() else {
            return;
        };
        let key = self.editor.candidate.clone();
        if key.is_empty() {
            self.status = "Press a shortcut first".into();
            return;
        }
        if let Some(b) = self.settings.bindings.iter().find(|b| b.key == key)
            && b.action != action
            && !self.editor.conflict
        {
            self.status = format!("Already assigned to {}", self.settings.name(&b.action));
            self.editor.conflict = true;
            return;
        }
        let old = self.editor.old.clone();
        self.end_recording();
        self.change(|p| {
            p.bindings
                .retain(|b| b.key != key && Some(&b.key) != old.as_ref());
            p.bindings.push(Binding {
                action,
                key,
                enabled: true,
            })
        });
    }
}
pub fn record_key(s: &mut State, e: &KeyEvent, _: &mut Tx) -> bool {
    if s.editor.active.is_none() && !s.editor.test {
        return false;
    }
    if e.key == Key::Escape {
        s.end_recording();
        return true;
    }
    if s.editor.test {
        return false;
    }
    let key = match &e.key {
        Key::Command(c) => c.to_string(),
        Key::Text(x) if x == " " => "space".into(),
        Key::Text(x) => x.to_lowercase(),
        Key::Function(n) => format!("f{n}"),
        _ => return false,
    };
    let mut names = vec![];
    for (enabled, name) in [
        (e.mods.ctrl, "ctrl"),
        (e.mods.alt, "alt"),
        (e.mods.shift, "shift"),
        (e.mods.logo, "super"),
    ] {
        if enabled {
            names.push(name)
        }
    }
    names.push(&key);
    match chord(&names.join("+")) {
        Ok(k) => {
            s.editor.candidate = k.to_string();
            s.editor.conflict = false;
            s.status.clear()
        }
        Err(err) => s.status = err.into(),
    }
    true
}
pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = theme(s, cx);
    let p = &s.settings;
    let mut v = col()
        .gap(12.)
        .px(24.)
        .py(22.)
        .w_full()
        .h_full()
        .fill(t.bg)
        .child(title(t, "Keyboard Shortcuts"));
    if let Some(id) = &s.editor.active {
        return v
            .child(label(t, format!("Record a shortcut for {}", p.name(id))))
            .child(note(
                t,
                "Press a combination or double-tap a left or right modifier.",
            ))
            .child(title(t, &show(&s.editor.candidate)))
            .child(note(t, &s.status))
            .child(
                line()
                    .child(button(t, "Cancel", State::end_recording))
                    .child(button(
                        t,
                        if s.editor.conflict {
                            "Reassign"
                        } else {
                            "Save"
                        },
                        State::save_key,
                    )),
            );
    }
    if s.editor.test {
        return v
            .child(label(t, "Try a registered shortcut. No text will be sent."))
            .child(title(t, &s.status))
            .child(button(t, "Done", State::end_recording));
    }
    v = v.child(input(t, "Search actions", &s.editor.search, |s| {
        &mut s.editor.search
    }));
    let mut list = col()
        .gap(8.)
        .grow(1.)
        .min_h(0.)
        .scroll(ScrollSpec::default());
    for (i, (id, name)) in p.actions().into_iter().enumerate() {
        if !name
            .to_lowercase()
            .contains(&s.editor.search.text.to_lowercase())
        {
            continue;
        }
        if matches!(i, 0 | 2 | 15) {
            list = list.child(note(
                t,
                match i {
                    0 => "GENERAL",
                    2 => "QUICK ACTIONS",
                    _ => "SAVED ACTIONS",
                },
            ))
        }
        let add = id.clone();
        let reset = id.clone();
        let mut header = line()
            .key(id.as_str())
            .child(label(t, name).grow(1.))
            .child(button(t, "+ Add", move |s| {
                s.begin_record(add.clone(), None)
            }));
        if p.bindings.iter().any(|b| b.action == id) || matches!(id.as_str(), "wheel" | "rephrase")
        {
            header = header.child(button(t, "Reset", move |s| {
                s.change(|p| {
                    p.bindings.retain(|b| b.action != reset);
                    p.bindings.extend(
                        Preferences::default()
                            .bindings
                            .into_iter()
                            .filter(|b| b.action == reset),
                    )
                })
            }))
        }
        list = list.child(header);
        for (index, b) in p
            .bindings
            .iter()
            .enumerate()
            .filter(|(_, b)| b.action == id)
        {
            let key = b.key.clone();
            let a = id.clone();
            let binding = line()
                .key(b.key.as_str())
                .child(button(t, show(&key), move |s| {
                    s.begin_record(a.clone(), Some(key.clone()))
                }))
                .child(button(
                    t,
                    if b.enabled { "Disable" } else { "Enable" },
                    move |s| s.change(|p| p.bindings[index].enabled = !p.bindings[index].enabled),
                ))
                .child(button(t, "Clear", move |s| {
                    s.change(|p| {
                        p.bindings.remove(index);
                    })
                }));
            list = list.child(binding);
        }
    }
    let speed = line()
        .child(label(t, format!("Double-press interval    {} ms", p.tap_ms)).grow(1.))
        .child(button(t, "Faster", |s| {
            s.change(|p| p.tap_ms = (p.tap_ms - 25).max(200))
        }))
        .child(button(t, "Slower", |s| {
            s.change(|p| p.tap_ms = (p.tap_ms + 25).min(600))
        }));
    let footer = line()
        .child(button(t, "Test shortcuts", |s| {
            s.cancel();
            s.editor.test = true;
            s.editor.deadline = Some(Instant::now() + Duration::from_secs(30));
            s.status = "Waiting for a shortcut…".into()
        }))
        .child(button(t, "Restore defaults", |s| {
            s.change(|p| {
                p.bindings = Preferences::default().bindings;
                p.tap_ms = 350
            })
        }));
    v.child(list)
        .child(speed)
        .child(footer)
        .child(note(t, &s.status))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys() {
        assert!(chord("ctrl+shift+space").is_ok());
        for key in ["a", "shift+a", "ctrl+ctrl+a", "cmd+shift+z", ""] {
            assert!(chord(key).is_err())
        }
        for m in MODS {
            assert_eq!(m.parse::<ShortcutModifier>().unwrap().to_string(), m)
        }
    }
}
