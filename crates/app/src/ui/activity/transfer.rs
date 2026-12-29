use super::{Activity, Manager, STEPS, stage_details};
use crate::ui::{
    Page, Palette,
    settings::{Choice, SUPPLIERS},
    style::{column, row},
    vendor::Vendor,
};
use gpui_kit::{
    AnyElement, Div, FontWeight, IntoElement, ParentElement, Pixels, SharedString, Styled,
    base::Progress as MeasuredProgress,
    component::{Sizable as _, progress::Progress},
    div,
    prelude::FluentBuilder as _,
    px, relative, rgb,
};
use java_manager_core::i18n::text;
use java_manager_packages::InstallStage;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui) struct Build {
    pub(super) vendor: Vendor,
    pub(super) title: SharedString,
    pub(super) page: Page,
    pub(super) manager: bool,
}

impl Build {
    pub(in crate::ui) fn manager(version: &str) -> Self {
        Self {
            manager: true,
            ..Self::update("Java Version Manager", version)
        }
    }
    pub(in crate::ui) fn update(label: &str, version: &str) -> Self {
        Self {
            vendor: Vendor::named(label),
            title: format!("{label} · {version}").into(),
            page: Page::Updates,
            manager: false,
        }
    }
}

pub(in crate::ui) struct Transfer {
    pub(in crate::ui) build: Build,
    pub(in crate::ui) stage: Option<InstallStage>,
}

impl Transfer {
    pub(in crate::ui) fn catalog_title(choice: Choice) -> String {
        let vendor = SUPPLIERS
            .into_iter()
            .find(|&(_, id)| id == choice.vendor)
            .map_or(choice.vendor, |(name, _)| name);
        format!(
            "{vendor}  ·  {} {}{}",
            choice.kind.to_ascii_uppercase(),
            choice.version,
            if choice.fx { " + JavaFX" } else { "" }
        )
    }

    pub(in crate::ui) fn catalog(choice: Choice, stage: Option<InstallStage>) -> Self {
        Self {
            build: Build {
                vendor: Vendor::named(choice.vendor),
                title: Self::catalog_title(choice).into(),
                page: Page::Catalog,
                manager: false,
            },
            stage,
        }
    }

    pub(super) fn details(&self) -> (u8, String) {
        if self.build.manager && self.stage == Some(InstallStage::Verify) {
            return (2, text::manager_verifying().into());
        }
        self.stage
            .map_or_else(|| (0, text::looking_up().into()), stage_details)
    }

    pub(super) fn percentage(&self) -> Option<u8> {
        match self.stage {
            Some(InstallStage::Download {
                received,
                total: Some(size),
            }) => percent(received, size),
            _ => None,
        }
    }
}

fn percent(done: u64, total: u64) -> Option<u8> {
    if done > total {
        return None;
    }
    let value = (u128::from(done) * 100).checked_div(u128::from(total))?;
    u8::try_from(value).ok()
}

impl Activity {
    pub(super) fn percentage(&self) -> Option<u8> {
        match *self {
            Self::Checks { done, total } => percent(done.try_into().ok()?, total.try_into().ok()?),
            Self::Transfer(ref transfer) => transfer.percentage(),
            Self::Message(_) => None,
        }
    }
}

pub(super) fn meter(
    id: &'static str,
    label: String,
    percentage: Option<u8>,
    p: Palette,
    height: Pixels,
) -> AnyElement {
    let Some(value) = percentage else {
        return Progress::new(id)
            .accessibility_label(label)
            .color(rgb(p.accent))
            .with_size(height)
            .loading(true)
            .into_any_element();
    };
    let value = f32::from(value);
    MeasuredProgress::new(id)
        .value(value)
        .accessibility_label(label)
        .w_full()
        .h(height)
        .rounded(height)
        .bg(rgb(p.line))
        .child(
            div()
                .w(relative(value * 0.01))
                .h_full()
                .rounded(height)
                .bg(rgb(p.accent)),
        )
        .into_any_element()
}

fn stages(step: u8, p: Palette) -> Div {
    let connector = |after: u8| {
        let line = div().flex_1().h(px(2.));
        if after == 0 || after == STEPS {
            line
        } else {
            line.bg(rgb(if after < step { p.accent } else { p.line }))
        }
    };
    let mut stages = row().w_full();
    for (index, (symbol, label)) in (1..=STEPS).zip([
        ("cloud-download", text::stage_download()),
        ("file-check", text::stage_verify()),
        ("package-open", text::stage_extract()),
        ("package-check", text::installation()),
    ]) {
        let active = index == step;
        let done = index < step;
        let (fill, ink) = if active {
            (p.accent, p.bg)
        } else if done {
            (p.selected, p.accent)
        } else {
            (p.bg, p.muted)
        };
        let marker = row()
            .size(px(28.))
            .flex_shrink_0()
            .rounded(px(14.))
            .justify_center()
            .bg(rgb(fill))
            .child(
                p.icon(if done { "check" } else { symbol })
                    .text_color(rgb(ink)),
            );
        stages = stages.child(
            column()
                .flex_1()
                .items_center()
                .gap(px(4.))
                .child(
                    row()
                        .w_full()
                        .gap(px(8.))
                        .child(connector(index.saturating_sub(1)))
                        .child(marker)
                        .child(connector(index)),
                )
                .child(p.caption(label).max_w_full().truncate().when(active, |b| {
                    b.text_color(rgb(p.accent))
                        .font_weight(FontWeight::SEMIBOLD)
                })),
        );
    }
    stages
}

impl Manager {
    pub(in crate::ui) fn transfer_card(&self, transfer: Transfer) -> Div {
        let p = self.colors;
        let (step, description) = transfer.details();
        let percent = transfer.percentage();
        let Build { title, vendor, .. } = transfer.build;
        let label = format!("{title} · {description}");
        let mut heading = row().gap(px(9.)).child(vendor.badge(p, 30.)).child(
            div()
                .flex_1()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        );
        if step > 0 {
            heading = heading.child(p.caption(format!("{step}/{STEPS}")));
        }
        if let Some(value) = percent {
            heading = heading.child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.accent))
                    .child(format!("{value}%")),
            );
        }
        let mut card = column()
            .flex_shrink_0()
            .gap(px(9.))
            .p(px(13.))
            .bg(rgb(p.panel))
            .rounded(px(8.))
            .child(heading)
            .child(p.caption(description))
            .child(meter("catalog-progress", label, percent, p, px(6.)));
        if step > 0 {
            card = card.child(stages(step, p));
        }
        card
    }
}

#[test]
fn download_progress_never_guesses_or_rounds_up_to_completion() {
    assert_eq!(percent(0, 0), None);
    assert_eq!(percent(51, 50), None);
    assert_eq!(percent(25, 100), Some(25));
    assert_eq!(percent(u64::MAX - 1, u64::MAX), Some(99));
    assert_eq!(percent(80, 80), Some(100));
    assert_eq!(
        Transfer::catalog(
            Choice::default(),
            Some(InstallStage::Download {
                received: 28,
                total: None
            })
        )
        .percentage(),
        None
    );
    assert_eq!(
        Transfer::catalog(Choice::default(), Some(InstallStage::Verify)).percentage(),
        None
    );
    assert_eq!(
        Activity::Checks { done: 2, total: 3 }.percentage(),
        Some(66)
    );
}

#[test]
fn lookup_and_download_show_the_same_catalog_build() {
    let choice = Choice {
        vendor: "graalvm-ce",
        version: 21,
        kind: "jre",
        fx: true,
    };
    let lookup = Transfer::catalog(choice, None);
    let download = Transfer::catalog(
        choice,
        Some(InstallStage::Download {
            received: 1_048_576,
            total: Some(4_194_304),
        }),
    );
    assert_eq!(lookup.build, download.build);
    assert_eq!(lookup.build.vendor, Vendor::GraalVmCe);
    assert_eq!(lookup.build.page, Page::Catalog);
    assert!(lookup.build.title.contains("GraalVM CE"));
    assert!(lookup.build.title.contains("JRE 21 + JavaFX"));
    assert_eq!(lookup.percentage(), None);
    assert_eq!(download.percentage(), Some(25));
    assert_eq!(
        download.details().1,
        text::downloading(format!(
            "{} / {}",
            text::mebibytes(1, 0),
            text::mebibytes(4, 0)
        ))
    );
}

#[test]
fn update_uses_the_target_version_and_vendor_from_the_package_label() {
    let build = Build::update("BellSoft Liberica · JDK + JavaFX", "21.0.9+10");
    assert_eq!(build.vendor, Vendor::Liberica);
    assert_eq!(build.page, Page::Updates);
    assert!(build.title.contains("JDK + JavaFX"));
    assert!(build.title.contains("21.0.9+10"));
}
