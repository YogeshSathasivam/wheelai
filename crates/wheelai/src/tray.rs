//! The menu-bar (or system tray) icon's menu and what its items do. `glyph.rs` draws the icon.
use super::*;
use rune::{TrayEvent, TrayItem, TraySpec};

pub fn tray(h: AppHandle<State>) -> Option<Tray> {
    let icon = glyph::icon(glyph::Glyph::Idle);
    let menu = menu(None);
    Tray::new(
        TraySpec::new("app.wheelai.desktop", "WheelAI", icon)
            .tooltip("WheelAI")
            .menu(menu),
        move |event| match event {
            TrayEvent::Menu(id) => match id.as_str() {
                "quit" => h.update(|s, tx| {
                    s.wind_down();
                    tx.quit()
                }),
                "pause" => h.update(|s, _| s.toggle_pause()),
                "keys" => h.update(|s, tx| {
                    tx.animated();
                    s.open_keys()
                }),
                "restart" => h.update(|s, _| s.restart()),
                _ => h.update(|s, tx| {
                    tx.animated();
                    s.show()
                }),
            },
            TrayEvent::Activate { .. } => h.update(|s, tx| {
                tx.animated();
                s.show()
            }),
            _ => {}
        },
    )
    .ok()
}
/// The menu-bar menu; `ready` is a newer version waiting for a restart.
fn menu(ready: Option<&str>) -> Vec<TrayItem> {
    let mut items = vec![];
    if let Some(v) = ready {
        items.push(TrayItem::action(
            "restart",
            format!("Restart to Update to {v}"),
        ));
        items.push(TrayItem::Separator);
    }
    items.extend([
        TrayItem::action("open", "Open WheelAI"),
        TrayItem::action("keys", "Keyboard Shortcuts…"),
        TrayItem::Separator,
        TrayItem::action("pause", "Pause or Resume"),
        TrayItem::action("quit", "Quit WheelAI"),
    ]);
    items
}
impl State {
    pub fn update_menu(&self) {
        if let (Some(tray), update::Update::Ready(v)) = (&self.tray, &self.update) {
            tray.set_menu(menu(Some(v)))
        }
    }
}
