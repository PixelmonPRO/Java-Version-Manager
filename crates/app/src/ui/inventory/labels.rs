use super::{Installation, Manager};
use gpui_kit::{TextRun, Window, font, px};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

pub(super) const BADGE_SLOT: f32 = 32.;
pub(super) struct RowLayout<'a> {
    pub(super) narrow: bool,
    pub(super) arch: bool,
    labels: HashMap<&'a Path, String>,
}

impl<'a> RowLayout<'a> {
    pub(super) fn new(window: &Window, items: &[&'a Installation], manager: &Manager) -> Self {
        let dense = manager.compact_rows();
        let width = window.viewport_size().width;
        let narrow = width < px(880.);
        let arch = width >= px(1000.);
        // Match the page insets, inspector, row padding, and fixed table columns.
        let outside = if narrow { 20. } else { 32. + 312. + 14. };
        let fixed = 2. + 32. + 122. + 46. + BADGE_SLOT + 10. + 115. + if arch { 62. } else { 0. };
        let fits = |text: &str, icon_width: f32| {
            text_width(window, text, px(if dense { 14. } else { 13. }))
                + outside
                + fixed
                + icon_width
                + 2.
                <= f32::from(width)
        };
        let mut seen = HashSet::new();
        let repeated: HashSet<_> = items
            .iter()
            .filter_map(|i| i.home.file_name())
            .filter(|name| !seen.insert(*name))
            .collect();
        let mut used = HashSet::new();
        let labels = items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let path = item.home.as_path();
                let name = path.file_name().unwrap_or_default();
                let label = if repeated.contains(name)
                    && let Some(parent) = path.parent()
                {
                    let folder = parent.file_name().unwrap_or(parent.as_os_str());
                    format!("{} / {}", folder.to_string_lossy(), name.to_string_lossy())
                } else {
                    name.to_string_lossy().into_owned()
                };
                let profile = manager.profile(path);
                let icon_width = if dense && profile.is_some_and(|p| p.favorite) {
                    21.
                } else {
                    0.
                };
                let label = if dense && let Some(profile) = profile.filter(|p| !p.name.is_empty()) {
                    profile.name.clone()
                } else {
                    label
                };
                (
                    path,
                    unique_label(&label, index, &mut used, &|text| fits(text, icon_width)),
                )
            })
            .collect();
        Self {
            narrow,
            arch,
            labels,
        }
    }

    pub(super) fn caption(&self, path: &Path) -> String {
        self.labels.get(path).cloned().unwrap_or_default()
    }
}

fn text_width(window: &Window, text: &str, size: gpui_kit::Pixels) -> f32 {
    let run = TextRun {
        len: text.len(),
        font: font("Segoe UI"),
        color: gpui_kit::Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };

    let line = window.text_system().layout_line(text, size, &[run], None);
    f32::from(line.width)
}
pub(in crate::ui) fn inspector_path(window: &Window, home: &Path) -> String {
    fit_path(home, |s| text_width(window, s, px(14.)) <= 266.)
}

pub(in crate::ui) fn compact_path(window: &Window, home: &Path) -> String {
    // Page padding, card border and padding, plus two pixels for rounding.
    const INSETS: f32 = 2. * (10. + 1. + 9. + 1.);
    let width = f32::from(window.viewport_size().width) - INSETS;
    fit_path(home, |s| text_width(window, s, px(14.)) <= width)
}

fn fit_path(home: &Path, fits: impl Fn(&str) -> bool) -> String {
    let path = home.display().to_string();
    if fits(&path) {
        return path;
    }
    let Some(folder) = home.file_name() else {
        return shorten(&path, fits);
    };
    let root = home.ancestors().last().unwrap_or(home);
    let prefix = root.join("…").display().to_string();
    let folder = shorten(&folder.to_string_lossy(), |name| {
        fits(&format!(r"{prefix}\{name}"))
    });
    format!(r"{prefix}\{folder}")
}

fn unique_label(
    label: &str,
    index: usize,
    used: &mut HashSet<String>,
    fits: &impl Fn(&str) -> bool,
) -> String {
    let mut prefix = String::new();
    let mut number = index.saturating_add(1);
    loop {
        let text = shorten(label, |s| fits(&format!("{prefix}{s}")));
        let candidate = format!("{prefix}{text}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        prefix = format!("№{number}  ");
        number = number.saturating_add(1);
    }
}

fn shorten(label: &str, fits: impl Fn(&str) -> bool) -> String {
    if fits(label) {
        return label.to_owned();
    }
    let mut low = 0usize;
    let length = label.chars().count();
    let mut high = length;
    let mut best = String::from("…");
    while low < high {
        let keep = low.midpoint(high);
        let head: String = label.chars().take(keep.div_ceil(2)).collect();
        let tail: String = label
            .chars()
            .skip(length.saturating_sub(keep / 2))
            .collect();
        let separators = ['.', '-', ' ', '_', '/', '·'];
        let candidate = format!(
            "{}…{}",
            head.trim_end_matches(separators),
            tail.trim_start_matches(separators)
        );
        if fits(&candidate) {
            low = keep.saturating_add(1);
            best = candidate;
        } else {
            high = keep;
        }
    }
    best
}

#[test]
fn narrow_labels_keep_java_build_and_platform() {
    let fits = |s: &str| s.chars().count() <= 26;
    let plain = shorten("zulu8.92.0.19-ca-jre8.0.482-win_x64", fits);
    let fx = shorten("zulu8.92.0.21-ca-fx-jre8.0.482-win_x64", fits);
    assert_ne!(plain, fx);
    assert!(plain.starts_with("zulu8.92.0.19"));
    assert!(fx.ends_with("482-win_x64"));
    assert!(!fx.contains("…."));
    assert_eq!(shorten("Версия-17", fits), "Версия-17");
}

#[test]
fn matching_ends_remain_distinct_when_only_middle_differs() {
    let mut used = HashSet::new();
    let fits = |s: &str| s.chars().count() <= 20;
    let first = unique_label("same-parent-1/jdk-25.0.5.1", 0, &mut used, &fits);
    let second = unique_label("same-parent-2/jdk-25.0.5.1", 1, &mut used, &fits);
    assert_ne!(first, second);
    assert!(fits(&first) && fits(&second));
}

#[cfg(windows)]
#[test]
fn compact_path_preserves_drive_and_leaf_with_proportional_widths() {
    let home = Path::new(r"D:\Очень длинный путь\jdk\temurin-21-x64");
    let measure = |s: &str| {
        s.chars()
            .map(|c| if c.is_ascii() { 1 } else { 2 })
            .sum::<usize>()
    };
    let expected = r"D:\…\temurin-21-x64";
    assert_eq!(
        fit_path(home, |s| measure(s) <= measure(expected)),
        expected
    );
    assert_eq!(
        fit_path(home, |s| measure(s) <= measure(&home.to_string_lossy())),
        home.to_string_lossy()
    );
    let tiny = fit_path(home, |s| measure(s) <= 14);
    assert!(tiny.starts_with(r"D:\…\") && tiny.ends_with("x64") && measure(&tiny) <= 14);
}
