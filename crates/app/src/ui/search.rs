use super::{Installation, Manager, inventory::kind_name, settings::Profile};
use gpui_kit::{Context, Focusable, Window};
use java_manager_core::i18n::text;

use regex::{Regex, RegexBuilder};

#[derive(Default)]
pub(super) enum Query {
    #[default]
    Empty,
    Words(String),
    Pattern(Regex),
    Invalid {
        regex: bool,
        reason: &'static str,
    },
}

impl Query {
    pub(super) fn new(value: &str, regex: bool) -> Self {
        if value.len() > 2048 {
            return Self::Invalid {
                regex,
                reason: text::long_query(),
            };
        }
        if !regex {
            return if value.trim().is_empty() {
                Self::Empty
            } else {
                Self::Words(value.to_lowercase())
            };
        }
        match RegexBuilder::new(value)
            .case_insensitive(true)
            .size_limit(1024 * 1024)
            .dfa_size_limit(1024 * 1024)
            .build()
        {
            Ok(pattern) => Self::Pattern(pattern),
            Err(error) => Self::Invalid {
                regex,
                reason: match error {
                    regex::Error::CompiledTooBig(_) => text::complex_regex(),
                    _ => text::invalid_regex(),
                },
            },
        }
    }

    pub(super) const fn regex(&self) -> bool {
        matches!(self, Self::Pattern(_) | Self::Invalid { regex: true, .. })
    }

    pub(super) fn matches(&self, item: &Installation, profile: Option<&Profile>) -> bool {
        let fields = [
            Some(kind_name(&item.kind)),
            item.version.as_deref(),
            item.vendor.as_deref(),
            item.provider.as_deref(),
            item.arch.as_deref(),
            item.home.to_str(),
        ];
        let mut fields = fields
            .into_iter()
            .flatten()
            .chain(profile.into_iter().flat_map(Profile::fields));
        match self {
            Self::Empty => true,
            Self::Invalid { .. } => false,
            Self::Pattern(pattern) => fields.any(|field| pattern.is_match(field)),
            Self::Words(query) => {
                let mut text = String::new();
                for field in fields {
                    text.push_str(field);
                    text.push(' ');
                }
                let text = text.to_lowercase();
                query.split_whitespace().all(|word| {
                    if word.bytes().all(|b| b.is_ascii_digit()) {
                        let version = item.version.as_deref().unwrap_or_default();
                        let modern = version.strip_prefix("1.").unwrap_or(version);
                        modern.split(|c: char| !c.is_ascii_digit()).next() == Some(word)
                    } else {
                        text.contains(word)
                    }
                })
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(super) enum SearchKey {
    Input,
    Manager,
    Clear,
    Select { last: bool },
}

fn route(key: &str, ctrl: bool, focused: bool, composing: bool) -> SearchKey {
    match (focused, composing, ctrl, key) {
        (true, true, _, _) | (true, false, true, "delete") => SearchKey::Input,
        (true, false, false, "escape") => SearchKey::Clear,
        (true, false, false, "enter" | "down" | "up") => SearchKey::Select { last: key == "up" },
        _ => SearchKey::Manager,
    }
}

impl Manager {
    pub(super) fn search_key(
        &mut self,
        key: &str,
        ctrl: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> SearchKey {
        let input = self.search.read(cx);
        let target = route(
            key,
            ctrl,
            input.focus_handle(cx).is_focused(window),
            input.is_composing(),
        );
        match target {
            SearchKey::Clear => {
                self.query = Query::default();
                self.search
                    .update(cx, |input, cx| input.set_value("", window, cx));
            }
            SearchKey::Select { last } => {
                let rows = self.visible(cx);
                let index = if last {
                    rows.len().saturating_sub(1)
                } else {
                    0
                };
                let Some(row) = rows.get(index) else {
                    return target;
                };
                self.selected = Some(row.home.clone());
                self.reveal.reset();
            }
            SearchKey::Input | SearchKey::Manager => return target,
        }
        self.focus.focus(window, cx);
        cx.notify();
        target
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, io};

    #[test]
    fn composition_leaves_keys_with_input_even_for_manager_shortcuts() {
        for key in [
            "enter", "escape", "up", "down", "left", "right", "f", "r", "delete", "i",
        ] {
            for ctrl in [false, true] {
                assert_eq!(route(key, ctrl, true, true), SearchKey::Input);
                assert_eq!(route(key, ctrl, false, true), SearchKey::Manager);
            }
        }
        assert_eq!(route("delete", true, true, false), SearchKey::Input);
        assert_eq!(route("delete", true, false, false), SearchKey::Manager);
        assert_eq!(route("escape", false, true, false), SearchKey::Clear);
        assert_eq!(
            route("up", false, true, false),
            SearchKey::Select { last: true }
        );
        assert_eq!(route("f", true, true, false), SearchKey::Manager);
    }

    fn matches(item: &Installation, profile: Option<&Profile>, query: &str) -> bool {
        Query::new(query, false).matches(item, profile)
    }

    #[test]
    fn words_can_span_installation_path_and_profile() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let home = tmp.path().join("Program Files").join("ZULU");
        fs::create_dir_all(home.join("bin"))?;
        fs::write(home.join("bin/java.exe"), [])?;
        fs::write(home.join("bin/javac.exe"), [])?;
        fs::write(
            home.join("release"),
            "JAVA_VERSION=21.0.1\nIMPLEMENTOR=Azul Systems\nOS_ARCH=x86_64",
        )?;
        let inventory = java_manager_core::scan(&[home], None)?;
        let [java] = inventory.installations.as_slice() else {
            return Err(io::Error::other("Expected one installation"));
        };
        let profile = Profile {
            group: text::work().into(),
            alias: "Build".into(),
            ..Profile::default()
        };
        assert!(matches(
            java,
            Some(&profile),
            "работа   x86_64\tbuild 21 azul jdk"
        ));
        assert!(matches(
            java,
            None,
            &format!("program files{}zulu", std::path::MAIN_SEPARATOR)
        ));
        assert!(matches(java, None, "  "));
        assert!(!matches(java, None, "build 21"));
        assert!(!matches(java, Some(&profile), "работа jre"));
        assert!(matches(java, None, "JDK 21"));
        assert!(matches(java, None, "21"));
        assert!(!matches(java, None, "2"));
        assert!(!matches(java, None, "Zulu 8"));
        let anchored = Query::new("^21[.]", true);
        assert!(anchored.matches(java, None));
        assert!(Query::new("^AZUL", true).matches(java, None));
        assert!(Query::new("^раБОТА$", true).matches(java, Some(&profile)));
        let mut legacy = inventory
            .installations
            .into_iter()
            .next()
            .ok_or_else(|| io::Error::other("missing Java"))?;
        legacy.version = Some("1.8.0_412".into());
        assert!(matches(&legacy, None, "Zulu 8"));
        assert!(!anchored.matches(&legacy, None));
        Ok(())
    }
    #[test]
    fn malformed_or_expensive_queries_are_recoverable() {
        for value in ["[", r"(?:\w{999}){999}", &"a".repeat(4096)] {
            let query = Query::new(value, true);
            assert!(matches!(query, Query::Invalid { .. }));
            assert!(query.regex());
        }
        assert!(matches!(Query::new("[", false), Query::Words(_)));
        assert!(!Query::default().regex());
    }
}
