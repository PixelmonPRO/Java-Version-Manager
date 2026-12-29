//! Desktop language selection. CLI output keeps its existing Russian contract.
use std::sync::atomic::{AtomicU8, Ordering};

/// Messages compiled from the seven catalogues with checked format arguments.
pub mod text {
    include!(concat!(env!("OUT_DIR"), "/messages.rs"));
}

/// Supported display languages, with the canonical spelling used by Windows.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[repr(u8)]
pub enum Language {
    /// Russian.
    #[serde(rename = "ru")]
    Ru,
    /// English.
    #[serde(rename = "en")]
    En,
    /// German.
    #[serde(rename = "de")]
    De,
    /// Spanish.
    #[serde(rename = "es")]
    Es,
    /// French.
    #[serde(rename = "fr")]
    Fr,
    /// Brazilian Portuguese.
    #[serde(rename = "pt-BR")]
    PtBr,
    /// Simplified Chinese.
    #[serde(rename = "zh-CN")]
    ZhCn,
}

impl Language {
    /// Display order in the language menu.
    pub const ALL: [Self; 7] = [
        Self::Ru,
        Self::En,
        Self::De,
        Self::Es,
        Self::Fr,
        Self::PtBr,
        Self::ZhCn,
    ];

    /// Name readable even when the current interface language is unfamiliar.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ru => "Русский",
            Self::En => "English",
            Self::De => "Deutsch",
            Self::Es => "Español",
            Self::Fr => "Français",
            Self::PtBr => "Português (Brasil)",
            Self::ZhCn => "简体中文",
        }
    }

    /// Tag passed to the widget library.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Ru => "ru",
            Self::En => "en",
            Self::De => "de",
            Self::Es => "es",
            Self::Fr => "fr",
            Self::PtBr => "pt-BR",
            Self::ZhCn => "zh-CN",
        }
    }

    /// Match a Windows language tag without confusing region settings with user preferences.
    #[must_use]
    pub fn from_tag(tag: &str) -> Option<Self> {
        let tag = tag.trim().to_ascii_lowercase();
        let mut parts = tag.split(['-', '_']);
        match parts.next()? {
            "ru" => Some(Self::Ru),
            "en" => Some(Self::En),
            "de" => Some(Self::De),
            "es" => Some(Self::Es),
            "fr" => Some(Self::Fr),
            "pt" => Some(Self::PtBr),
            "zh" => match parts.next() {
                Some("hant" | "tw" | "hk" | "mo") => None,
                _ => Some(Self::ZhCn),
            },
            _ => None,
        }
    }

    /// Pick the first supported UI language in the user's preference order.
    pub fn preferred(tags: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        tags.into_iter()
            .find_map(|tag| Self::from_tag(tag.as_ref()))
            .unwrap_or(Self::En)
    }
}

// Only the language discriminant is shared with background tasks, never a mutable catalogue.
static ACTIVE: AtomicU8 = AtomicU8::new(Language::Ru as u8);

/// Switch the language for subsequently rendered labels and new task messages.
pub fn activate(language: Language) {
    ACTIVE.store(language as u8, Ordering::Relaxed);
}

/// Active interface language in this process.
#[must_use]
pub fn current() -> Language {
    let active = ACTIVE.load(Ordering::Relaxed);
    Language::ALL
        .into_iter()
        .find(|language| *language as u8 == active)
        .unwrap_or(Language::En)
}

#[cfg(test)]
mod tests {
    use super::Language;

    #[test]
    fn preferred_display_languages_respect_order_and_script() {
        assert_eq!(
            Language::preferred(["it-IT", "es-MX", "de-AT"]),
            Language::Es
        );
        assert_eq!(
            Language::preferred(["zh-Hant-TW", "pt_PT", "en"]),
            Language::PtBr
        );
        assert_eq!(Language::preferred(["ZH-Hans-CN"]), Language::ZhCn);
        assert_eq!(Language::preferred(["zh-HK", "fr-CA"]), Language::Fr);
        assert_eq!(
            Language::preferred(["unknown", "english", ""]),
            Language::En
        );
        assert_eq!(
            Language::preferred(std::iter::empty::<String>()),
            Language::En
        );
    }

    #[test]
    fn saved_codes_and_widget_locale_agree() -> serde_json::Result<()> {
        for language in Language::ALL {
            assert_eq!(serde_json::to_value(language)?, language.code());
            assert_eq!(Language::from_tag(language.code()), Some(language));
        }
        Ok(())
    }
}
