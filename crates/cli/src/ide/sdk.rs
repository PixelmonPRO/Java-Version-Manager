use java_manager_core::Installation;
use std::{fs, io, path::Path};

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub(super) fn path_text(path: &Path) -> io::Result<String> {
    Ok(path
        .to_str()
        .ok_or_else(|| io::Error::other("Некорректный путь JDK"))?
        .replace('\\', "/"))
}

fn roots(paths: Vec<String>) -> String {
    let mut result = String::new();
    for url in paths {
        result.push_str(r#"<root url=""#);
        result.push_str(&escape(&url));
        result.push_str(r#"" type="simple" />"#);
    }
    result
}

fn files(dir: &Path, extension: &str) -> io::Result<Vec<std::path::PathBuf>> {
    let mut result = Vec::new();
    if dir.try_exists()? {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            if entry.file_type()?.is_file()
                && entry
                    .path()
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
            {
                result.push(entry.path());
            }
        }
    }
    result.sort();
    Ok(result)
}

pub(super) fn element(item: &Installation, home: &str, name: &str) -> io::Result<String> {
    let mut classes = Vec::new();
    let mut sources = Vec::new();
    let source = ["lib/src.zip", "src.zip"]
        .into_iter()
        .find(|s| item.home.join(s).is_file());
    let modules = files(&item.home.join("jmods"), "jmod")?;
    if modules.is_empty() {
        for dir in ["jre/lib", "jre/lib/ext"] {
            for jar in files(&item.home.join(dir), "jar")? {
                classes.push(format!("jar://{}!/", path_text(&jar)?));
            }
        }
        if item.home.join("lib/tools.jar").is_file() {
            classes.push(format!("jar://{home}/lib/tools.jar!/"));
        }
        if let Some(src) = source {
            sources.push(format!("jar://{home}/{src}!/"));
        }
    } else {
        for file in modules {
            let module = file
                .file_stem()
                .and_then(|s| s.to_str())
                .ok_or_else(|| io::Error::other("Некорректное имя модуля"))?;
            classes.push(format!("jrt://{home}!/{module}"));
            if let Some(src) = source {
                sources.push(format!("jar://{home}/{src}!/{module}"));
            }
        }
    }
    let classes = roots(classes);
    let sources = roots(sources);
    let version = escape(item.version.as_deref().unwrap_or(name));
    let name = escape(name);
    let home = escape(home);
    Ok(format!(
        r#"
    <jdk version="2">
      <name value="{name}" />
      <type value="JavaSDK" />
      <version value="{version}" />
      <homePath value="{home}" />
      <roots>
        <annotationsPath><root type="composite"><root url="jar://$APPLICATION_HOME_DIR$/plugins/java/lib/resources/jdkAnnotations.jar!/" type="simple" /></root></annotationsPath>
        <classPath><root type="composite">{classes}</root></classPath>
        <javadocPath><root type="composite" /></javadocPath>
        <sourcePath><root type="composite">{sources}</root></sourcePath>
      </roots>
      <additional />
    </jdk>"#
    ))
}
