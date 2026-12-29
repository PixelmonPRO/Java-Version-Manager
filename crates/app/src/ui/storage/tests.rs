use super::References;
use java_manager_core::i18n::text;
use std::{fs, io};

#[test]
fn storage_paths_wrap_between_folders_and_keep_the_final_name_together() {
    use super::presentation::path_parts;
    let path = r"C:\Папка с пробелами\jdk-21/.temurin-jre-21.removed";
    assert_eq!(
        path_parts(path).collect::<Vec<_>>(),
        [
            ("C:\\", false),
            ("Папка с пробелами\\", false),
            ("jdk-21/", false),
            (".temurin-jre-21.removed", true),
        ]
    );
    assert_eq!(path_parts("jdk-21/").next(), Some(("jdk-21/", true)));
}

#[test]
fn project_pin_blocks_removal() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let home = dir.path().join("work");
    fs::create_dir_all(home.join("bin"))?;
    fs::write(home.join("bin/java.exe"), [])?;
    let refs = References {
        project: Some(dir.path().to_owned()),
        folders: Vec::new(),
    };
    refs.check(&home)?;
    java_manager_core::pin(dir.path(), &home, false)?;
    assert!(
        refs.check(&home)
            .is_err_and(|e| e.to_string().contains(".java-version"))
    );
    Ok(())
}

#[test]
fn changed_storage_status_cannot_reverse_a_preview_on_retry() -> io::Result<()> {
    use super::{
        StorageAction::{Import, Remove},
        verify_action,
    };
    verify_action(Import, Import)?;
    verify_action(Remove, Remove)?;
    assert!(verify_action(Import, Remove).is_err());
    assert!(verify_action(Remove, Import).is_err());
    Ok(())
}

#[test]
fn refresh_leaves_a_stale_plan_but_retries_an_ordinary_read_failure() {
    use super::{
        RefreshTarget,
        StorageAction::{Import, Remove},
        StorageView, verify_action,
    };
    let request = Some(("jdk".into(), Import));
    let mut view = StorageView {
        request: request.clone(),
        ..StorageView::default()
    };
    view.finish_read(verify_action(Import, Remove).map(|()| Vec::new()));
    assert_eq!(view.refresh_target(), RefreshTarget::Inventory);
    assert_eq!(view.errors, [text::stale_storage()]);

    view.cancel_preview();
    view.request.clone_from(&request);
    view.finish_read(Err(io::Error::other(text::stale_storage())));
    assert_eq!(view.refresh_target(), RefreshTarget::Storage(request));
}

#[test]
fn failed_write_survives_navigation_before_or_after_completion() -> io::Result<()> {
    use super::{Notification, StorageAction, StorageView};
    use crate::ui::Page;
    use std::path::Path;
    for leave_first in [false, true] {
        let mut view = StorageView {
            writing: Some(StorageAction::Remove),
            ..StorageView::default()
        };
        if leave_first {
            view.cancel_preview();
            assert!(view.writing());
        }
        let error = io::Error::other("receipt is locked");
        view.complete(Notification::new(
            StorageAction::Remove,
            Path::new("temurin-jre-21"),
            Path::new("trash"),
            &Err(error),
        ));
        assert!(view.banner(Page::Storage).is_none());
        assert!(view.errors.iter().any(|s| s.contains("receipt is locked")));
        for page in [
            Page::Inventory,
            Page::About,
            Page::Diagnostics,
            Page::Storage,
        ] {
            let note = view
                .banner(page)
                .ok_or_else(|| io::Error::other("missing write failure"))?;
            assert!(note.failed && note.summary.contains("temurin-jre-21"));
            assert!(note.report().contains("receipt is locked"));
            view.cancel_preview();
        }
        view.notification = None;
        view.cancel_preview();
        assert!(view.banner(Page::Inventory).is_none());
    }
    Ok(())
}

#[test]
fn locked_file_summary_leads_with_the_reason_and_keeps_both_paths() {
    use super::{Notification, StorageAction};
    use std::path::Path;
    for code in [32, 33] {
        let note = Notification::new(
            StorageAction::Remove,
            Path::new("runtime"),
            Path::new("trash"),
            &Err(io::Error::from_raw_os_error(code)),
        );
        assert!(note.summary.starts_with(text::file_in_use()));
        assert!(
            note.report()
                .ends_with(&text::transfer_paths("runtime", "trash"))
        );
    }
    let denied = Notification::new(
        StorageAction::Remove,
        Path::new("runtime"),
        Path::new("trash"),
        &Err(io::Error::from_raw_os_error(5)),
    );
    assert!(!denied.summary.contains(text::file_in_use()));
}

#[test]
fn only_completed_writes_report_success() -> io::Result<()> {
    use super::{Notification, StorageAction, StorageView};
    use crate::ui::Page;
    use std::path::Path;
    let mut view = StorageView {
        request: Some(("jdk".into(), StorageAction::Import)),
        ..StorageView::default()
    };
    view.cancel_preview();
    assert!(view.banner(Page::Inventory).is_none());
    for (action, title) in [
        (StorageAction::Import, text::imported()),
        (StorageAction::Restore, text::restored()),
        (StorageAction::Remove, text::trashed()),
    ] {
        view.complete(Notification::new(
            action,
            Path::new("from"),
            Path::new("to"),
            &Ok(()),
        ));
        assert!(view.banner(Page::Storage).is_none());
        let note = view
            .banner(Page::About)
            .ok_or_else(|| io::Error::other("missing write success"))?;
        assert!(!note.failed && note.summary.contains(title));
        assert!(note.report().ends_with(&text::transfer_paths("from", "to")));
        view.cancel_preview();
        assert!(view.banner(Page::Storage).is_some());
    }
    Ok(())
}

#[test]
fn compact_failure_keeps_restore_target_and_report_preserves_every_line() {
    use super::{Notification, StorageAction};
    use std::path::Path;
    let name = "temurin-jre-21-виндовс-x64";
    let reason = "Ошибка восстановления каталога Java\nПодробная причина";
    let source = Path::new("trash").join("removed-123");
    let destination = Path::new("jdks").join(name);
    let note = Notification::new(
        StorageAction::Restore,
        &source,
        &destination,
        &Err(io::Error::other(reason)),
    );
    assert!(note.summary.starts_with("Ошибка восстановления"));
    assert!(note.summary.ends_with(name));
    assert!(!note.summary.contains('\n'));
    let report = note.report();
    assert_eq!(
        report,
        format!(
            "{}\n{name}\n{reason}\n{}",
            text::restore_failed(),
            text::transfer_paths(source.display(), destination.display())
        )
    );
}

#[test]
fn copy_only_uses_the_visible_report_and_leaves_storage_navigation_available() {
    use super::{Notification, ResultKey, StorageAction, StorageView};
    use crate::ui::Page;
    use std::path::Path;

    let mut view = StorageView::default();
    for result in [Ok(()), Err(io::Error::from_raw_os_error(32))] {
        view.complete(Notification::new(
            StorageAction::Remove,
            Path::new("jdk"),
            Path::new("trash"),
            &result,
        ));
        for key in ["c", "с"] {
            assert_eq!(view.result_key(Page::Storage, key, true), ResultKey::Copy);
            assert_eq!(view.result_key(Page::Storage, key, false), ResultKey::Pass);
        }
        for key in ["pageup", "pagedown", "home", "end", "escape", "f5"] {
            assert_eq!(view.result_key(Page::Storage, key, false), ResultKey::Pass);
        }
        view.cancel_preview();
        assert_eq!(view.result_key(Page::Storage, "c", true), ResultKey::Pass);
    }
}

#[test]
fn inspecting_a_result_intercepts_confirm_refresh_and_selection_keys() {
    use super::{Notification, ResultKey, StorageAction, StorageView};
    use crate::ui::Page;
    use std::path::Path;
    let mut view = StorageView::default();
    let mut note = Notification::new(
        StorageAction::Remove,
        Path::new("jdk"),
        Path::new("trash"),
        &Err(io::Error::from_raw_os_error(32)),
    );
    note.expanded = true;
    view.complete(note);
    assert_eq!(view.result_key(Page::Storage, "f3", false), ResultKey::Pass);
    view.cancel_preview();
    for page in [
        Page::Inventory,
        Page::Storage,
        Page::About,
        Page::Diagnostics,
    ] {
        for (key, ctrl) in [
            ("enter", true),
            ("down", false),
            ("f5", false),
            ("delete", true),
        ] {
            assert_eq!(view.result_key(page, key, ctrl), ResultKey::Consume);
        }
        assert_eq!(view.result_key(page, "escape", false), ResultKey::Toggle);
        assert_eq!(view.result_key(page, "с", true), ResultKey::Copy);
    }
    view.collapse_result();
    assert_eq!(
        view.result_key(Page::Inventory, "escape", false),
        ResultKey::Pass
    );
    assert_eq!(
        view.result_key(Page::Inventory, "f3", false),
        ResultKey::Toggle
    );
}

#[test]
fn purge_retry_returns_to_trash_and_reports_only_the_removed_path() {
    use super::{Notification, RefreshTarget, StorageAction, StorageView};
    use std::path::Path;
    let view = StorageView {
        request: Some((".jdk.removed".into(), StorageAction::Purge)),
        ..StorageView::default()
    };
    assert_eq!(view.refresh_target(), RefreshTarget::Storage(None));
    for result in [Ok(()), Err(io::Error::other("busy"))] {
        let note = Notification::new(
            StorageAction::Purge,
            Path::new(".jdk.removed"),
            Path::new("unrelated"),
            &result,
        );
        assert_eq!(note.failed, result.is_err());
        let report = note.report();
        assert!(report.ends_with("\n.jdk.removed"));
        assert!(!report.contains("unrelated"));
    }
}
