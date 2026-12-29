//! Compile checked translations into typed functions. No catalogue files are needed at run time.
use std::{collections::BTreeMap, env, error::Error, fmt::Write, fs, path::PathBuf};

type Catalogue = BTreeMap<String, String>;

struct UniqueMessages;

impl<'de> serde::de::Visitor<'de> for UniqueMessages {
    type Value = Catalogue;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a flat catalogue with unique string keys")
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Catalogue, A::Error> {
        use serde::de::Error as _;
        let mut entries = Catalogue::new();
        while let Some(key) = map.next_key::<String>()? {
            match entries.entry(key) {
                std::collections::btree_map::Entry::Occupied(duplicate) => {
                    return Err(A::Error::custom(format!(
                        "Duplicate key {}",
                        duplicate.key()
                    )));
                }
                std::collections::btree_map::Entry::Vacant(slot) => {
                    slot.insert(map.next_value()?);
                }
            }
        }
        Ok(entries)
    }
}

const LANGUAGES: [(&str, &str); 7] = [
    ("ru", "Ru"),
    ("en", "En"),
    ("de", "De"),
    ("es", "Es"),
    ("fr", "Fr"),
    ("pt-BR", "PtBr"),
    ("zh-CN", "ZhCn"),
];

fn identifier(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c == b'_' || c.is_ascii_digit())
}

fn parameters(text: &str) -> Result<Vec<&str>, String> {
    let mut result = Vec::new();
    for part in text.split('{').skip(1) {
        let (name, _) = part
            .split_once('}')
            .ok_or_else(|| format!("Missing closing brace: {text}"))?;
        if !identifier(name) || result.contains(&name) {
            return Err(format!("Invalid or repeated parameter {name}: {text}"));
        }
        result.push(name);
    }
    if text.matches('}').count() != result.len() || text.trim().is_empty() {
        return Err(format!("Invalid translation: {text}"));
    }
    Ok(result)
}

fn read(code: &str) -> Result<Catalogue, Box<dyn Error>> {
    use serde::Deserializer as _;
    let path = format!("locales/{code}.json");
    println!("cargo:rerun-if-changed={path}");
    let data = fs::read(&path)?;
    let mut parser = serde_json::Deserializer::from_slice(&data);
    let messages = parser
        .deserialize_map(UniqueMessages)
        .map_err(|error| format!("{path}: {error}"))?;
    parser.end()?;
    Ok(messages)
}

fn main() -> Result<(), Box<dyn Error>> {
    let source = read("ru")?;
    let mut translations = Vec::new();
    for (code, variant) in LANGUAGES {
        let entries = read(code)?;
        if entries.keys().ne(source.keys()) {
            return Err(format!("Translation keys differ in {code}.json").into());
        }
        translations.push((variant, entries));
    }

    let mut output = String::new();
    for (key, text) in &source {
        if !identifier(key) {
            return Err(format!("Invalid message identifier {key}").into());
        }
        let names = parameters(text)?;
        let args = names
            .iter()
            .map(|name| format!("{name}: impl std::fmt::Display"))
            .collect::<Vec<_>>()
            .join(", ");
        let ty = if names.is_empty() {
            "&'static str"
        } else {
            "String"
        };
        let doc = format!("`{text}`");
        writeln!(
            output,
            "#[doc = {doc:?}] #[must_use] pub fn {key}({args}) -> {ty} {{ match super::current() {{"
        )?;
        let mut arms: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (variant, entries) in &translations {
            let value = entries.get(key).ok_or_else(|| format!("Missing {key}"))?;
            let translated = parameters(value)?;
            if translated.len() != names.len() || !names.iter().all(|n| translated.contains(n)) {
                return Err(format!("Parameters differ for {variant}/{key}").into());
            }
            let literal = if names.is_empty() {
                format!("{value:?}")
            } else {
                format!("format!({value:?})")
            };
            arms.entry(literal)
                .or_default()
                .push(format!("super::Language::{variant}"));
        }
        for (literal, patterns) in arms {
            writeln!(output, "{} => {literal},", patterns.join(" | "))?;
        }
        output.push_str("} }\n");
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").ok_or("Missing OUT_DIR")?);
    fs::write(dir.join("messages.rs"), output)?;
    Ok(())
}
