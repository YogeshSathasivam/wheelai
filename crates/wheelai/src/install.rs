//! Helping someone install an AI app WheelAI can't find, and noticing once they have.
use super::*;
use crate::providers::Link;
use crate::ui::*;
use ai::Kind;
use rune::{El, Tx, col, row, text};

/// How to install a provider WheelAI can't find, from its makers' own instructions. The makers'
/// installers put the command in `~/.local/bin`, and Homebrew in its own bin folder: places
/// `wheelai-ai` looks. On Windows, the makers' installers and WinGet put it where it looks there.
/// npm installs aren't the signed native builds, so they aren't offered.
pub struct Setup {
    /// The app being installed, as the watching line names it.
    pub app: &'static str,
    pub lead: &'static str,
    pub ways: &'static [(&'static str, &'static str)],
    pub docs: &'static str,
}
#[cfg(not(windows))]
pub fn setup(kind: Kind, e: &str) -> Option<Setup> {
    let unsigned = e.ends_with("signature verification failed");
    if !unsigned && !e.starts_with("Install the") {
        return None;
    }
    Some(match kind {
        Kind::Codex => Setup {
            app: "Codex",
            lead: if unsigned {
                "This copy of Codex isn't OpenAI's signed build, as an npm install isn't. Install it one of these ways instead."
            } else {
                "Run one of these in Terminal. WheelAI notices Codex by itself, then you can sign in here."
            },
            ways: &[
                (
                    "OpenAI's installer",
                    "curl -fsSL https://chatgpt.com/codex/install.sh | sh",
                ),
                ("Homebrew", "brew install --cask codex"),
            ],
            docs: "https://github.com/openai/codex#quickstart",
        },
        Kind::Copilot => Setup {
            app: "GitHub Copilot",
            lead: if unsigned {
                "This copy of Copilot isn't GitHub's signed build, as an npm install isn't. Install it one of these ways instead."
            } else {
                "Run one of these in Terminal. WheelAI notices Copilot by itself, then you can sign in here."
            },
            ways: &[
                (
                    "GitHub's installer",
                    "curl -fsSL https://gh.io/copilot-install | bash",
                ),
                ("Homebrew", "brew install --cask copilot-cli"),
            ],
            docs: "https://docs.github.com/en/copilot/how-tos/copilot-cli/set-up-copilot-cli/install-copilot-cli",
        },
        Kind::Antigravity => Setup {
            app: "Google Antigravity",
            lead: if unsigned {
                "This copy of Antigravity isn't Google's signed build. Install it this way instead."
            } else {
                "Run this in Terminal. WheelAI notices Antigravity by itself, then you can sign in here."
            },
            ways: &[(
                "Google's installer",
                "curl -fsSL https://antigravity.google/cli/install.sh | bash",
            )],
            docs: "https://antigravity.google/docs/cli",
        },
        Kind::AnthropicSignIn => Setup {
            app: "the ant app",
            lead: if unsigned {
                "WheelAI found a program named ant that isn't Anthropic's signed build, such as Apache Ant or a go install build. Install Anthropic's one of these ways."
            } else {
                "Run one of these in Terminal. WheelAI notices ant by itself, then you can sign in here."
            },
            ways: &[
                (
                    "Anthropic's installer",
                    "curl -fsSL https://platform.claude.com/install/ant.sh | sh",
                ),
                ("Homebrew", "brew install anthropics/tap/ant"),
            ],
            docs: "https://platform.claude.com/docs/en/cli-sdks-libraries/cli/quickstart",
        },
        _ => return None,
    })
}
#[cfg(windows)]
pub fn setup(kind: Kind, e: &str) -> Option<Setup> {
    let unsigned = e.ends_with("signature verification failed");
    let old = e.starts_with("Update Codex");
    if !unsigned && !old && !e.starts_with("Install the") {
        return None;
    }
    Some(match kind {
        Kind::Codex => Setup {
            app: "Codex",
            lead: if unsigned {
                "This copy of Codex isn't OpenAI's signed build. Install it one of these ways instead."
            } else if old {
                "This Codex is too old for its Windows sandbox. Update it one of these ways."
            } else {
                "Run one of these in PowerShell. WheelAI notices Codex by itself, then you can sign in here."
            },
            ways: &[
                (
                    "OpenAI's installer",
                    "powershell -ExecutionPolicy ByPass -c \"irm https://chatgpt.com/codex/install.ps1 | iex\"",
                ),
                ("WinGet", "winget install OpenAI.Codex"),
            ],
            docs: "https://github.com/openai/codex#quickstart",
        },
        Kind::Copilot => Setup {
            app: "GitHub Copilot",
            lead: if unsigned {
                "This copy of Copilot isn't GitHub's signed build. Install it this way instead."
            } else {
                "Run this in PowerShell. WheelAI notices Copilot by itself, then you can sign in here."
            },
            ways: &[("WinGet", "winget install GitHub.Copilot")],
            docs: "https://docs.github.com/en/copilot/how-tos/copilot-cli/set-up-copilot-cli/install-copilot-cli",
        },
        Kind::Antigravity => Setup {
            app: "Google Antigravity",
            lead: if unsigned {
                "This copy of Antigravity isn't Google's signed build. Install it this way instead."
            } else {
                "Run this in PowerShell. WheelAI notices Antigravity by itself, then you can sign in here."
            },
            ways: &[(
                "Google's installer",
                "irm https://antigravity.google/cli/install.ps1 | iex",
            )],
            docs: "https://antigravity.google/docs/cli",
        },
        _ => return None,
    })
}
/// Whether this failure clears up once the user installs something, so it's worth looking again.
pub fn installable(link: &Link) -> bool {
    matches!(link, Link::Failed(e) if e.starts_with("Install the")
        || e.ends_with("signature verification failed")
        || (cfg!(windows) && e.starts_with("Update Codex")))
}
/// Whether this failure may pass by itself, so it's worth trying again now and then.
pub fn passing(link: &Link) -> bool {
    matches!(link, Link::Failed(e) if e.contains("unreachable")
        || e.contains("is busy")
        || e.contains("Try again")
        || e.contains("took too long"))
}
impl State {
    /// While a provider is missing, looks for it every few seconds, and every half minute tries
    /// listed AIs that couldn't be reached. Quietly: the row only changes once the result does,
    /// so it doesn't flicker through "Connecting…".
    pub fn watch_ai(&mut self) {
        if self.rechecked.elapsed() < Duration::from_secs(4) {
            return;
        }
        self.rechecked = Instant::now();
        let retry = self.retried.elapsed() >= Duration::from_secs(30);
        if retry {
            self.retried = Instant::now();
        }
        let listed = self.listed();
        let kinds: Vec<Kind> = Kind::ALL
            .into_iter()
            .filter(|k| self.looked_at(*k))
            .collect();
        for kind in kinds {
            let link = self.link(kind);
            if !installable(link) && !(retry && listed.contains(&kind) && passing(link)) {
                continue;
            }
            let h = self.handle();
            std::thread::spawn(move || {
                let link = match ai::account(kind, &AtomicBool::new(false)) {
                    Ok(a) => Link::Ready(a),
                    Err(e) => Link::Failed(e),
                };
                h.update_if(move |s, tx| {
                    let same = matches!((&link, s.link(kind)), (Link::Failed(a), Link::Failed(b)) if a == b);
                    if !same {
                        tx.animated();
                        s.links[kind.index()] = link
                    }
                    !same
                });
            });
        }
    }
}
/// One way to install, with a button that copies its command.
fn command(p: Paint, way: &str, line: &'static str) -> El {
    row()
        .key(line)
        .gap(10.)
        .center_y()
        .child(
            col()
                .gap(3.)
                .grow(1.)
                .shrink()
                .child(text(way.to_string()).font(LABEL).color(p.t.text_secondary))
                .child(
                    text(line)
                        .font(SMALL)
                        .color(p.t.text)
                        .selectable(true)
                        .px(10.)
                        .py(7.)
                        .radius(7.)
                        .fill(p.t.control_track)
                        .wrap(),
                ),
        )
        .child(
            button(p, "Copy", move |s: &mut State, tx: &mut Tx| {
                tx.copy(line);
                s.status = format!("Copied. Paste it into {}.", crate::os::SHELL)
            })
            .mt(18.),
        )
}
/// Under a provider WheelAI can't find: how to install it, and that WheelAI is watching for it.
pub fn instructions(p: Paint, kind: Kind, setup: Setup) -> El {
    let docs = setup.docs;
    let mut c = col()
        .key(format!("setup-{}", kind.id()))
        .transition(rise())
        .gap(10.)
        .pl(44.)
        .pr(14.)
        .pb(14.)
        .child(note(p, setup.lead));
    for &(way, line) in setup.ways {
        c = c.child(command(p, way, line))
    }
    c.child(
        row()
            .gap(8.)
            .center_y()
            .child(spinner(p, 12.))
            .child(
                note(p, format!("Watching for {}…", setup.app))
                    .grow(1.)
                    .shrink(),
            )
            .child(
                text("Other ways to install")
                    .font(LABEL)
                    .color(p.accent_text)
                    .role("link")
                    .label(format!("Other ways to install {}", kind.name()))
                    .focusable(true)
                    .press_scale(0.97)
                    .on_press(move |_: &mut State, tx: &mut Tx| {
                        let _ = tx.open_url(docs);
                    }),
            ),
    )
}
/// An app release outside the tested line; say so plainly. Codex runs any release.
pub fn version_note(kind: Kind, e: &str) -> Option<String> {
    e.ends_with("version outside the tested range").then(|| {
        format!(
            "This {} version hasn't been tested with WheelAI yet. An update to WheelAI will support it.",
            kind.name()
        )
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn install_help_only_for_what_installing_fixes() {
        for (kind, e) in [
            (Kind::Codex, "Install the Codex CLI"),
            (Kind::Codex, "Codex signature verification failed"),
            (Kind::Copilot, "Install the GitHub Copilot CLI"),
            (Kind::Copilot, "Copilot signature verification failed"),
            (Kind::Antigravity, "Install the Antigravity CLI"),
            (
                Kind::Antigravity,
                "Antigravity signature verification failed",
            ),
            #[cfg(not(windows))]
            (Kind::AnthropicSignIn, "Install the ant app"),
            #[cfg(not(windows))]
            (Kind::AnthropicSignIn, "ant signature verification failed"),
        ] {
            assert!(setup(kind, e).is_some(), "{e}");
            assert!(installable(&Link::Failed(e)));
        }
        for e in ["Sign in to Codex", "Cannot reach the AI"] {
            assert!(setup(Kind::Codex, e).is_none(), "{e}");
            assert!(!installable(&Link::Failed(e)));
        }
        assert!(setup(Kind::Copilot, "Copilot version outside the tested range").is_none());
        assert!(version_note(Kind::Copilot, "Copilot version outside the tested range").is_some());
        // Only the makers' installers and package managers: never npm, which isn't the signed build.
        for kind in Kind::ALL {
            let Some(s) = setup(kind, "Install the CLI") else {
                assert!(kind.door() != ai::Door::App || !kind.offered(), "{kind:?}");
                continue;
            };
            assert!(!s.ways.is_empty());
            assert!(s.ways.iter().all(|(_, line)| !line.contains("npm")));
        }
        // An old Codex is updated the same ways it is installed, on Windows only.
        assert_eq!(
            setup(Kind::Codex, "Update Codex to use its Windows sandbox").is_some(),
            cfg!(windows)
        );
    }
}
