//! Actions ▸ Library: rewriting a built-in action's prompt in place, under its row. Only the
//! action's instruction changes; WheelAI's rules and its checks on every answer stay.
use super::*;
use crate::ui::*;
use rune::{Color, El, Tx, col, el, row, text_input};

/// The pen that opens a built-in action's prompt, or closes it when it's open.
pub fn pen(s: &State, p: Paint, id: &str, name: &str) -> El {
    let open = s.prompt_for.as_deref() == Some(id);
    let id = id.to_string();
    tool(
        p,
        if open { &CLOSE } else { &PEN },
        &if open {
            format!("Close {name} prompt")
        } else {
            format!("Edit {name} prompt")
        },
        move |s: &mut State, tx: &mut Tx| {
            if s.prompt_for.as_deref() == Some(id.as_str()) {
                s.close_prompt()
            } else {
                s.open_prompt(&id);
                tx.focus("prompt-text", true)
            }
        },
    )
}

/// The open prompt: its field, the default to compare with, and Save, Cancel and Restore default.
pub fn editor(s: &State, p: Paint, id: &str, name: &str) -> El {
    let default = wheelai_core::default_prompt(id).unwrap_or_default();
    let field = text_input(&s.prompt_text, BODY.lh(20.))
        .key("prompt-text")
        .label(format!("{name} prompt"))
        .color(p.t.text)
        .padding(10.)
        .min_h(72.)
        .radius(8.)
        .fill(p.t.control_track)
        .border(1., Color::TRANSPARENT)
        .focus_border(p.accent)
        // Return adds a line; ⌘Return or Ctrl+Enter saves, and Return still confirms an IME word.
        .return_inserts_newline(true)
        .on_submit(|s: &mut State, _: &mut Tx| s.save_prompt())
        .on_edit(|s: &mut State| &mut s.prompt_text);
    let mut hints = col().gap(2.).child(note(p, format!("Default: {default}")));
    if id == "translate" {
        hints = hints.child(note(p, "{language} becomes the language you pick."))
    }
    hints = hints.child(note(
        p,
        format!(
            "WheelAI still checks every answer as it checks {name}. {}",
            crate::os::SAVE_HINT
        ),
    ));
    let mut buttons = row().gap(8.).center_y();
    if s.settings.edited(id) {
        buttons = buttons.child(button(p, "Restore default", |s: &mut State| {
            s.restore_prompt()
        }))
    }
    buttons = buttons
        .child(el().grow(1.))
        .child(button(p, "Cancel", |s: &mut State| s.close_prompt()))
        .child(primary(p, "Save", |s: &mut State| s.save_prompt()));
    col()
        .key(format!("prompt-{id}"))
        .px(14.)
        .pb(12.)
        .gap(8.)
        .transition(rise())
        .child(field)
        .child(hints)
        .child(buttons)
}

impl State {
    /// Opens a built-in action's prompt for editing, starting from the one it runs with now.
    pub fn open_prompt(&mut self, id: &str) {
        let Some(prompt) = self.settings.prompt(id) else {
            return;
        };
        self.prompt_text = TextEdit::new(prompt);
        self.prompt_for = Some(id.into());
        self.status.clear()
    }
    /// Closes the prompt without keeping what was typed.
    pub fn close_prompt(&mut self) {
        self.prompt_for = None;
        self.prompt_text = TextEdit::new("")
    }
    /// Keeps the typed prompt, or says why it can't be kept and leaves it open.
    pub fn save_prompt(&mut self) {
        let Some(id) = self.prompt_for.clone() else {
            return;
        };
        let mut p = self.settings.clone();
        if let Err(e) = p.set_prompt(&id, &self.prompt_text.text) {
            self.status = e.into();
            return;
        }
        match self.commit(p) {
            Ok(()) => {
                self.status = "Saved".into();
                self.close_prompt()
            }
            Err(e) => self.status = e.into(),
        }
    }
    /// Puts the action's shipped prompt back.
    pub fn restore_prompt(&mut self) {
        let Some(id) = self.prompt_for.clone() else {
            return;
        };
        self.change(|p| {
            p.prompts.remove(&id);
        });
        if self.status == "Saved" {
            self.close_prompt()
        }
    }
}
