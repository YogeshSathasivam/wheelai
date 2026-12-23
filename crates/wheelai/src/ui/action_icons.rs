//! Which icon each action shows: a built-in's own, or the one picked for a saved action.
use crate::icons::*;
use rune::Icon;

/// Saved actions' icons, by action id: the names `wheelai_core::ICONS` allows.
pub type Own = Vec<(String, String)>;
pub fn own_icons(p: &wheelai_core::Preferences) -> Own {
    p.saved
        .iter()
        .map(|a| (a.id.clone(), a.icon.clone()))
        .collect()
}
/// The icons a saved action can have, in the order the picker shows them.
pub const OWN_ICONS: [(&str, &Icon); 14] = [
    ("sparkle", &SPARK),
    ("magic-wand", &WAND),
    ("heart", &HEART),
    ("star", &STAR),
    ("lightning", &BOLT),
    ("rocket-launch", &ROCKET),
    ("coffee", &COFFEE),
    ("code", &CODE),
    ("envelope-simple", &MAIL),
    ("book-open", &BOOK),
    ("graduation-cap", &CAP),
    ("music-notes", &MUSIC),
    ("leaf", &LEAF),
    ("hand-waving", &WAVE),
];
/// A saved action's icon by name; the spark when it has none.
pub fn own_icon(name: &str) -> &'static Icon {
    OWN_ICONS
        .iter()
        .find(|(n, _)| *n == name)
        .map_or(&SPARK, |(_, i)| i)
}
/// The glyph for an action id: a built-in's own, or the one picked for a saved action.
pub fn action_icon(id: &str, own: &Own) -> &'static Icon {
    if let Some((_, name)) = own.iter().find(|(i, _)| i == id) {
        return own_icon(name);
    }
    match id {
        "wheel" => &WHEEL,
        "pause" => &PAUSE,
        "rephrase" => &REPHRASE,
        "shorten" => &SHORTEN,
        "grammar" => &CHECK,
        "professional" => &BRIEFCASE,
        "friendly" => &SMILE,
        "expand" => &EXPAND,
        "translate" => &GLOBE,
        _ => &SPARK,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_allowed_icon_is_drawn() {
        let names: Vec<_> = super::OWN_ICONS.iter().map(|(n, _)| *n).collect();
        assert_eq!(names, wheelai_core::ICONS);
    }
}
