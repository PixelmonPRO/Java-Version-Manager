use super::{Report, files, sdk};
use java_manager_core::{Inventory, Kind};
use roxmltree::{Document, Node};
use std::{collections::HashSet, env, io, path::Path};

fn component<'a>(doc: &'a Document<'_>) -> io::Result<Node<'a, 'a>> {
    let root = doc.root_element();
    let mut components = root.children().filter(|node| {
        node.has_tag_name("component") && node.attribute("name") == Some("ProjectJdkTable")
    });
    match (
        root.has_tag_name("application"),
        components.next(),
        components.next(),
    ) {
        (true, Some(table), None) if table.tag_name().namespace().is_none() => Ok(table),
        _ => Err(io::Error::other(
            "Ожидается один application/component ProjectJdkTable",
        )),
    }
}

fn value<'a>(node: Node<'a, '_>, field: &str) -> io::Result<&'a str> {
    let mut fields = node.children().filter(|n| n.has_tag_name(field));
    let value = fields.next().and_then(|n| n.attribute("value"));
    match (value, fields.next()) {
        (Some(text), None) if !text.trim().is_empty() => Ok(text),
        _ => Err(io::Error::other(format!("Некорректное поле SDK: {field}"))),
    }
}

fn key(home: &str) -> String {
    home.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

fn missing(home: &str) -> bool {
    let path = Path::new(home);
    files::local(path)
        && !home.contains(['$', '%'])
        && path.ancestors().last().is_some_and(Path::is_dir)
        && matches!(path.try_exists(), Ok(false))
}

pub(super) fn validate(text: &str) -> io::Result<()> {
    let doc = Document::parse(text).map_err(io::Error::other)?;
    component(&doc)?;
    Ok(())
}

pub(super) fn update(text: &str, inventory: &Inventory, report: &mut Report) -> io::Result<String> {
    let doc = Document::parse(text).map_err(io::Error::other)?;
    let table = component(&doc)?;
    let mut homes = HashSet::new();
    let mut names = HashSet::new();
    let mut remove = Vec::new();
    for node in table
        .children()
        .filter(|n| n.has_tag_name("jdk") && n.tag_name().namespace().is_none())
    {
        let name = value(node, "name")?;
        if value(node, "type")? == "JavaSDK" {
            let home = value(node, "homePath")?;
            if missing(home) {
                report.stale.push(home.into());
                if report.cleanup {
                    remove.push(node.range());
                    continue;
                }
            }
            let expanded = match (home.strip_prefix("$USER_HOME$"), env::var("USERPROFILE")) {
                (Some(rest), Ok(profile)) => format!("{profile}{rest}"),
                _ => home.to_owned(),
            };
            if !homes.insert(key(&expanded)) {
                report.conflicts.push(home.to_owned());
            }
        }
        if !names.insert(name.to_lowercase()) {
            report.conflicts.push(name.to_owned());
        }
    }
    let mut add = String::new();
    for item in inventory
        .installations
        .iter()
        .filter(|i| i.kind == Kind::Jdk)
    {
        let home = sdk::path_text(&item.home)?;
        if !homes.insert(key(&home)) {
            continue;
        }
        let name = item
            .home
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| io::Error::other("Нет имени JDK"))?;
        if !names.insert(name.to_lowercase()) {
            report.conflicts.push(name.to_owned());
            continue;
        }
        add.push_str(&sdk::element(item, &home, name)?);
        report.add.push(home);
    }
    let mut result = text.to_owned();
    if !add.is_empty() {
        let range = table.range();
        let xml = text
            .get(range.clone())
            .ok_or_else(|| io::Error::other("Ошибка границ XML"))?;
        let replacement = if let Some(open) = xml.strip_suffix("/>") {
            format!("{open}>{add}\n  </component>")
        } else {
            let (open, close) = xml
                .rsplit_once("</")
                .ok_or_else(|| io::Error::other("Нет закрывающего тега"))?;
            format!("{open}{add}\n  </{close}")
        };
        result.replace_range(range, &replacement);
    }
    for range in remove.into_iter().rev() {
        result.replace_range(range, "");
    }
    validate(&result)?;
    Ok(result)
}
