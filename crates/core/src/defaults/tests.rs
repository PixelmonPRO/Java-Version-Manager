use super::*;

#[test]
fn restoring_after_jre_or_unchecked_jdk_keeps_unchanged_missing_compiler() -> io::Result<()> {
    let tx = Transaction::new()?;
    let root = format!(r"Software\JVM-stale-jdk-test-{}", std::process::id());
    let (key, _) = HKCU.create_subkey_transacted(&root, &tx)?;
    let (backup, _) = HKCU.create_subkey_transacted(format!(r"{root}\backup"), &tx)?;
    let dir = tempfile::tempdir()?;
    let bin = dir.path().join("bin");
    std::fs::create_dir(&bin)?;
    std::fs::write(bin.join("java.exe"), [])?;
    key.set_value("JDK_HOME", &dir.path().join("absent").display().to_string())?;
    key.set_value("Path", &r"D:\Tools")?;
    let original = Environment::read(&key)?;
    for jdk_home in [true, false] {
        if !jdk_home {
            std::fs::write(bin.join("javac.exe"), [])?;
        }
        let choice = plan(
            &key,
            None,
            Some(dir.path()),
            Options {
                path: true,
                jdk_home,
            },
        )?;
        assert_eq!(choice.is_jre(), jdk_home);
        assert_eq!(choice.changed_variables(), ["JAVA_HOME", "PATH"]);
        apply(&key, &backup, &choice)?;
        let restore = plan(&key, Some(&backup), None, Options::default())?;
        assert_eq!(restore.changed_variables(), ["JAVA_HOME", "PATH"]);
        apply(&key, &backup, &restore)?;
        assert_eq!(Environment::read(&key)?, original);
        assert!(backup.get_raw_value(BACKUP).is_err());
    }
    tx.rollback()?;
    assert!(HKCU.open_subkey(root).is_err());
    Ok(())
}

#[test]
fn restore_refuses_missing_java_before_preview_and_before_commit() -> io::Result<()> {
    let tx = Transaction::new()?;
    let root = format!(r"Software\JVM-restore-test-{}", std::process::id());
    let (key, _) = HKCU.create_subkey_transacted(&root, &tx)?;
    let (backup, _) = HKCU.create_subkey_transacted(format!(r"{root}\backup"), &tx)?;
    let dir = tempfile::tempdir()?;
    let old = dir.path().join("old");
    let new = dir.path().join("new");
    let compiler = dir.path().join("compiler");
    for home in [&old, &new, &compiler] {
        std::fs::create_dir_all(home.join("bin"))?;
        std::fs::write(home.join("bin/java.exe"), [])?;
    }
    key.set_value("JAVA_HOME", &old.display().to_string())?;
    let javac = compiler.join("bin/javac.exe");
    std::fs::write(&javac, [])?;
    std::fs::write(new.join("bin/javac.exe"), [])?;
    key.set_value("JDK_HOME", &compiler.display().to_string())?;
    let preview = plan(&key, None, Some(&new), Options::default())?;
    apply(&key, &backup, &preview)?;
    let restore = || plan(&key, Some(&backup), None, Options::default());
    let ready = restore()?;
    let removed = dir.path().join(".old.removed");
    std::fs::rename(&old, &removed)?;
    assert!(restore().is_err_and(|e| e.to_string().contains("JAVA_HOME")));
    assert!(apply(&key, &backup, &ready).is_err());
    assert_eq!(Environment::read(&key)?, preview.plan.after);
    assert!(backup.get_raw_value(BACKUP).is_ok());
    std::fs::rename(&removed, &old)?;
    std::fs::remove_file(&javac)?;
    assert!(restore().is_err_and(|e| e.to_string().contains("JDK_HOME")));
    assert!(apply(&key, &backup, &ready).is_err());
    assert_eq!(Environment::read(&key)?, preview.plan.after);
    assert!(backup.get_raw_value(BACKUP).is_ok());
    std::fs::write(&javac, [])?;
    apply(&key, &backup, &restore()?)?;
    assert_eq!(Environment::read(&key)?, preview.plan.before);
    tx.rollback()?;
    assert!(HKCU.open_subkey(root).is_err());
    Ok(())
}

#[test]
fn managed_selection_pin_and_restore_exclude_storage_writes() -> io::Result<()> {
    use std::fs;
    let tx = Transaction::new()?;
    let root = format!(r"Software\JVM-lock-test-{}", std::process::id());
    let (key, _) = HKCU.create_subkey_transacted(&root, &tx)?;
    let (backup, _) = HKCU.create_subkey_transacted(format!(r"{root}\backup"), &tx)?;
    let dir = tempfile::tempdir()?;
    let project = dir.path().join("project");
    fs::create_dir(&project)?;
    let a = dir.path().join("first/a");
    let b = dir.path().join("second/b");
    let external = dir.path().join("external").join("c");
    for home in [&a, &b, &external] {
        fs::create_dir_all(home.join("bin"))?;
        fs::write(home.join("bin/java.exe"), [])?;
    }
    for (id, home) in [("a", &a), ("b", &b)] {
        fs::write(
            home.join(".java-manager-v2.json"),
            serde_json::json!({
                "id": id, "sha256": "a".repeat(64),
                "selection":{"version":21,"vendor":"temurin","kind":"jdk","fx":false}
            })
            .to_string(),
        )?;
    }
    crate::pin(&project, &external, false)?;
    assert!(!dir.path().join("external/.packages.lock").exists());
    key.set_value("JAVA_HOME", &a.display().to_string())?;
    let preview = plan(&key, None, Some(&b), Options::default())?;
    let lock = |parent: &str| {
        let file = fs::File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.path().join(parent).join(".packages.lock"))?;
        file.try_lock().map_err(io::Error::other)?;
        Ok::<_, io::Error>(file)
    };
    let held = lock("second")?;
    assert!(apply(&key, &backup, &preview).is_err());
    assert_eq!(Environment::read(&key)?, preview.plan.before);
    assert!(backup.get_raw_value(BACKUP).is_err());
    assert!(crate::pin(&project, &b, true).is_err());
    assert_eq!(
        fs::read_to_string(project.join(".java-version"))?.trim(),
        external.display().to_string()
    );
    drop(held);
    let removed = dir.path().join("second/.b.removed");
    fs::rename(&b, &removed)?;
    assert!(apply(&key, &backup, &preview).is_err());
    assert!(crate::pin(&project, &b, true).is_err());
    fs::rename(&removed, &b)?;
    crate::pin(&project, &b, true)?;
    let (_, guards) = apply(&key, &backup, &preview)?;
    assert!(lock("second").is_err());
    drop(guards);
    let restore = plan(&key, Some(&backup), None, Options::default())?;
    let held = lock("first")?;
    assert!(apply(&key, &backup, &restore).is_err());
    assert!(backup.get_raw_value(BACKUP).is_ok());
    drop(held);
    let (_, guards) = apply(&key, &backup, &restore)?;
    assert!(lock("first").is_err());
    assert_eq!(Environment::read(&key)?, preview.plan.before);
    tx.rollback()?;
    drop(guards);
    assert!(HKCU.open_subkey(root).is_err());
    Ok(())
}

#[test]
fn planned_and_persisted_references_use_separate_user_and_machine_scopes() -> io::Result<()> {
    let tx = Transaction::new()?;
    let root = format!(r"Software\JVM-expand-test-{}", std::process::id());
    let (user, _) = HKCU.create_subkey_transacted(&root, &tx)?;
    let (machine, _) = HKCU.create_subkey_transacted(format!(r"{root}\machine"), &tx)?;
    let dir = tempfile::tempdir()?;
    let [old, new, system] = ["old", "new", "system"].map(|name| dir.path().join(name));
    for home in [&old, &new, &system] {
        std::fs::create_dir_all(home.join("bin"))?;
        std::fs::write(home.join("bin/java.exe"), [])?;
    }
    std::fs::write(new.join("bin/javac.exe"), [])?;
    user.set_value("JAVA_HOME", &old.display().to_string())?;
    user.set_value("JDK_HOME", &old.display().to_string())?;
    machine.set_value("JAVA_HOME", &system.display().to_string())?;
    let set_path = |key: &RegKey, path: &str| {
        let mut raw = path.to_reg_value();
        raw.vtype = REG_EXPAND_SZ;
        key.set_raw_value("Path", &raw)
    };
    set_path(&machine, r"%JAVA_HOME%\bin")?;
    let preview = || {
        plan(
            &user,
            None,
            Some(&new),
            Options {
                path: false,
                jdk_home: true,
            },
        )
    };
    for path in [r"%java_home%\bin", r"%JDK_HOME%\bin"] {
        set_path(&user, path)?;
        let planned = preview()?;
        assert_eq!(
            planned.user_priority_from(&user, &machine)?,
            Some((new.join("bin/java.exe"), false))
        );
        assert_eq!(
            planned.priority_from(&machine, &user)?,
            Some((system.join("bin/java.exe"), true))
        );
        let paths = persisted(&user, &machine)?;
        assert!(paths.contains(&old.join("bin")));
        assert!(paths.contains(&system.join("bin")));
    }
    set_path(&user, r"%JVM_CUSTOM%\bin")?;
    user.set_value("JVM_CUSTOM", &new.display().to_string())?;
    assert!(persisted(&user, &machine)?.contains(&new.join("bin")));
    user.delete_value("JVM_CUSTOM")?;
    assert!(persisted(&user, &machine).is_err());
    assert!(preview()?.user_priority_from(&user, &machine).is_err());
    tx.rollback()?;
    assert!(HKCU.open_subkey(root).is_err());
    Ok(())
}

#[test]
fn unchecked_path_compares_machine_and_user_java_with_selected_home() -> io::Result<()> {
    let tx = Transaction::new()?;
    let root = format!(r"Software\JVM-priority-test-{}", std::process::id());
    let (user, _) = HKCU.create_subkey_transacted(&root, &tx)?;
    let (machine, _) = HKCU.create_subkey_transacted(format!(r"{root}\machine"), &tx)?;
    let dir = tempfile::tempdir()?;
    let target = dir.path().join("bin");
    let other = dir.path().join("other");
    for bin in [&target, &other] {
        std::fs::create_dir(bin)?;
        std::fs::write(bin.join("java.exe"), [])?;
    }
    let options = Options {
        path: false,
        jdk_home: true,
    };
    let preview = || plan(&user, None, Some(dir.path()), options);
    machine.set_value("Path", &other.display().to_string())?;
    let absent = preview()?;
    assert_eq!(absent.user_priority_from(&user, &machine)?, None);
    assert_eq!(
        absent.priority_from(&machine, &user)?,
        Some((other.join("java.exe"), true))
    );
    user.set_value("Path", &other.display().to_string())?;
    let same = preview()?;
    assert_eq!(same.plan.before.path, same.plan.after.path);
    assert_eq!(
        same.priority_from(&machine, &user)?,
        Some((other.join("java.exe"), true))
    );
    machine.delete_value("Path")?;
    assert_eq!(same.priority_from(&machine, &user)?, None);
    assert_eq!(
        same.user_priority_from(&user, &machine)?,
        Some((other.join("java.exe"), true))
    );
    machine.set_value("Path", &target.display().to_string())?;
    assert_eq!(
        same.priority_from(&machine, &user)?,
        Some((target.join("java.exe"), false))
    );
    tx.rollback()?;
    assert!(HKCU.open_subkey(root).is_err());
    Ok(())
}

#[test]
fn switches_replace_only_verified_headers_and_restore_one_step() -> io::Result<()> {
    let transaction = Transaction::new()?;
    let root = format!(r"Software\JVM-switch-test-{}", std::process::id());
    let (key, _) = HKCU.create_subkey_transacted(&root, &transaction)?;
    let (backup, _) = HKCU.create_subkey_transacted(format!(r"{root}\backup"), &transaction)?;
    let dir = tempfile::tempdir()?;
    let [a, b, c] = ["a", "b", "c"].map(|name| dir.path().join(name));
    for home in [&a, &b, &c] {
        std::fs::create_dir_all(home.join("bin"))?;
        std::fs::write(home.join("bin/java.exe"), [])?;
    }
    let original = format!(r"D:\Tools;;{}\bin;%LOCALAPPDATA%\Other", b.display());
    let mut path = original.to_reg_value();
    path.vtype = REG_EXPAND_SZ;
    key.set_raw_value("Path", &path)?;
    let switch = |home: &Path, path| {
        let preview = plan(
            &key,
            Some(&backup),
            Some(home),
            Options {
                path,
                jdk_home: true,
            },
        )?;
        apply(&key, &backup, &preview).map(|(plan, _)| plan)
    };
    let first = switch(&a, true)?;
    let legacy = serde_json::to_string(&first).map_err(io::Error::other)?;
    backup.set_value(BACKUP, &legacy)?;
    let unchecked = switch(&c, false)?;
    assert_eq!(first.after.path, unchecked.after.path);
    let second = switch(&b, true)?;
    assert_eq!(
        key.get_value::<String, _>("Path")?,
        format!(r"{}\bin;D:\Tools;;%LOCALAPPDATA%\Other", b.display())
    );
    let stale = plan(&key, Some(&backup), Some(&c), Options::default())?;
    let external = format!(r"{}\bin;D:\User", b.display());
    key.set_value("Path", &external)?;
    assert!(apply(&key, &backup, &stale).is_err());
    let preserve = plan(&key, Some(&backup), Some(&c), Options::default())?;
    assert_eq!(
        display(preserve.plan.after.path.as_ref()),
        format!(r"{}\bin;{external}", c.display())
    );
    second
        .after
        .write_changes(&key, &Environment::read(&key)?)?;
    switch(&c, true)?;
    assert_eq!(
        key.get_value::<String, _>("Path")?,
        format!(r"{}\bin;{original}", c.display())
    );
    let restore = plan(&key, Some(&backup), None, Options::default())?;
    apply(&key, &backup, &restore)?;
    assert_eq!(Environment::read(&key)?, second.after);
    assert!(backup.get_raw_value(BACKUP).is_err());
    assert!(plan(&key, Some(&backup), None, Options::default()).is_err());
    switch(&a, true)?;
    assert_eq!(
        key.get_value::<String, _>("Path")?,
        format!(r"{}\bin;{original}", a.display())
    );
    switch(&b, true)?;
    let restore_a = plan(&key, Some(&backup), None, Options::default())?;
    apply(&key, &backup, &restore_a)?;
    assert!(backup.get_raw_value(BACKUP).is_err());
    assert!(backup.get_raw_value(RESTORED_PATH).is_ok());
    let stale = plan(&key, Some(&backup), Some(&c), Options::default())?;
    let external = format!(r"{}\bin;D:\User", a.display());
    key.set_value("Path", &external)?;
    assert!(apply(&key, &backup, &stale).is_err());
    let preserve = plan(&key, Some(&backup), Some(&c), Options::default())?;
    assert_eq!(
        display(preserve.plan.after.path.as_ref()),
        format!(r"{}\bin;{external}", c.display())
    );
    restore_a
        .plan
        .after
        .write_changes(&key, &Environment::read(&key)?)?;
    switch(&c, true)?;
    assert_eq!(
        key.get_value::<String, _>("Path")?,
        format!(r"{}\bin;{original}", c.display())
    );
    assert!(backup.get_raw_value(RESTORED_PATH).is_err());
    transaction.rollback()?;
    assert!(HKCU.open_subkey(root).is_err());
    Ok(())
}

#[test]
fn isolated_registry_preview_apply_drift_and_restore() -> io::Result<()> {
    let transaction = Transaction::new()?;
    let root = format!(r"Software\JVM-test-{}", std::process::id());
    let (key, _) = HKCU.create_subkey_transacted(&root, &transaction)?;
    let (backup, _) = HKCU.create_subkey_transacted(format!(r"{root}\backup"), &transaction)?;
    let mut path = r"%LOCALAPPDATA%\Tools;;D:\Work".to_reg_value();
    path.vtype = REG_EXPAND_SZ;
    key.set_raw_value("Path", &path)?;
    key.set_value("JAVA_HOME", &"old")?;
    let old = Environment::read(&key)?;
    let directory = tempfile::tempdir()?;
    let bin = directory.path().join("bin");
    std::fs::create_dir(&bin)?;
    std::fs::write(bin.join("java.exe"), [])?;
    std::fs::write(bin.join("javac.exe"), [])?;
    let home = Some(directory.path());
    let opts = Options::default();
    let preview = plan(&key, None, home, opts)?;
    let partial = plan(
        &key,
        None,
        home,
        Options {
            path: false,
            jdk_home: false,
        },
    )?;
    assert_eq!(partial.plan.after.path, old.path);
    assert_eq!(partial.plan.after.jdk_home, old.jdk_home);
    assert_eq!(partial.plan.after.java_home, preview.plan.after.java_home);
    assert_eq!(Environment::read(&key)?, old);
    key.set_value("JAVA_HOME", &"drift")?;
    assert!(apply(&key, &backup, &preview).is_err());
    assert!(backup.get_raw_value(BACKUP).is_err());
    key.set_value("JAVA_HOME", &"old")?;
    apply(&key, &backup, &preview)?;
    assert_eq!(Environment::read(&key)?, preview.plan.after);
    assert_eq!(
        key.get_value::<String, _>("Path")?,
        format!(r"{};%LOCALAPPDATA%\Tools;;D:\Work", bin.display())
    );
    let repeat = plan(&key, Some(&backup), home, opts)?;
    assert!(!repeat.changes());
    apply(&key, &backup, &repeat)?;
    let restore = plan(&key, Some(&backup), None, opts)?;
    key.set_value("JAVA_HOME", &"external")?;
    assert!(apply(&key, &backup, &restore).is_err());
    assert_eq!(key.get_value::<String, _>("JAVA_HOME")?, "external");
    key.set_value("JAVA_HOME", &directory.path().to_string_lossy().as_ref())?;
    apply(&key, &backup, &restore)?;
    assert_eq!(Environment::read(&key)?, old);
    assert!(backup.get_raw_value(BACKUP).is_err());
    let jdk = plan(&key, None, home, opts)?;
    std::fs::remove_file(bin.join("javac.exe"))?;
    assert!(apply(&key, &backup, &jdk).is_err());
    key.set_value("JDK_HOME", &"compiler")?;
    let jre = plan(&key, None, home, opts)?;
    assert!(jre.is_jre());
    apply(&key, &backup, &jre)?;
    assert_eq!(key.get_value::<String, _>("JDK_HOME")?, "compiler");
    let (machine, _) = HKCU.create_subkey_transacted(format!(r"{root}\machine"), &transaction)?;
    let paths = persisted(&key, &machine)?;
    assert!(paths.contains(&bin));
    assert!(paths.contains(&PathBuf::from("compiler")));
    assert!(paths.contains(&directory.path().to_owned()));
    assert_eq!(
        jre.user_priority_from(&key, &machine)?,
        Some((bin.join("java.exe"), false))
    );
    assert!(!path_summary(jre.plan.after.path.as_ref()).contains("LOCALAPPDATA"));
    assert_eq!(jre.priority_from(&machine, &key)?, None);
    let rival = directory.path().join("other");
    std::fs::create_dir(&rival)?;
    std::fs::write(rival.join("java.exe"), [])?;
    machine.set_value("Path", &format!("{};{}", rival.display(), bin.display()))?;
    assert_eq!(
        jre.priority_from(&machine, &key)?,
        Some((rival.join("java.exe"), true))
    );
    machine.set_value("Path", &format!("{};{}", bin.display(), rival.display()))?;
    assert_eq!(
        jre.priority_from(&machine, &key)?,
        Some((bin.join("java.exe"), false))
    );
    transaction.rollback()?;
    assert!(HKCU.open_subkey(root).is_err());
    Ok(())
}

#[test]
fn path_only_switch_restore_and_drift_preserve_home_variables() -> io::Result<()> {
    let tx = Transaction::new()?;
    let root = format!(r"Software\JVM-path-only-test-{}", std::process::id());
    let (user, _) = HKCU.create_subkey_transacted(&root, &tx)?;
    let (backup, _) = HKCU.create_subkey_transacted(format!(r"{root}\backup"), &tx)?;
    let (machine, _) = HKCU.create_subkey_transacted(format!(r"{root}\machine"), &tx)?;
    let dir = tempfile::tempdir()?;
    let [old, a, b] = ["old", "a", "b"].map(|name| dir.path().join(name));
    for home in [&old, &a, &b] {
        std::fs::create_dir_all(home.join("bin"))?;
        std::fs::write(home.join("bin/java.exe"), [])?;
    }
    std::fs::write(a.join("bin/javac.exe"), [])?;
    user.set_value("JAVA_HOME", &old.display().to_string())?;
    user.set_value("JDK_HOME", &"unrelated")?;
    let original = format!(r#"D:\Tools;;"{}\\BIN\";%JAVA_HOME%\bin"#, a.display());
    let mut raw = original.to_reg_value();
    raw.vtype = REG_EXPAND_SZ;
    user.set_raw_value("Path", &raw)?;
    let before = Environment::read(&user)?;
    let path_only = Variables {
        java_home: false,
        path: true,
        jdk_home: false,
    };
    let preview = |home: &Path| plan(&user, Some(&backup), Some(home), path_only);
    let first = preview(&a.join(""))?;
    assert_eq!(first.changed_variables(), ["PATH"]);
    assert_eq!(
        first.user_priority_from(&user, &machine)?,
        Some((a.join("bin/java.exe"), false))
    );
    machine.set_value("Path", &old.join("bin").display().to_string())?;
    assert_eq!(
        first.priority_from(&machine, &user)?,
        Some((old.join("bin/java.exe"), true))
    );
    assert_eq!(Environment::read(&user)?, before);
    apply(&user, &backup, &first)?;
    assert_eq!(
        user.get_value::<String, _>("Path")?,
        format!(r"{}\bin;D:\Tools;;%JAVA_HOME%\bin", a.display())
    );
    assert_eq!(user.get_raw_value("Path")?.vtype, REG_EXPAND_SZ);
    let original_backup = backup.get_value::<String, _>(BACKUP)?;
    let repeat = preview(&a)?;
    assert!(!repeat.changes());
    apply(&user, &backup, &repeat)?;
    assert_eq!(backup.get_value::<String, _>(BACKUP)?, original_backup);
    let second = preview(&b)?;
    assert!(second.is_jre());
    assert_eq!(second.changed_variables(), ["PATH"]);
    user.set_value("JDK_HOME", &"external")?;
    assert!(apply(&user, &backup, &second).is_err());
    assert_eq!(backup.get_value::<String, _>(BACKUP)?, original_backup);
    assert_eq!(user.get_value::<String, _>("JDK_HOME")?, "external");
    user.set_value("JDK_HOME", &"unrelated")?;
    apply(&user, &backup, &second)?;
    assert_eq!(
        user.get_value::<String, _>("Path")?,
        format!(r"{}\bin;{original}", b.display())
    );
    let restore = plan(&user, Some(&backup), None, Options::default())?;
    assert_eq!(restore.changed_variables(), ["PATH"]);
    let removed = dir.path().join(".a.removed");
    std::fs::rename(&a, &removed)?;
    assert!(apply(&user, &backup, &restore).is_err());
    assert_eq!(Environment::read(&user)?, second.plan.after);
    assert!(backup.get_raw_value(BACKUP).is_ok());
    std::fs::rename(&removed, &a)?;
    apply(&user, &backup, &restore)?;
    assert_eq!(Environment::read(&user)?, first.plan.after);
    assert!(backup.get_raw_value(BACKUP).is_err());
    let switch = preview(&b)?;
    assert_eq!(switch.plan.after, second.plan.after);
    check_partial_choices(&user, &backup, &a)?;
    tx.rollback()?;
    assert!(HKCU.open_subkey(root).is_err());
    Ok(())
}

fn check_partial_choices(user: &RegKey, backup: &RegKey, home: &Path) -> io::Result<()> {
    let compiler_only = plan(
        user,
        Some(backup),
        Some(home),
        Variables {
            java_home: false,
            path: false,
            jdk_home: true,
        },
    )?;
    assert_eq!(compiler_only.changed_variables(), ["JDK_HOME"]);
    let none = plan(
        user,
        Some(backup),
        Some(home),
        Variables {
            java_home: false,
            path: false,
            jdk_home: false,
        },
    )?;
    assert!(!none.changes());
    Ok(())
}
