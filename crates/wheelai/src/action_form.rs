//! The Create action dialog: one form to create a saved action or change one, over whichever
//! page is open. The wheel's Add opens it too, with the action set to go on the wheel.
use super::*;
use crate::ui::*;
use rune::{Color, El, Tx, col, el, icon, row, text, text_input};
use wheelai_core::WHEEL_MAX;

/// Where the dialog was opened from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Origin {
    Library,
    Wheel,
}
/// The open dialog. What's typed lives in `State`'s `name`, `instruction` and `icon`, and the
/// action being changed, if any, in `editing`.
#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    pub origin: Origin,
    /// Whether the action is to be on the wheel once saved.
    pub on_wheel: bool,
    /// Why the last Save didn't happen.
    pub error: Option<&'static str>,
}
/// The longest name, in characters, so it fits the wheel's tag and the list.
const NAME_MAX: usize = 40;

impl State {
    /// Opens the dialog on an empty action. From the wheel it goes on the wheel when there's
    /// room; from the Library it's only saved there unless the switch is turned on.
    pub(crate) fn create_action(&mut self, origin: Origin) {
        self.editing = None;
        self.name = TextEdit::new("");
        self.instruction = TextEdit::new("");
        self.icon = String::new();
        let room = self.settings.wheel.len() < WHEEL_MAX;
        self.form = Some(Form {
            origin,
            on_wheel: origin == Origin::Wheel && room,
            error: None,
        })
    }
    /// Opens the dialog on saved action `id`.
    pub(crate) fn edit_action(&mut self, id: &str) {
        let Some(a) = self.settings.saved.iter().find(|a| a.id == id) else {
            return;
        };
        self.name = TextEdit::new(&a.name);
        self.instruction = TextEdit::new(&a.instruction);
        self.icon = a.icon.clone();
        self.editing = Some(a.id.clone());
        self.form = Some(Form {
            origin: Origin::Library,
            on_wheel: self.settings.wheel.iter().any(|k| k == id),
            error: None,
        })
    }
    /// Closes the dialog, keeping nothing typed.
    pub(crate) fn close_form(&mut self) {
        self.form = None;
        self.editing = None;
        self.name = TextEdit::new("");
        self.instruction = TextEdit::new("");
        self.icon = String::new()
    }
    fn form_error(&mut self, e: &'static str) {
        if let Some(f) = self.form.as_mut() {
            f.error = Some(e)
        }
    }
    /// Saves the action as typed, and puts it on the wheel or takes it off as the switch says.
    /// A problem keeps the dialog open with the reason.
    pub(crate) fn save_action(&mut self) {
        let Some(form) = self.form.clone() else {
            return;
        };
        let name = self.name.text.trim().to_string();
        let instruction = wheelai_core::tidy_prompt(&self.instruction.text);
        let id = self.editing.clone().unwrap_or_else(|| {
            format!(
                "user-{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos()
            )
        });
        if let Err(e) = check(&self.settings, &id, &name, &instruction) {
            return self.form_error(e);
        }
        // The spark is the default, which stays out of the file.
        let icon = if self.icon == "sparkle" {
            String::new()
        } else {
            self.icon.clone()
        };
        let mut p = self.settings.clone();
        match p.saved.iter_mut().find(|a| a.id == id) {
            Some(a) => {
                a.name = name;
                a.instruction = instruction;
                a.icon = icon
            }
            None => p.saved.push(wheelai_core::Saved {
                id: id.clone(),
                name,
                instruction,
                enabled: true,
                icon,
            }),
        }
        let enabled = p.saved.iter().any(|a| a.id == id && a.enabled);
        let there = p.wheel.contains(&id);
        let placed = match (form.on_wheel, there) {
            (true, false) if enabled => p.add_to_wheel(&id),
            (false, true) => p.remove_from_wheel(&id),
            _ => Ok(()),
        };
        if let Err(e) = placed.and_then(|_| self.commit(p)) {
            return self.form_error(e);
        }
        self.status = "Saved".into();
        self.close_form()
    }
}
/// Why `name` and `instruction` can't be saved as action `id`, if they can't.
fn check(
    p: &wheelai_core::Preferences,
    id: &str,
    name: &str,
    instruction: &str,
) -> Result<(), &'static str> {
    if name.is_empty() {
        return Err("Give the action a name");
    }
    if name.chars().count() > NAME_MAX || name.len() > 80 {
        return Err("Use a shorter name");
    }
    let taken = p
        .actions()
        .iter()
        .any(|(other, n)| other != id && n.eq_ignore_ascii_case(name));
    if taken {
        return Err("Another action has that name");
    }
    if instruction.is_empty() {
        return Err("Say what the action should do");
    }
    if instruction.len() > 4096 {
        return Err("Make the instruction shorter");
    }
    if instruction
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
    {
        return Err("Remove special characters from the instruction");
    }
    Ok(())
}
/// The dialog, centred over the window with the page dimmed behind it, when it's open.
pub fn dialog(s: &State, p: Paint) -> Option<El> {
    let form = s.form.as_ref()?;
    let editing = s.editing.is_some();
    let title = if editing {
        "Edit action"
    } else {
        "Create action"
    };
    let name = field(p, "action-name", &s.name, "Name", |s| &mut s.name);
    let instruction = text_input(&s.instruction, BODY.lh(20.))
        .key("action-instruction")
        .label("What should it do?")
        .placeholder(
            "Rewrite this as a short reply that says yes and asks one question.",
            p.t.text_secondary,
        )
        .color(p.t.text)
        .padding(10.)
        .min_h(96.)
        .radius(8.)
        .fill(p.t.control_track)
        .border(1., Color::TRANSPARENT)
        .focus_border(p.accent)
        // Return adds a line; ⌘Return or Ctrl+Enter saves, and Return still confirms an IME word.
        .return_inserts_newline(true)
        .on_submit(|s: &mut State, _: &mut Tx| s.save_action())
        .on_edit(|s: &mut State| &mut s.instruction);
    let mut sheet = col()
        .key("action-form")
        .role("dialog")
        .label(title)
        .modal(true, |s: &mut State| s.close_form())
        .w(520.)
        .padding(20.)
        .gap(14.)
        .radius(14.)
        .fill(p.t.bg)
        .border(1., p.t.card_border)
        .shadow(16., 40., p.t.shadow)
        .transition(pop())
        .child(text(title).font(HEADLINE).color(p.t.text))
        .child(col().gap(6.).child(label(p, "Name")).child(name))
        .child(
            col()
                .gap(6.)
                .child(label(p, "What should it do?"))
                .child(instruction)
                .child(note(
                    p,
                    format!(
                        "WheelAI keeps names, numbers and links as written and checks every answer. {}",
                        crate::os::SAVE_HINT
                    ),
                )),
        )
        .child(col().gap(6.).child(label(p, "Icon")).child(icons(s, p)))
        .child(wheel_switch(s, p, form));
    if let Some(e) = form.error {
        sheet = sheet.child(text(e).font(SMALL).color(p.danger).role("alert").label(e))
    }
    sheet = sheet.child(
        row()
            .gap(8.)
            .center_y()
            .child(el().grow(1.))
            .child(button(p, "Cancel", |s: &mut State| s.close_form()))
            .child(primary(
                p,
                if editing { "Save" } else { "Create action" },
                |s: &mut State| s.save_action(),
            )),
    );
    Some(scrim(p, sheet))
}
/// A dialog, centred over the window with everything behind it dimmed.
pub fn scrim(p: Paint, sheet: El) -> El {
    el().key("scrim")
        .pin(Some(0.), Some(0.), Some(0.), Some(0.))
        .fill(Color::BLACK.alpha(if p.dark { 0.45 } else { 0.25 }))
        .center()
        .child(sheet)
}
/// Whether the action goes on the wheel. When the wheel is full and it isn't there, or it's
/// switched off, the reason shows instead of the switch.
fn wheel_switch(s: &State, p: Paint, form: &Form) -> El {
    let id = s.editing.as_deref().unwrap_or_default();
    let off = s.settings.saved.iter().any(|a| a.id == id && !a.enabled);
    let full = s.settings.wheel.len() >= WHEEL_MAX && !s.settings.wheel.iter().any(|k| k == id);
    let control = if off {
        note(p, "Switch the action on first")
    } else if full {
        note(p, "The wheel is full. Remove an action to make room.")
    } else {
        switch(p, "Put it on the wheel", form.on_wheel, |s: &mut State| {
            if let Some(f) = s.form.as_mut() {
                f.on_wheel = !f.on_wheel
            }
        })
    };
    row()
        .gap(12.)
        .center_y()
        .child(label(p, "Put it on the wheel").grow(1.))
        .child(control)
}
/// The icon the action gets, picked from a short row.
fn icons(s: &State, p: Paint) -> El {
    let picked = if s.icon.is_empty() {
        "sparkle"
    } else {
        s.icon.as_str()
    };
    let mut icons = row()
        .key("icons")
        .role("radiogroup")
        .label("Icon")
        .gap(4.)
        .flex_wrap();
    for (name, glyph) in OWN_ICONS {
        let on = name == picked;
        icons = icons.child(
            el().key(format!("icon-{name}"))
                .role("radio")
                .label(name.replace('-', " "))
                .checked(on)
                .focusable(true)
                .size(28., 28.)
                .radius(14.)
                .center()
                .fill(if on { p.brand } else { Color::TRANSPARENT })
                .hover_fill(if on { p.brand } else { p.t.control_track })
                .press_scale(0.9)
                .on_press(move |s: &mut State| s.icon = name.to_string())
                .child(icon(glyph, 15.).color(if on { p.on_brand } else { p.t.text_secondary })),
        )
    }
    icons
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_action_needs_a_short_unique_name_and_an_instruction() {
        let p = wheelai_core::Preferences::default();
        let ok = |name: &str, instruction: &str| check(&p, "user-1", name, instruction);
        assert!(ok("Reply yes", "Say yes.\nAsk one question.").is_ok());
        assert_eq!(ok("", "Do it"), Err("Give the action a name"));
        assert_eq!(ok(&"a".repeat(41), "Do it"), Err("Use a shorter name"));
        // 40 characters that take more than 80 bytes are too long for the file.
        assert_eq!(ok(&"த".repeat(30), "Do it"), Err("Use a shorter name"));
        assert_eq!(ok("rephrase", "Do it"), Err("Another action has that name"));
        assert_eq!(ok("Mine", ""), Err("Say what the action should do"));
        assert_eq!(
            ok("Mine", &"a".repeat(4097)),
            Err("Make the instruction shorter")
        );
        assert!(ok("Mine", "Ring\u{7}").is_err());
    }
}
