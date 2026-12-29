use super::{Deployment, InstallProgress, InstallStage, Selection, Target};
use sha2::{Digest, Sha256};
use std::io;

#[test]
fn approved_install_keeps_the_preview_and_rechecks_the_destination() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let path = root.path().join("work");
    let selection = Selection::windows("pro-java", 21, "jdk", false)?;
    let url = "https://example.invalid/java.zip";
    let hash = "a1".repeat(32);
    let plan = Deployment {
        target: Target {
            id: "work".into(),
            root: Some(root.path().to_owned()),
            apply: false,
        },
        selection,
        archive: None,
        sha256: None,
        approved: Some((url.to_owned(), hash.clone())),
        progress: None,
    }
    .preview()?;
    assert_eq!(plan.destination(), path);
    assert_eq!(plan.url(), url);
    assert_eq!(plan.checksum(), hash);
    assert_eq!(plan.deployment.source()?, (url.to_owned(), hash));
    std::fs::create_dir(&path)?;
    let existing = path.join("user.txt");
    std::fs::write(&existing, "existing data")?;
    let result = plan.install();
    assert!(result.is_err_and(|e| e.to_string().contains("занято")));
    assert_eq!(std::fs::read_to_string(existing)?, "existing data");
    Ok(())
}

#[test]
fn failed_install_stops_at_verification_or_extraction_without_creating_a_home() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let archive = root.path().join("corrupt.zip");
    let bytes = b"truncated ZIP";
    std::fs::write(&archive, bytes)?;
    for (hash, stage) in [
        ("00".repeat(32), InstallStage::Verify),
        (
            format!("{:x}", Sha256::digest(bytes)),
            InstallStage::Extract,
        ),
    ] {
        let plan = Deployment {
            target: Target {
                id: "work".into(),
                root: Some(root.path().to_owned()),
                apply: false,
            },
            selection: Selection::windows("temurin", 21, "jre", false)?,
            archive: Some(archive.clone()),
            sha256: Some(hash),
            approved: None,
            progress: None,
        }
        .preview()?;
        let progress = InstallProgress::default();
        assert!(plan.install_with_progress(progress.clone()).is_err());
        assert_eq!(progress.stage(), stage);
        assert!(!root.path().join("work").exists());
    }
    Ok(())
}
