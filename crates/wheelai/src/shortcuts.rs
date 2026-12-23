use super::*;
use crate::ui::*;
use rune::{
    DoublePress, El, Key, KeyEvent, LoopSpec, Shortcut, ShortcutModifier, Tx, col, el, icon, row,
    text,
};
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
        caps(key).join(" + ")
    }
}
fn chord(key: &str) -> Check<Shortcut> {
    let k: Shortcut = key.parse().map_err(|_| "Invalid key combination")?;
    k.require_modifier().map_err(|_| "Include a modifier")?;
    if k.to_string() != key || k.mods & 11 == 0 {
        return Err(crate::os::CHORD);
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
        self.heard_shortcut = true;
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
        self.activate(&id, wheelai_core::Start::Shortcut)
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
    /// Listens for any shortcut for 30 seconds, saying which it heard without running it.
    pub fn start_test(&mut self) {
        self.cancel();
        self.editor.test = true;
        self.editor.deadline = Some(Instant::now() + Duration::from_secs(30));
        self.status = "Waiting for a shortcut…".into()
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
    /// Installs the shortcuts again, unless one is being recorded or tested: all of them, or
    /// only when a double-press needs its keyboard hook back. Whether it ran.
    #[cfg(windows)]
    fn rearm(&mut self, all: bool) -> bool {
        if self.editor.busy() {
            return false;
        }
        let double = |b: &Binding| b.enabled && b.key.starts_with("double:");
        if (all || self.settings.bindings.iter().any(double))
            && let Err(e) = self.install(&self.settings.clone())
        {
            self.status = e.into()
        }
        true
    }
}
/// Rune turns keys into Windows' virtual keys when it registers them, and doesn't again when
/// the keyboard layout changes; Windows silently drops a keyboard hook that stalls. So the
/// shortcuts are installed again when the layout changes or the PC wakes, and every minute
/// while a double-press is set.
#[cfg(windows)]
pub fn keep_armed(h: rune::AppHandle<State>) {
    use std::time::SystemTime;
    std::thread::spawn(move || {
        let mut layout = wheelai_platform::keyboard_layout();
        let mut beat = SystemTime::now();
        let mut armed = Instant::now();
        let mut due = false;
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let now = wheelai_platform::keyboard_layout();
            if now != 0 && now != layout {
                layout = now;
                due = true
            }
            // A long gap between beats is the PC waking from sleep.
            if !matches!(beat.elapsed(), Ok(d) if d <= Duration::from_secs(5)) {
                due = true
            }
            beat = SystemTime::now();
            if !due && armed.elapsed() < Duration::from_secs(60) {
                continue;
            }
            armed = Instant::now();
            let (done, ran) = std::sync::mpsc::channel();
            let all = due;
            h.update(move |s, _| {
                let _ = done.send(s.rearm(all));
            });
            if ran.recv_timeout(Duration::from_secs(5)).unwrap_or(false) {
                due = false
            }
        }
    });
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
            s.status = altgr(&key, e).unwrap_or_default()
        }
        Err(err) => s.status = err.into(),
    }
    true
}
/// On many European keyboards Ctrl+Alt is AltGr, so a Ctrl+Alt shortcut may also be how a
/// character is typed there. Allowed, with a warning.
#[cfg(windows)]
fn altgr(key: &str, e: &KeyEvent) -> Option<String> {
    if !(e.mods.ctrl && e.mods.alt) {
        return None;
    }
    let c = wheelai_platform::types_with(key, true, true, e.mods.shift)?;
    Some(format!("This also types “{c}” on your keyboard."))
}
#[cfg(not(windows))]
fn altgr(_: &str, _: &KeyEvent) -> Option<String> {
    None
}
/// A shortcut as keycaps: `ctrl+space` is ⌃ Space on a Mac.
pub fn caps(key: &str) -> Vec<String> {
    let mac = cfg!(target_os = "macos");
    let word = |w: &str| {
        let mut c = w.chars();
        c.next()
            .map(|h| h.to_uppercase().chain(c).collect())
            .unwrap_or_default()
    };
    let modifier = |m: &str| -> String {
        match (m, mac) {
            ("ctrl", true) => "⌃".into(),
            ("alt", true) => "⌥".into(),
            ("shift", true) => "⇧".into(),
            ("super", true) => "⌘".into(),
            ("super", false) => "Win".into(),
            ("space", _) => "Space".into(),
            (k, _) if k.chars().count() == 1 => k.to_uppercase(),
            (k, _) => word(k),
        }
    };
    if let Some(m) = key.strip_prefix("double:") {
        let (side, name) = m.split_once('_').unwrap_or(("", m));
        return vec![format!("{} {} ×2", word(side), modifier(name))];
    }
    key.split('+')
        .filter(|k| !k.is_empty())
        .map(modifier)
        .collect()
}
/// The centred card shown while recording or testing a shortcut.
fn capture(s: &State, p: Paint, title: String, detail: &str, keys: El, actions: El) -> El {
    let pulse = el()
        .size(64., 64.)
        .center()
        .child(
            el().absolute(0., 0.)
                .size(64., 64.)
                .radius(32.)
                .border(1., p.box_edge())
                .looping(LoopSpec::scale(1.4, 0., 0.9, 1.06)),
        )
        .child(icon(&KEYBOARD, 26.).color(p.t.text));
    col()
        .key("capture")
        .w_full()
        .h_full()
        .center()
        .gap(16.)
        .fill(p.t.bg)
        .transition(pop())
        .child(pulse)
        .child(
            col()
                .gap(4.)
                .items_center()
                .child(text(title).font(TITLE).color(p.t.text))
                .child(note(p, detail)),
        )
        .child(
            row()
                .min_h(48.)
                .min_w(260.)
                .px(16.)
                .radius(12.)
                .center()
                .fill(p.t.card)
                .border(1., p.t.card_border)
                .child(keys),
        )
        .child(note(p, &s.status))
        .child(actions)
}
fn recording(s: &State, p: Paint, id: &str) -> El {
    let keys = if s.editor.candidate.is_empty() {
        note(p, "Waiting for keys…")
    } else {
        keycaps(p, &caps(&s.editor.candidate))
            .key(s.editor.candidate.as_str())
            .transition(pop())
    };
    let save = if s.editor.conflict {
        danger(p, "Reassign", State::save_key)
    } else {
        primary(p, "Save", State::save_key)
    };
    capture(
        s,
        p,
        format!("Shortcut for {}", s.settings.name(id)),
        "Press a combination, or double-tap a left or right modifier. Escape cancels.",
        keys,
        line()
            .child(button(p, "Cancel", State::end_recording))
            .child(save),
    )
}
fn binding_row(p: Paint, index: usize, b: &Binding, action: &str) -> El {
    let key = b.key.clone();
    let a = action.to_string();
    line()
        .key(b.key.as_str())
        .gap(4.)
        .child(
            keycaps(p, &caps(&b.key))
                .role("button")
                .label(format!("Change {}", show(&b.key)))
                .focusable(true)
                .padding(3.)
                .radius(7.)
                .hover(p.t.hover)
                .press_scale(0.95)
                .opacity(if b.enabled { 1. } else { 0.45 })
                .help("Record a new shortcut")
                .on_press(move |s: &mut State| s.begin_record(a.clone(), Some(key.clone()))),
        )
        .child(switch(p, "Enabled", b.enabled, move |s: &mut State| {
            s.change(|p| p.bindings[index].enabled = !p.bindings[index].enabled)
        }))
        .child(tool(p, &CLOSE, "Remove shortcut", move |s: &mut State| {
            s.change(|p| {
                p.bindings.remove(index);
            })
        }))
}
fn action_row(s: &State, p: Paint, id: String, name: String) -> El {
    let ps = &s.settings;
    let mut keys = col().gap(6.).center_y();
    let mut any = false;
    for (index, b) in ps
        .bindings
        .iter()
        .enumerate()
        .filter(|(_, b)| b.action == id)
    {
        keys = keys.child(binding_row(p, index, b, &id));
        any = true
    }
    if !any {
        keys = keys.child(note(p, "No shortcut"))
    }
    let add = id.clone();
    let reset = id.clone();
    let mut controls =
        line()
            .gap(4.)
            .child(keys)
            .child(tool(p, &PLUS, "Add shortcut", move |s: &mut State| {
                s.begin_record(add.clone(), None)
            }));
    if any || matches!(id.as_str(), "wheel" | "rephrase") {
        controls = controls.child(tool(p, &UNDO, "Restore default", move |s: &mut State| {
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
    item(p, name, "", controls).key(id.as_str())
}
/// Recording or testing a shortcut: a card that takes the whole page, while one is running.
pub fn session(s: &State, p: Paint) -> Option<El> {
    if let Some(id) = &s.editor.active {
        return Some(recording(s, p, id));
    }
    if !s.editor.test {
        return None;
    }
    {
        let heard = if s.status.starts_with("Recognized") {
            text(s.status.clone())
                .key(s.status.as_str())
                .font(MEDIUM)
                .color(p.accent_text)
                .transition(pop())
        } else {
            note(p, "Waiting for a shortcut…")
        };
        Some(capture(
            s,
            p,
            "Test your shortcuts".into(),
            "Press any registered shortcut. No text will be sent.",
            heard,
            primary(p, "Done", State::end_recording),
        ))
    }
}
/// Which of the page's groups an action is in: General, Quick actions or Saved actions.
fn section(settings: &Preferences, id: &str) -> usize {
    match id {
        "wheel" | "pause" => 0,
        _ if settings.saved.iter().any(|a| a.id == id) => 2,
        _ => 1,
    }
}
fn floating_row(s: &State, p: Paint) -> El {
    item(
        p,
        "Floating button",
        "Appears next to selected text, and opens the wheel.",
        switch(
            p,
            "Floating button",
            s.settings.floating,
            |s: &mut State| s.change(|p| p.floating = !p.floating),
        ),
    )
}
/// How fast a double-press is, and the way back to the shortcuts WheelAI comes with.
fn timing(s: &State, p: Paint) -> El {
    group(
        p,
        "timing",
        "",
        [
            item(
                p,
                "Double-press interval",
                "How quickly a modifier must be tapped twice.",
                stepper(
                    p,
                    format!("{} ms", s.settings.tap_ms),
                    |s: &mut State| s.change(|p| p.tap_ms = (p.tap_ms - 25).max(200)),
                    |s: &mut State| s.change(|p| p.tap_ms = (p.tap_ms + 25).min(600)),
                ),
            ),
            row()
                .px(14.)
                .py(10.)
                .gap(8.)
                .center_y()
                .child(note(p, &s.status).grow(1.).shrink())
                .child(button(p, "Restore defaults", |s: &mut State| {
                    s.change(|p| {
                        p.bindings = Preferences::default().bindings;
                        p.tap_ms = 350
                    })
                })),
        ],
    )
}
/// The Shortcuts page: every action's shortcut, grouped, with search and timing.
pub fn page(s: &State, p: Paint) -> Page {
    let query = s.editor.search.text.trim().to_lowercase();
    let mut groups: [Vec<El>; 3] = Default::default();
    for (i, (id, name)) in s.settings.actions().into_iter().enumerate() {
        if name.to_lowercase().contains(&query) {
            groups[section(&s.settings, &id)].push(action_row(s, p, id, name))
        }
        // The floating button is the other way to open the wheel, so it sits under its shortcut.
        if i == 0 && "floating button".contains(&query) {
            groups[0].push(floating_row(s, p))
        }
    }
    let mut lists = vec![];
    for (rows, title) in groups
        .into_iter()
        .zip(["General", "Quick actions", "Saved actions"])
    {
        if !rows.is_empty() {
            lists.push(group(p, title, title, rows))
        }
    }
    let search = search(p, "search", &s.editor.search, "Search actions", |s| {
        &mut s.editor.search
    });
    let mut page = Page::new().child(
        col()
            .key("shortcuts")
            .gap(12.)
            .child(
                row()
                    .gap(16.)
                    .center_y()
                    .child(
                        note(
                            p,
                            if cfg!(windows) {
                                "Click a shortcut to record a new one. Ctrl+Space also triggers suggestions in some apps."
                            } else {
                                "Click a shortcut to record a new one."
                            },
                        )
                        .grow(1.)
                        .shrink(),
                    )
                    .child(primary(p, "Test shortcuts", State::start_test)),
            )
            .child(search),
    );
    for list in lists {
        page = page.child(list)
    }
    page.child(timing(s, p))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys() {
        assert!(chord("ctrl+space").is_ok());
        assert!(chord("ctrl+shift+space").is_ok());
        for key in ["a", "shift+a", "ctrl+ctrl+a", "cmd+shift+z", ""] {
            assert!(chord(key).is_err())
        }
        for m in MODS {
            assert_eq!(m.parse::<ShortcutModifier>().unwrap().to_string(), m)
        }
        assert_eq!(caps("double:right_shift").len(), 1);
        assert_eq!(caps("ctrl+space").len(), 2);
        assert_eq!(caps("ctrl+shift+space").len(), 3);
    }
    /// Saved actions come after the built-in ones, however many of those there are.
    #[test]
    fn every_saved_action_is_under_saved_actions() {
        let mut settings = Preferences::default();
        let built_in = settings.actions().len();
        for n in 0..8 {
            settings.saved.push(wheelai_core::Saved {
                id: format!("saved-{n}"),
                name: format!("Mine {n}"),
                instruction: "Rewrite".into(),
                enabled: true,
                icon: String::new(),
            })
        }
        let groups: Vec<_> = settings
            .actions()
            .iter()
            .map(|(id, _)| section(&settings, id))
            .collect();
        assert_eq!(groups.len(), built_in + 8);
        assert_eq!(groups.iter().filter(|g| **g == 0).count(), 2);
        assert!(groups[built_in..].iter().all(|g| *g == 2));
        assert!(groups[..built_in].iter().all(|g| *g < 2));
    }
}
