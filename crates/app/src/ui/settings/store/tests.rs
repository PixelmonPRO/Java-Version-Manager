use super::*;

#[test]
fn first_start_is_offline_and_appearance_and_folders_survive_restart() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("settings.json");
    let (mut store, initial) = Store::open(path.clone())?;
    assert!(!initial.check_updates_on_startup);
    assert!(!path.exists());
    let changed = Preferences {
        light_theme: true,
        compact_rows: true,
        motion: Motion::On,
        check_updates_on_startup: true,
        search_folders: vec![dir.path().join("Папка Java")],
        ..initial
    };
    store.save(&changed)?;
    assert_eq!(Store::open(path.clone())?.1, changed);
    store.save(&Preferences::default())?;
    assert_eq!(Store::open(path)?.1, Preferences::default());
    Ok(())
}

#[test]
fn malformed_future_and_oversized_files_are_left_intact() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("settings.json");
    for bytes in [
        b"{".to_vec(),
        serde_json::to_vec(&Preferences {
            version: 2,
            ..Preferences::default()
        })?,
        serde_json::to_vec(&Preferences {
            search_folders: vec!["relative".into()],
            ..Preferences::default()
        })?,
        serde_json::to_vec(&Preferences {
            search_folders: (0..=MAX_FOLDERS)
                .map(|i| dir.path().join(i.to_string()))
                .collect(),
            ..Preferences::default()
        })?,
        {
            let mut valid = serde_json::to_vec(&Preferences::default())?;
            valid.resize(MAX_BYTES.saturating_add(1), b' ');
            valid
        },
    ] {
        fs::write(&path, &bytes)?;
        assert!(Store::open(path.clone()).is_err());
        assert_eq!(fs::read(&path)?, bytes);
    }
    Ok(())
}

#[test]
fn legacy_preferences_keep_folders_and_roundtrip_profiles() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("settings.json");
    let home = dir.path().join("jdk-21");
    fs::write(
        &file,
        serde_json::to_vec(&serde_json::json!({
            "version":1, "light_theme":true, "compact_rows":false,
            "check_updates_on_startup":false, "search_folders":[home]
        }))?,
    )?;
    let (mut store, mut prefs) = Store::open(file.clone())?;
    assert!(prefs.light_theme && prefs.profiles.is_empty());
    assert_eq!(
        prefs.catalog,
        Choice {
            vendor: "temurin",
            version: 21,
            kind: "jdk",
            fx: false
        }
    );
    prefs.catalog = Choice {
        vendor: "zulu",
        version: 25,
        kind: "jre",
        fx: true,
    };
    assert_eq!(prefs.search_folders.as_slice(), std::slice::from_ref(&home));
    prefs.order = Order::Favorite;
    prefs.terminal = Terminal::PowerShell;
    prefs.visibility = Visibility::Jdk;
    prefs.profiles.insert(
        home.clone(),
        Profile {
            name: "Сборка".into(),
            favorite: true,
            hidden: true,
            ..Profile::default()
        },
    );
    store.save(&prefs)?;
    assert_eq!(Store::open(file.clone())?.1, prefs);
    let original = fs::read(&file)?;
    prefs.profiles.entry(home).or_default().note = "я".repeat(513);
    assert!(store.save(&prefs).is_err());
    assert_eq!(fs::read(file)?, original);
    Ok(())
}

#[test]
fn invalid_catalog_choices_never_replace_the_file() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("settings.json");
    for (key, value) in [
        ("vendor", serde_json::json!("other")),
        ("version", serde_json::json!(18)),
        ("kind", serde_json::json!("archive")),
        ("fx", serde_json::json!("false")),
        ("future", serde_json::json!(true)),
    ] {
        let mut data = serde_json::to_value(Preferences::default())?;
        let catalog = data
            .get_mut("catalog")
            .and_then(serde_json::Value::as_object_mut)
            .ok_or_else(|| io::Error::other("Нет каталога"))?;
        catalog.insert(key.into(), value);
        let bytes = serde_json::to_vec(&data)?;
        fs::write(&path, &bytes)?;
        assert!(Store::open(path.clone()).is_err(), "{key}");
        assert_eq!(fs::read(&path)?, bytes);
    }
    Ok(())
}

#[test]
fn aliases_are_unique_across_hidden_and_visible_installations() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let mut prefs = Preferences::default();
    let first = dir.path().join("first");
    let second = dir.path().join("second");
    prefs.profiles.insert(
        first,
        Profile {
            alias: "Сборка_21.0-fx".into(),
            hidden: true,
            ..Profile::default()
        },
    );
    prefs.validate()?;
    for alias in [
        "сборКА_21.0-FX",
        "17",
        "21.0.2",
        "java dev",
        "jdk/21",
        r"C:\java",
        "..",
        "日本語\n",
        &"a".repeat(65),
    ] {
        prefs.profiles.entry(second.clone()).or_default().alias = alias.into();
        assert!(prefs.validate().is_err(), "{alias:?}");
    }
    prefs.profiles.entry(second).or_default().alias = "сборка_21.0".into();
    prefs.validate()
}

#[test]
fn moved_installation_can_reuse_alias_without_losing_other_properties() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let old = dir.path().join("old");
    let new = dir.path().join("new");
    fs::create_dir(&old)?;
    fs::write(old.join("release"), b"JAVA_VERSION=21")?;
    let path = dir.path().join("settings.json");
    let (mut store, mut prefs) = Store::open(path.clone())?;
    let original = Profile {
        name: "Рабочая".into(),
        note: "проект".into(),
        hidden: true,
        favorite: true,
        ..Profile::default()
    };
    prefs.profiles.insert(
        old.clone(),
        Profile {
            alias: "Build".into(),
            ..original.clone()
        },
    );
    store.save(&prefs)?;
    fs::rename(&old, &new)?;
    let conflict = prefs
        .alias_conflict(&new, "BUILD")
        .ok_or_else(|| io::Error::other("Нет владельца"))?;
    assert!(conflict.contains("Рабочая") && conflict.contains(&old.display().to_string()));
    assert!(!prefs.release_alias(&old, "Another"));
    assert_eq!(prefs, Store::open(path.clone())?.1);
    assert!(prefs.release_alias(&old, "Build"));
    assert!(prefs.alias_conflict(&new, "BUILD").is_none());
    prefs.profiles.entry(new.clone()).or_default().alias = "BUILD".into();
    store.save(&prefs)?;
    assert_eq!(prefs.profiles.get(&old), Some(&original));
    assert_eq!(prefs, Store::open(path)?.1);
    assert_eq!(fs::read(new.join("release"))?, b"JAVA_VERSION=21");
    Ok(())
}

#[test]
fn old_profiles_and_unavailable_languages_keep_their_settings() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("settings.json");
    let old = br#"{"version":1,"light_theme":true,"compact_rows":true,"check_updates_on_startup":false,"search_folders":[]}"#;
    fs::write(&path, old)?;
    let (mut file, mut prefs) = Store::open(path.clone())?;
    assert_eq!(prefs.language, None);
    assert_eq!(prefs.motion, Motion::System);
    assert!(prefs.compact_rows && prefs.light_theme);
    assert_eq!(fs::read(&path)?, old);
    prefs.language = Some(Language::PtBr);
    file.save(&prefs)?;
    assert_eq!(Store::open(path.clone())?.1, prefs);
    let mut updated = serde_json::to_value(&prefs)?;
    *updated
        .get_mut("language")
        .ok_or_else(|| io::Error::other("language"))? = "zz-ZZ".into();
    fs::write(&path, serde_json::to_vec(&updated)?)?;
    let (mut file, recovered) = Store::open(path.clone())?;
    prefs.language = None;
    assert_eq!(recovered, prefs);
    file.save(&prefs)?;
    let data: serde_json::Value = serde_json::from_slice(&fs::read(path)?)?;
    assert!(data.get("language").is_none());
    Ok(())
}

#[test]
fn stale_window_cannot_replace_newer_settings() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("settings.json");
    let (mut first, mut prefs) = Store::open(path.clone())?;
    let (mut second, old) = Store::open(path.clone())?;
    prefs.compact_rows = true;
    first.save(&prefs)?;
    assert!(second.save(&old).is_err());
    assert_eq!(Store::open(path)?.1, prefs);
    Ok(())
}
