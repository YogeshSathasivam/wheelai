//! Open at login, through the system's own Login Items. The system is the source of truth: the
//! switch shows what it reports, and every call runs off the UI thread because it can block.
use super::*;
use crate::ui::*;
use rune::{El, el, login_item, login_item::LoginItemStatus as Status};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Login {
    Checking,
    On,
    Off,
    /// Registered, waiting for the person to allow it in System Settings ▸ Login Items.
    Approve,
    /// A bare build that is not an installed app cannot be a login item.
    NeedsApp,
    Unavailable,
}
fn from(status: Status) -> Login {
    match status {
        Status::Enabled => Login::On,
        Status::Disabled => Login::Off,
        Status::RequiresApproval => Login::Approve,
        // macOS reports an app that was never registered as not found.
        Status::NotFound if installed() => Login::Off,
        Status::NotFound => Login::NeedsApp,
        Status::Unsupported => Login::Unavailable,
    }
}

/// Whether WheelAI runs from an app bundle, which is what macOS can open at login.
fn installed() -> bool {
    std::env::current_exe().is_ok_and(|p| p.to_string_lossy().contains(".app/Contents/MacOS/"))
}

impl State {
    pub fn check_login(&mut self) {
        let h = self.handle();
        std::thread::spawn(move || {
            let now = from(login_item::status());
            h.update(move |s, tx| {
                tx.animated();
                s.login_set(now)
            });
        });
    }
    fn toggle_login(&mut self) {
        let want = !matches!(self.login, Login::On | Login::Approve);
        self.login = Login::Checking;
        let h = self.handle();
        std::thread::spawn(move || {
            let (now, failed) = match login_item::set_enabled(want) {
                Ok(status) => (from(status), false),
                Err(_) => (from(login_item::status()), true),
            };
            if now == Login::Approve {
                let _ = login_item::open_settings();
            }
            h.update(move |s, tx| {
                tx.animated();
                if failed {
                    s.status = "macOS didn't change Open at login. Try again.".into()
                }
                s.login_set(now)
            });
        });
    }
    /// Shows what the system reports and keeps the saved preference in step with it.
    fn login_set(&mut self, now: Login) {
        self.login = now;
        let on = matches!(now, Login::On | Login::Approve);
        if matches!(now, Login::On | Login::Off | Login::Approve) && self.settings.login != on {
            // Mirrors what macOS reports, so it saves quietly rather than announcing "Saved".
            let mut p = self.settings.clone();
            p.login = on;
            if let Err(e) = self.commit(p) {
                self.status = e.into()
            }
        }
    }
}

pub fn item_view(s: &State, p: Paint) -> El {
    let detail = match s.login {
        Login::Approve => "Allow WheelAI in System Settings ▸ General ▸ Login Items.",
        Login::NeedsApp => "Available once WheelAI is installed in Applications.",
        Login::Unavailable => "Not available on this system.",
        _ => "",
    };
    let on = matches!(s.login, Login::On | Login::Approve);
    let control = match s.login {
        Login::Checking => spinner(p, 14.),
        Login::NeedsApp | Login::Unavailable => el(),
        Login::Approve => button(p, "Open Settings", |_: &mut State| {
            std::thread::spawn(login_item::open_settings);
        }),
        _ => switch(p, "Open at login", on, State::toggle_login),
    };
    item(p, "Open at login", detail, control)
}
