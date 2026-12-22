//! Kinds of text, for the Usage page: decided from the action and the app the text was in, never
//! from the text. Improve prompt always counts as an AI prompt; otherwise a fixed table of app
//! ids says which kind an app is, and an app it doesn't name is Other. Browsers count as one
//! kind: WheelAI doesn't look at which site is open.
//!
//! Ids are matched without regard to case, and whole: a macOS bundle ID, a Windows Store package
//! family, or a Windows executable name. Only web apps a browser installs are matched by prefix.
//! Add an app with one line and a test; the ids checked on real installs are listed, with the
//! date, in docs/windows/compatibility.md.

/// What kind of text was rewritten.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Kind {
    Prompts,
    Messages,
    Emails,
    Documents,
    Code,
    Browser,
    Other,
}
impl Kind {
    /// Every kind, in the order the Usage page lists them.
    pub const ALL: [Kind; 7] = [
        Kind::Prompts,
        Kind::Messages,
        Kind::Emails,
        Kind::Documents,
        Kind::Code,
        Kind::Browser,
        Kind::Other,
    ];
    /// The id usage keeps; never changed once released.
    pub fn id(self) -> &'static str {
        match self {
            Kind::Prompts => "prompts",
            Kind::Messages => "messages",
            Kind::Emails => "emails",
            Kind::Documents => "documents",
            Kind::Code => "code",
            Kind::Browser => "browser",
            Kind::Other => "other",
        }
    }
    pub fn from_id(id: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.id() == id)
    }
    /// The name the Usage page shows.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Prompts => "AI prompts",
            Kind::Messages => "Messages",
            Kind::Emails => "Emails",
            Kind::Documents => "Documents",
            Kind::Code => "Code",
            Kind::Browser => "In a browser",
            Kind::Other => "Other",
        }
    }
}

use Kind::*;
/// App ids and their kind: macOS bundle IDs, then Windows package families and executables.
const APPS: &[(&str, Kind)] = &[
    // AI prompts
    ("com.openai.chat", Prompts),
    ("com.openai.codex", Prompts),
    ("com.anthropic.claudefordesktop", Prompts),
    ("ai.perplexity.mac", Prompts),
    ("com.todesktop.230313mzl4w4u92", Prompts),
    ("OpenAI.ChatGPT-Desktop_2p2nqsd0c76g0", Prompts),
    ("chatgpt.exe", Prompts),
    ("claude.exe", Prompts),
    ("perplexity.exe", Prompts),
    ("cursor.exe", Prompts),
    // Messages
    ("com.tinyspeck.slackmacgap", Messages),
    ("com.apple.MobileSMS", Messages),
    ("net.whatsapp.WhatsApp", Messages),
    ("ru.keepcoder.Telegram", Messages),
    ("com.tdesktop.Telegram", Messages),
    ("com.hnc.Discord", Messages),
    ("com.microsoft.teams2", Messages),
    ("com.microsoft.teams", Messages),
    ("org.whispersystems.signal-desktop", Messages),
    ("Cisco-Systems.Spark", Messages),
    ("slack.exe", Messages),
    ("ms-teams.exe", Messages),
    ("teams.exe", Messages),
    ("5319275A.WhatsAppDesktop_cv1g1gvanyjgm", Messages),
    ("whatsapp.exe", Messages),
    ("telegram.exe", Messages),
    ("discord.exe", Messages),
    ("signal.exe", Messages),
    // Emails
    ("com.apple.mail", Emails),
    ("com.microsoft.Outlook", Emails),
    ("com.readdle.smartemail-Mac", Emails),
    ("com.superhuman.electron", Emails),
    ("org.mozilla.thunderbird", Emails),
    ("com.zoho.mail.desktop", Emails),
    ("olk.exe", Emails),
    ("outlook.exe", Emails),
    ("thunderbird.exe", Emails),
    ("microsoft.windowscommunicationsapps_8wekyb3d8bbwe", Emails),
    // Documents
    ("com.apple.iWork.Pages", Documents),
    ("com.apple.iWork.Keynote", Documents),
    ("com.microsoft.Word", Documents),
    ("com.microsoft.Powerpoint", Documents),
    ("com.microsoft.onenote.mac", Documents),
    ("notion.id", Documents),
    ("md.obsidian", Documents),
    ("com.apple.Notes", Documents),
    ("com.apple.TextEdit", Documents),
    ("com.apple.Stickies", Documents),
    ("net.shinyfrog.bear", Documents),
    ("com.lukilabs.lukiapp", Documents),
    ("winword.exe", Documents),
    ("powerpnt.exe", Documents),
    ("onenote.exe", Documents),
    ("notion.exe", Documents),
    ("obsidian.exe", Documents),
    ("Microsoft.WindowsNotepad_8wekyb3d8bbwe", Documents),
    ("notepad.exe", Documents),
    ("wordpad.exe", Documents),
    // Code
    ("com.microsoft.VSCode", Code),
    ("com.apple.dt.Xcode", Code),
    ("dev.zed.Zed", Code),
    ("com.github.GitHubClient", Code),
    ("com.jetbrains.intellij", Code),
    ("com.jetbrains.pycharm", Code),
    ("com.jetbrains.WebStorm", Code),
    ("com.google.android.studio", Code),
    ("code.exe", Code),
    ("devenv.exe", Code),
    ("zed.exe", Code),
    ("githubdesktop.exe", Code),
    ("idea64.exe", Code),
    ("pycharm64.exe", Code),
    ("webstorm64.exe", Code),
    // Browsers
    ("com.apple.Safari", Browser),
    ("com.google.Chrome", Browser),
    ("com.microsoft.edgemac", Browser),
    ("org.mozilla.firefox", Browser),
    ("company.thebrowser.Browser", Browser),
    ("com.brave.Browser", Browser),
    ("com.operasoftware.Opera", Browser),
    ("com.vivaldi.Vivaldi", Browser),
    ("msedge.exe", Browser),
    ("chrome.exe", Browser),
    ("firefox.exe", Browser),
    ("brave.exe", Browser),
    ("opera.exe", Browser),
    ("vivaldi.exe", Browser),
    ("TheBrowserCompany.Arc_ttt1ap7aakyb4", Browser),
];
/// Web apps a browser installs as their own app: still a web page in a browser.
const WEB_APPS: &[&str] = &[
    "com.apple.Safari.WebApp.",
    "com.google.Chrome.app.",
    "com.microsoft.edgemac.app.",
];
/// Improve prompt's action id.
const IMPROVE_PROMPT: &str = "prompt";

/// The kind of text a result was, from its action and the app it went to.
pub fn kind_of(action: &str, app: &str) -> Kind {
    if action == IMPROVE_PROMPT {
        return Prompts;
    }
    let lower = app.to_ascii_lowercase();
    if let Some((_, k)) = APPS.iter().find(|(id, _)| id.eq_ignore_ascii_case(app)) {
        return *k;
    }
    if WEB_APPS
        .iter()
        .any(|p| lower.starts_with(&p.to_ascii_lowercase()) && lower.len() > p.len())
    {
        return Browser;
    }
    Other
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn apps_are_matched_whole_and_without_regard_to_case() {
        assert_eq!(kind_of("rephrase", "com.tinyspeck.slackmacgap"), Messages);
        assert_eq!(kind_of("rephrase", "COM.APPLE.MAIL"), Emails);
        assert_eq!(kind_of("shorten", "Slack.exe"), Messages);
        assert_eq!(kind_of("shorten", "com.apple.mail.helper"), Other);
        assert_eq!(kind_of("shorten", "microsoft.windowsnotepad"), Other);
        assert_eq!(
            kind_of("fix", "microsoft.windowsnotepad_8wekyb3d8bbwe"),
            Documents
        );
        assert_eq!(kind_of("fix", ""), Other);
        assert_eq!(kind_of("fix", "com.example.unknown"), Other);
    }
    #[test]
    fn improve_prompt_is_always_a_prompt_and_web_apps_are_browsers() {
        assert_eq!(kind_of("prompt", "com.apple.mail"), Prompts);
        assert_eq!(kind_of("prompt", ""), Prompts);
        assert_eq!(
            kind_of("fix", "com.apple.Safari.WebApp.EC662CFC-DD12-4B11"),
            Browser
        );
        assert_eq!(kind_of("fix", "com.apple.Safari.WebApp."), Other);
        assert_eq!(kind_of("fix", "com.google.Chrome.app.abcdef"), Browser);
    }
    #[test]
    fn the_table_is_well_formed() {
        let mut seen = std::collections::HashSet::new();
        for (id, _) in APPS {
            assert!(seen.insert(id.to_ascii_lowercase()), "{id} listed twice");
            assert!(id.chars().all(|c| c.is_ascii_graphic()), "{id}");
            if let Some(stem) = id.strip_suffix(".exe") {
                assert_eq!(*id, id.to_ascii_lowercase(), "executables are lower case");
                assert!(!stem.is_empty());
            }
        }
        for k in Kind::ALL {
            assert_eq!(Kind::from_id(k.id()), Some(k));
        }
        assert_eq!(Kind::from_id("prompt"), None);
    }
}
