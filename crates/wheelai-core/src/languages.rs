//! Translation targets: English names the AI is asked for, with each language's own name so a
//! search for "Español" or "தமிழ்" finds it too.
pub const LANGUAGES: &[(&str, &str)] = &[
    ("English", "English"),
    ("Spanish", "Español"),
    ("French", "Français"),
    ("German", "Deutsch"),
    ("Portuguese", "Português"),
    ("Italian", "Italiano"),
    ("Dutch", "Nederlands"),
    ("Hindi", "हिन्दी"),
    ("Tamil", "தமிழ்"),
    ("Telugu", "తెలుగు"),
    ("Kannada", "ಕನ್ನಡ"),
    ("Malayalam", "മലയാളം"),
    ("Marathi", "मराठी"),
    ("Bengali", "বাংলা"),
    ("Gujarati", "ગુજરાતી"),
    ("Punjabi", "ਪੰਜਾਬੀ"),
    ("Urdu", "اردو"),
    ("Arabic", "العربية"),
    ("Chinese (Simplified)", "简体中文"),
    ("Chinese (Traditional)", "繁體中文"),
    ("Japanese", "日本語"),
    ("Korean", "한국어"),
    ("Indonesian", "Bahasa Indonesia"),
    ("Malay", "Bahasa Melayu"),
    ("Thai", "ไทย"),
    ("Vietnamese", "Tiếng Việt"),
    ("Filipino", "Filipino"),
    ("Russian", "Русский"),
    ("Ukrainian", "Українська"),
    ("Polish", "Polski"),
    ("Turkish", "Türkçe"),
    ("Greek", "Ελληνικά"),
    ("Hebrew", "עברית"),
    ("Persian", "فارسی"),
    ("Swedish", "Svenska"),
    ("Norwegian", "Norsk"),
    ("Danish", "Dansk"),
    ("Finnish", "Suomi"),
    ("Czech", "Čeština"),
    ("Romanian", "Română"),
    ("Hungarian", "Magyar"),
    ("Swahili", "Kiswahili"),
];

/// The native name of a listed language.
pub fn native(name: &str) -> Option<&'static str> {
    LANGUAGES.iter().find(|l| l.0 == name).map(|l| l.1)
}
/// Languages matching `query`, recent ones first: by the start of any word of either name.
pub fn languages(query: &str, recent: &[String]) -> Vec<String> {
    let q = query.trim().to_lowercase();
    let hit = |name: &str| {
        q.is_empty()
            || [name, native(name).unwrap_or_default()].iter().any(|n| {
                let n = n.to_lowercase();
                n.starts_with(&q)
                    || n.split(|c: char| !c.is_alphanumeric())
                        .any(|w| !w.is_empty() && w.starts_with(&q))
            })
    };
    let mut out: Vec<String> = recent.iter().filter(|r| hit(r)).cloned().collect();
    for (name, _) in LANGUAGES {
        if hit(name) && !out.iter().any(|o| o == name) {
            out.push((*name).into())
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search() {
        let recent = vec!["Tamil".to_string()];
        assert_eq!(languages("", &recent)[0], "Tamil");
        assert_eq!(languages("", &recent).len(), LANGUAGES.len());
        assert_eq!(languages("spa", &[]), ["Spanish"]);
        assert_eq!(languages("españ", &[]), ["Spanish"]);
        assert_eq!(languages("trad", &[]), ["Chinese (Traditional)"]);
        assert!(languages("chi", &[]).len() == 2);
        assert!(languages("zzz", &[]).is_empty());
    }
}
