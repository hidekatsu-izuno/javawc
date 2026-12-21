//! ResourceBundle class-path access depends on both the module's openness
//! and the candidate class actually present in that release. This table
//! grants no access to host JDK resources or unlinked modules.
pub(super) fn concealed(name: &str, release: i32) -> Option<&'static str> {
    let (base, locale) = name
        .split_once('_')
        .map_or((name, ""), |(base, locale)| (base, locale));
    if release < 9 || name.ends_with('_') {
        return None;
    }
    let root = locale.is_empty();
    let translated = root
        || matches!(locale, "de" | "ja" | "zh_CN")
        || (release <= 17
            && matches!(locale, "es" | "fr" | "it" | "ko" | "pt_BR" | "sv" | "zh_HK" | "zh_TW"));
    let legacy = release <= 21;
    match base {
        "sun.util.logging.resources.logging" if translated => Some("java.logging"),
        "sun.util.resources.CurrencyNames" if root || (legacy && locale == "en_US") => {
            Some("java.base")
        }
        "sun.util.resources.LocaleNames" | "sun.util.resources.TimeZoneNames"
            if root || (legacy && locale == "en") =>
        {
            Some("java.base")
        }
        "sun.text.resources.FormatData" if root || (legacy && matches!(locale, "en" | "en_US")) => {
            Some("java.base")
        }
        "sun.security.util.Resources" if legacy && translated => Some("java.base"),
        "com.sun.accessibility.internal.resources.accessibility"
            if translated || locale == "en" =>
        {
            Some("java.desktop")
        }
        "javax.accessibility.AccessibleResourceBundle" if root => Some("java.desktop"),
        _ => None,
    }
}
