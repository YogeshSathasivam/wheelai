//! The menu-bar (or system tray) icon's menu and what its items do. `glyph.rs` draws the icon.
//! Either mouse button opens the menu; the main window opens only from its own item.
use super::*;
use crate::ui::{Paint, item, switch};
use crate::update::{Ask, Update};
use rune::{El, TrayEvent, TrayItem, TraySpec};

/// The icon, as `s` stands: its glyph and its menu. On macOS this must run on the main thread, as every
/// state update does.
pub fn tray(h: AppHandle<State>, s: &State) -> Option<Tray> {
    let spec = TraySpec::new("app.wheelai.desktop", "WheelAI", glyph::icon(s.glyph))
        .tooltip("WheelAI")
        .menu(menu(s.paused, &s.update))
        .menu_on_primary_click(true);
    Tray::new(spec, move |event| match event {
        TrayEvent::Menu(id) => h.update(move |s, tx| s.pick(&id, tx)),
        // Only a menu with nothing in it would send this.
        TrayEvent::Activate { .. } => h.update(|s, tx| s.pick("open", tx)),
        _ => {}
    })
    .ok()
}
/// The menu's items while WheelAI is `paused` or not, with updates as they stand.
fn menu(paused: bool, update: &Update) -> Vec<TrayItem> {
    let mut items = vec![];
    if let Update::Ready(v) = update {
        items.push(TrayItem::action(
            "restart",
            format!("Restart to Update to {v}"),
        ));
        items.push(TrayItem::Separator)
    }
    items.extend([
        TrayItem::action("open", "Open WheelAI"),
        TrayItem::action("keys", "Keyboard Shortcuts…"),
        TrayItem::action(
            "pause",
            if paused {
                "Resume WheelAI"
            } else {
                "Pause WheelAI"
            },
        ),
        TrayItem::Separator,
    ]);
    // With an update waiting, the item on top does both jobs.
    if !matches!(update, Update::Ready(_)) {
        // While one is under way, the item brings its progress back up.
        items.push(TrayItem::action(
            "update",
            match update {
                Update::Checking => "Checking for Updates…",
                Update::Downloading(..) => "Downloading Update…",
                Update::Installing(_) => "Installing Update…",
                _ => "Check for Updates…",
            },
        ));
        items.push(TrayItem::action("restart", "Restart WheelAI"))
    }
    items.push(TrayItem::action("quit", "Quit WheelAI"));
    items
}
impl State {
    /// Does what the menu item `id` says.
    fn pick(&mut self, id: &str, tx: &mut rune::Tx) {
        match id {
            "quit" => {
                self.wind_down();
                tx.quit()
            }
            "pause" => self.toggle_pause(),
            "update" => self.check_update(Ask::Menu),
            "restart" => self.restart(),
            "keys" => {
                tx.animated();
                self.open_keys()
            }
            _ => {
                tx.animated();
                self.show()
            }
        }
    }
    fn toggle_icon(&mut self) {
        self.change(|p| p.menu_icon = !p.menu_icon);
        if !self.settings.menu_icon {
            self.check_login()
        }
    }
    /// Brings the menu in step with pausing and updates.
    pub fn update_menu(&self) {
        if let Some(tray) = &self.tray {
            tray.set_menu(menu(self.paused, &self.update))
        }
    }
}
/// The switch in Settings that hides the icon while WheelAI keeps running.
pub fn item_view(s: &State, p: Paint) -> El {
    item(
        p,
        crate::os::ICON,
        crate::os::ICON_NOTE,
        switch(p, crate::os::ICON, s.settings.menu_icon, State::toggle_icon),
    )
}
/// Whether the window opens as WheelAI starts. Once set up it stays closed, with the icon to
/// show it's running; without the icon, only a start nobody asked for (`unseen`: at login, or a
/// restart with the window closed) keeps it closed.
pub fn opens_window(set_up: bool, icon: bool, unseen: bool) -> bool {
    !set_up || !(icon || unseen)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Each item's words, with a line for a separator and brackets round one that's greyed out.
    fn words(paused: bool, update: Update) -> Vec<String> {
        menu(paused, &update)
            .into_iter()
            .map(|i| match i {
                TrayItem::Action {
                    label,
                    enabled: true,
                    ..
                } => label,
                TrayItem::Action { label, .. } => format!("({label})"),
                _ => "—".into(),
            })
            .collect()
    }
    #[test]
    fn the_menu_offers_updates_and_a_restart() {
        assert_eq!(
            words(false, Update::Idle),
            [
                "Open WheelAI",
                "Keyboard Shortcuts…",
                "Pause WheelAI",
                "—",
                "Check for Updates…",
                "Restart WheelAI",
                "Quit WheelAI",
            ]
        );
        assert!(words(true, Update::Idle).contains(&"Resume WheelAI".into()));
    }
    #[test]
    fn the_menu_says_what_an_update_is_doing_and_stays_clickable() {
        let v = || "1.2.3".to_string();
        for (update, label) in [
            (Update::Checking, "Checking for Updates…"),
            (Update::Downloading(v(), Some(45)), "Downloading Update…"),
            (Update::Installing(v()), "Installing Update…"),
        ] {
            assert!(words(false, update).contains(&label.into()));
        }
    }
    #[test]
    fn a_start_without_the_icon_always_shows_something() {
        for at_login in [false, true] {
            assert!(opens_window(false, true, at_login));
            assert!(opens_window(false, false, at_login));
            assert!(!opens_window(true, true, at_login));
            assert_eq!(opens_window(true, false, at_login), !at_login);
        }
    }
    #[test]
    fn a_waiting_update_takes_the_place_of_both() {
        assert_eq!(
            words(false, Update::Ready("1.2.3".into())),
            [
                "Restart to Update to 1.2.3",
                "—",
                "Open WheelAI",
                "Keyboard Shortcuts…",
                "Pause WheelAI",
                "—",
                "Quit WheelAI",
            ]
        );
    }
}
