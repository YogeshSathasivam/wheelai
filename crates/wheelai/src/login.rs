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
#[cfg(not(windows))]
fn installed() -> bool {
    std::env::current_exe().is_ok_and(|p| p.to_string_lossy().contains(".app/Contents/MacOS/"))
}
/// Where WheelAI's installer puts it.
#[cfg(windows)]
pub(crate) fn home() -> Option<std::path::PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    Some(
        std::path::Path::new(&local)
            .join("Programs")
            .join("WheelAI"),
    )
}
/// Whether WheelAI runs from where its installer puts it, so a build in a project folder is
/// never left registered to start with Windows.
#[cfg(windows)]
pub(crate) fn installed() -> bool {
    let (Ok(exe), Some(home)) = (std::env::current_exe(), home()) else {
        return false;
    };
    let exe = exe.to_string_lossy().to_lowercase();
    let home = home.to_string_lossy().to_lowercase();
    exe.strip_prefix(&home)
        .is_some_and(|rest| rest.starts_with('\\'))
}
/// Windows reports a missing Run entry as off, so a build that isn't installed is caught here.
fn checked(status: Status) -> Login {
    match from(status) {
        Login::On | Login::Off | Login::Approve if cfg!(windows) && !installed() => Login::NeedsApp,
        now => now,
    }
}
/// What Windows passes WheelAI when it starts with the system. macOS takes no arguments.
const AT_LOGIN: &str = "--login";
fn options() -> login_item::LoginItemOptions {
    login_item::LoginItemOptions::new().arg(AT_LOGIN)
}
/// Whether the system opened WheelAI at login rather than a person. macOS only knows while the
/// app finishes launching, which is when Rune builds the state.
pub fn at_login() -> bool {
    #[cfg(target_os = "macos")]
    return wheelai_platform::opened_at_login();
    #[cfg(not(target_os = "macos"))]
    std::env::args().any(|a| a == AT_LOGIN)
}
/// Where the person allows WheelAI to start with the system.
fn open_settings() {
    #[cfg(windows)]
    wheelai_platform::open_settings("ms-settings:startupapps");
    #[cfg(not(windows))]
    let _ = login_item::open_settings();
}

impl State {
    pub fn check_login(&mut self) {
        let h = self.handle();
        let hidden = !self.settings.menu_icon;
        std::thread::spawn(move || {
            let now = checked(login_item::status());
            // An entry from before the icon was hidden doesn't say it's a login start.
            if cfg!(windows) && hidden && now == Login::On {
                let _ = login_item::enable_with(&options());
            }
            h.update(move |s, tx| {
                tx.animated();
                s.login_seen(now)
            });
        });
    }
    /// Opens WheelAI at login from now on, at the end of the first run. Someone who turned it off
    /// in the system's own settings keeps it off.
    pub fn start_at_login(&mut self) {
        let h = self.handle();
        std::thread::spawn(move || {
            let mut now = checked(login_item::status());
            if now == Login::Off {
                let _ = login_item::enable_with(&options());
                now = checked(login_item::status())
            }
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
            let (now, failed) = match login_item::set_enabled_with(want, &options()) {
                Ok(status) => (checked(status), false),
                Err(_) => (checked(login_item::status()), true),
            };
            if now == Login::Approve {
                open_settings();
            }
            h.update(move |s, tx| {
                tx.animated();
                if failed {
                    s.status = crate::os::LOGIN_FAILED.into()
                }
                s.login_set(now)
            });
        });
    }
    /// Shows what a check found. Until the first run is over, the preference stays what to ask the
    /// system for then.
    pub(crate) fn login_seen(&mut self, now: Login) {
        if self.settings.onboarding_done {
            self.login_set(now)
        } else {
            self.login = now
        }
    }
    /// Shows what the system reports and keeps the saved preference in step with it.
    pub(crate) fn login_set(&mut self, now: Login) {
        self.login = now;
        let on = matches!(now, Login::On | Login::Approve);
        // Mirrors what the system reports, so it saves quietly rather than announcing "Saved". A
        // preview (`--snap`) saves nothing.
        if matches!(now, Login::On | Login::Off | Login::Approve)
            && self.settings.login != on
            && !crate::snapshot()
        {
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
        Login::Approve if cfg!(windows) => "Turn WheelAI on in Settings ▸ Apps ▸ Startup.",
        Login::Approve => "Allow WheelAI in System Settings ▸ General ▸ Login Items.",
        Login::NeedsApp => crate::os::NEEDS_INSTALL,
        Login::Unavailable => "Not available on this system.",
        _ => "",
    };
    let on = matches!(s.login, Login::On | Login::Approve);
    let control = match s.login {
        Login::Checking => spinner(p, 14.),
        Login::NeedsApp | Login::Unavailable => el(),
        Login::Approve => button(p, "Open Settings", |_: &mut State| {
            std::thread::spawn(open_settings);
        }),
        _ => switch(p, "Open at login", on, State::toggle_login),
    };
    item(p, "Open at login", detail, control)
}
