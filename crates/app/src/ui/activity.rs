mod banner;
mod transfer;
use super::{
    Manager,
    style::{column, row},
};
use gpui_kit::{
    Context, Div, ParentElement, Styled, Task, component::spinner::Spinner, div, px, rgb,
};
use java_manager_core::i18n::text;
use java_manager_packages::InstallStage;
use std::time::Duration;
pub(super) use transfer::{Build, Transfer};

const STEPS: u8 = 4;

pub(super) enum Activity {
    Message(String),
    Checks { done: usize, total: usize },
    Transfer(Transfer),
}

impl Activity {
    pub(super) fn message(text: impl Into<String>) -> Self {
        Self::Message(text.into())
    }

    const fn priority(&self) -> u8 {
        match self {
            Self::Transfer(Transfer {
                stage: Some(InstallStage::Download { .. }),
                ..
            }) => 3,
            Self::Transfer(Transfer { stage: Some(_), .. }) => 2,
            Self::Transfer(_) => 1,
            Self::Message(_) | Self::Checks { .. } => 0,
        }
    }
}

fn displayed<const N: usize>(operations: [Option<Activity>; N]) -> Option<(Activity, usize)> {
    let count = operations.iter().flatten().count();
    let first = operations
        .into_iter()
        .rev()
        .flatten()
        .max_by_key(Activity::priority)?;
    Some((first, count.saturating_sub(1)))
}

pub(super) fn amount(bytes: u64) -> String {
    const MIB: u64 = 1024 * 1024;
    if bytes < MIB {
        text::bytes(bytes)
    } else {
        text::mebibytes(bytes / MIB, (bytes % MIB).saturating_mul(10) / MIB)
    }
}

fn stage_details(stage: InstallStage) -> (u8, String) {
    match stage {
        InstallStage::Download { received: 0, .. } => (1, text::connecting().into()),
        InstallStage::Download { received, total } => {
            let amount = amount(received);
            let sizes = match total.filter(|size| *size >= received) {
                Some(size) => format!("{amount} / {}", self::amount(size)),
                None => amount,
            };
            (1, text::downloading(sizes))
        }
        InstallStage::Verify => (2, text::checking_archive().into()),
        InstallStage::Extract => (3, text::extracting().into()),
        InstallStage::Install => (4, text::installing().into()),
    }
}
pub(super) fn refresh_progress(cx: &Context<'_, Manager>) -> Task<()> {
    cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(100))
                .await;
            let Some(entity) = this.upgrade() else {
                return;
            };
            entity.update(cx, |_, cx| cx.notify());
        }
    })
}

impl Manager {
    pub(super) fn activity_bar(
        &self,
        visible_page: Option<super::Page>,
        cx: &Context<'_, Self>,
    ) -> Div {
        let operations = [
            self.storage.activity().map(Activity::message),
            self.catalog
                .background_transfer(visible_page)
                .map(Activity::Transfer),
            self.environment.activity().map(Activity::message),
            self.project_busy
                .then(|| Activity::message(text::project_busy())),
            self.scan
                .as_ref()
                .map(|_| Activity::message(text::scanning())),
            self.updates.activity(),
        ];
        let Some((first, more)) = displayed(operations) else {
            return div().h(px(0.));
        };
        let percentage = first.percentage();
        let text = match first {
            Activity::Checks { done, total } => text::checking_updates(done, total),
            Activity::Message(text) => text,
            Activity::Transfer(transfer) => return self.transfer_banner(transfer, more, cx),
        };
        let p = self.colors;
        let mut bar = row()
            .flex_shrink_0()
            .h(px(28.))
            .gap(px(8.))
            .px(px(16.))
            .bg(rgb(p.selected))
            .text_color(rgb(p.accent))
            .child(Spinner::new().color(rgb(p.accent).into()))
            .child(div().flex_1().min_w_0().truncate().child(text.clone()));
        if let Some(value) = percentage {
            bar = bar.child(
                div()
                    .flex_shrink_0()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(format!("{value}%")),
            );
        }
        if more > 0 {
            bar = bar.child(p.caption(format!("+{more}")).flex_shrink_0());
        }
        column()
            .h(px(32.))
            .flex_shrink_0()
            .child(bar)
            .child(transfer::meter(
                "activity-progress",
                text,
                percentage,
                p,
                px(4.),
            ))
    }
}

#[test]
fn archive_stages_show_the_step_reported_by_the_installer() {
    for (stage, number) in [
        (
            InstallStage::Download {
                received: 0,
                total: None,
            },
            1,
        ),
        (
            InstallStage::Download {
                received: 1_048_575,
                total: None,
            },
            1,
        ),
        (
            InstallStage::Download {
                received: 2_097_151,
                total: None,
            },
            1,
        ),
        (InstallStage::Verify, 2),
        (InstallStage::Extract, 3),
        (InstallStage::Install, 4),
    ] {
        assert_eq!(stage_details(stage).0, number);
    }
    assert!(
        stage_details(InstallStage::Download {
            received: 1_048_575,
            total: None
        })
        .1
        .contains("1048575")
    );
    assert!(
        stage_details(InstallStage::Download {
            received: 2_097_151,
            total: None
        })
        .1
        .contains("1,9")
    );
}

#[test]
fn download_is_visible_during_other_background_tasks() {
    let download = Transfer::catalog(
        super::settings::Choice::default(),
        Some(InstallStage::Download {
            received: 134,
            total: None,
        }),
    );
    let verify = Transfer {
        build: Build::update("Amazon Corretto · JDK", "17.0.15"),
        stage: Some(InstallStage::Verify),
    };
    let winner = displayed([
        Some(Activity::message("scan")),
        None,
        Some(Activity::Transfer(verify)),
        Some(Activity::Transfer(download)),
    ]);
    assert!(matches!(
        winner,
        Some((
            Activity::Transfer(Transfer {
                build: Build {
                    page: super::Page::Catalog,
                    ..
                },
                stage: Some(InstallStage::Download {
                    received: 134,
                    total: None
                }),
            }),
            2
        ))
    ));
    assert!(displayed([None]).is_none());
}
