//! Finds, reads and merges configuration files.
use crate::paths::{self, PathText};
use crate::bundled::DEFAULT_SETTINGS;
use crate::glob::CWD;
use crate::pnp::{Packages, is_file};
use crate::settings::{Origin, Settings, parse, resolve_path};
use anyhow::{Result, anyhow, bail};
use rustc_hash::FxHashMap;
use serde_json::Value;
use std::borrow::Cow;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

/// Places searched in each folder, in order.
pub fn search_places() -> Vec<String> {
    const EXTENSIONS: [&str; 11] = [".json", ".jsonc", ".yaml", ".yml", ".mjs", ".cjs", ".js", ".toml", ".mts", ".ts", ".cts"];
    let mut list: Vec<String> = "package.json .cspell.json cspell.json .cSpell.json cSpell.json .cspell.jsonc cspell.jsonc \
        .vscode/cspell.json .vscode/cSpell.json .vscode/.cspell.json \
        .cspell.config.json .cspell.config.jsonc .cspell.config.yaml .cspell.config.yml \
        cspell.config.json cspell.config.jsonc cspell.config.yaml cspell.config.yml"
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    let mut add = |name: &str| list.extend(EXTENSIONS.iter().map(|e| format!("{name}{e}")));
    add("cspell.config");
    add(".cspell.config");
    list.extend(
        ".cspell.yaml .cspell.yml cspell.yaml cspell.yml .config/.cspell.json .config/cspell.json .config/.cSpell.json \
         .config/cSpell.json .config/.cspell.jsonc .config/cspell.jsonc"
            .split_whitespace()
            .map(str::to_owned),
    );
    let mut add = |name: &str| list.extend(EXTENSIONS.iter().map(|e| format!("{name}{e}")));
    add(".config/cspell.config");
    add(".config/.cspell.config");
    list.extend([".config/cspell.yaml".to_owned(), ".config/cspell.yml".to_owned()]);
    list
}

/// Largest size of unpacked data; the largest cspell dictionary has 12 MB.
pub const MAX_UNPACKED: u64 = 50 << 20;

/// Start of the names of files that a configuration brings along in `vfs`.
pub const VIRTUAL: &str = "cspell-vfs:";
static FILES: LazyLock<Mutex<FxHashMap<PathBuf, Vec<u8>>>> = LazyLock::new(Default::default);

pub fn add_virtual(url: &str, file: &Value) {
    let Some(text) = file["data"].as_str().filter(|_| url.starts_with(VIRTUAL)) else { return };
    let data = if file["encoding"].as_str().is_some_and(|e| e.starts_with("base64")) { base64(text) } else { text.as_bytes().to_vec() };
    FILES.lock().unwrap().insert(url.into(), data);
}

fn base64(text: &str) -> Vec<u8> {
    let (mut out, mut bits, mut n) = (vec![], 0u32, 0);
    for b in text.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => continue,
        };
        bits = bits << 6 | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    out
}

/// Reads a file named by a project. Devices and pipes are refused: they could block, or never end.
pub fn read_file(path: &Path) -> std::io::Result<Vec<u8>> {
    if path.starts_with(VIRTUAL) {
        return FILES.lock().unwrap().get(path).cloned().ok_or_else(|| std::io::ErrorKind::NotFound.into());
    }
    if let Some(data) = crate::pnp::read(path) {
        return data;
    }
    if path.metadata().is_ok_and(|m| !m.is_file() && !m.is_dir()) {
        return Err(std::io::Error::other("not a regular file"));
    }
    std::fs::read(path)
}

/// `read_file` for text without special encodings.
pub fn read_plain(path: &Path) -> std::io::Result<String> {
    read_file(path).map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Unpacks gzip data; anything else stays as it is.
pub fn gunzip(bytes: Vec<u8>) -> std::io::Result<Vec<u8>> {
    if !bytes.starts_with(&[0x1f, 0x8b]) {
        return Ok(bytes);
    }
    let mut out = vec![];
    match flate2::read::MultiGzDecoder::new(&bytes[..]).take(MAX_UNPACKED + 1).read_to_end(&mut out) {
        Ok(n) if n as u64 > MAX_UNPACKED => Err(std::io::Error::other("the unpacked data is too large")),
        Ok(_) => Ok(out),
        Err(_) => Ok(bytes),
    }
}

/// Text of a file, decoded the way cspell-io does it: gzip, UTF-16 (guessed from two bytes) or UTF-8.
pub fn decode(mut bytes: Vec<u8>) -> std::io::Result<String> {
    // Packed data can contain itself, so the number of rounds is limited.
    for _ in 0..4 {
        bytes = gunzip(bytes)?;
    }
    Ok(decode_text(bytes))
}

fn decode_text(bytes: Vec<u8>) -> String {
    let utf16 = |unit: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|b| unit([b[0], b[1]])).collect();
        let units = units.strip_prefix(&[0xfeff]).unwrap_or(&units);
        let mut text = String::from_utf16_lossy(units);
        if bytes.len() % 2 == 1 {
            text.push('\u{fffd}');
        }
        text
    };
    match (bytes.first(), bytes.get(1)) {
        (Some(0xfe), Some(0xff)) => return utf16(u16::from_be_bytes),
        (Some(0xff), Some(0xfe)) => return utf16(u16::from_le_bytes),
        (Some(0), Some(b)) if *b != 0 => return utf16(u16::from_be_bytes),
        (Some(a), Some(0)) if *a != 0 => return utf16(u16::from_le_bytes),
        _ => {}
    }
    let mut text = String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
    if text.starts_with('\u{feff}') {
        text.drain(..3);
    }
    text
}

pub fn read_text(path: &Path) -> Result<String> {
    Ok(decode(read_file(path)?)?)
}

/// Removes comments and trailing commas.
fn strip_jsonc(text: &str) -> Cow<'_, str> {
    if serde_json::from_str::<serde::de::IgnoredAny>(text).is_ok() {
        return Cow::Borrowed(text);
    }
    let b = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'"' => {
                let start = i;
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    i += 1 + (b[i] == b'\\') as usize;
                }
                i = (i + 1).min(b.len());
                out.extend(&b[start..i]);
            }
            b'/' if b.get(i + 1) == Some(&b'/') => i += b[i..].iter().position(|c| *c == b'\n').unwrap_or(b.len() - i),
            b'/' if b.get(i + 1) == Some(&b'*') => i += text[i..].find("*/").map_or(b.len() - i, |n| n + 2),
            c => {
                if matches!(c, b']' | b'}') {
                    let end = out.iter().rposition(|c| !c.is_ascii_whitespace());
                    if let Some(end) = end.filter(|e| out[*e] == b',') {
                        out.remove(end);
                    }
                }
                out.push(c);
                i += 1;
            }
        }
    }
    Cow::Owned(String::from_utf8(out).unwrap())
}

fn read_value(path: &Path) -> Result<Value> {
    parse_text(path, &read_text(path)?)
}

/// Whether settings are written in JavaScript or TypeScript.
pub fn is_script(path: &Path) -> bool {
    let ext = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    ["js", "mjs", "cjs", "ts", "mts", "cts"].contains(&ext.as_str())
}

/// Message for scripts that `js` does not understand.
const SCRIPT: &str = "This file would have to be run to read its settings; use --allow-js if you trust it.";

/// Settings in the text of a configuration file; the name decides the format.
pub fn parse_text(path: &Path, text: &str) -> Result<Value> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let value = parse_any(path, text)?;
    if name == "package.json" {
        return Ok(value.get("cspell").cloned().unwrap_or(Value::Null));
    }
    match value {
        Value::Null => Ok(Value::Object(Default::default())),
        Value::Object(_) => Ok(value),
        _ => bail!("Unable to parse the file"),
    }
}

/// Value of a data file.
pub fn parse_any(path: &Path, text: &str) -> Result<Value> {
    let ext = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let text = text.trim_start_matches('\u{feff}');
    Ok(match ext.as_str() {
        "yaml" | "yml" => crate::yaml::parse(text)?,
        "toml" => serde_json::to_value(toml::from_str::<toml::Table>(text)?)?,
        _ => serde_json::from_str(&strip_jsonc(text))?,
    })
}

pub fn default_settings() -> Settings {
    let value: Value = serde_json::from_str(DEFAULT_SETTINGS).unwrap();
    parse(&value, &Origin { file: Path::new("/__bundled__/default.json"), glob_root: "/__bundled__".into() })
}

/// What remains of the defaults with `loadDefaultConfiguration: false`, see `_defaultSettingsBasis`.
pub fn basic_settings() -> Settings {
    let mut patterns = default_settings().patterns;
    let last = patterns.iter().position(|p| p.name == "everything").map_or(0, |i| i + 1);
    patterns.truncate(last);
    Settings {
        language: Some("en".into()),
        enabled: Some(true),
        max_number_of_problems: Some(100),
        allow_compound_words: Some(false),
        patterns,
        ..Default::default()
    }
}

/// Settings of the user for all projects, see `cspell link`: the folders to look in, the first one is for writing.
pub fn global_places() -> Vec<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let home = paths::home();
    let config = var("XDG_CONFIG_HOME").or_else(|| home.as_ref().map(|h| h.join(".config")));
    let own = if cfg!(windows) {
        var("APPDATA").map(|d| d.join("cspell").join("Config"))
    } else if cfg!(target_os = "macos") {
        home.map(|h| h.join("Library/Preferences/cspell"))
    } else {
        config.as_ref().map(|c| c.join("cspell"))
    };
    [own, config.map(|c| c.join("configstore"))].into_iter().flatten().map(|d| d.join("cspell.json")).collect()
}

/// The file with the settings of the user, if there is one.
pub fn global_file() -> Option<(PathBuf, Value)> {
    global_places().into_iter().find_map(|p| {
        let value: Value = serde_json::from_str(&read_plain(&p).ok()?).ok()?;
        Some((p, value))
    })
}

pub struct Loader {
    /// From `--root`: base of the globs of files without a version.
    glob_root: Option<String>,
    cwd: PathBuf,
    places: Vec<String>,
    /// Finished files; `None` while a file is being read.
    files: FxHashMap<PathBuf, Option<Arc<Settings>>>,
    found: FxHashMap<PathBuf, Option<PathBuf>>,
    packages: Option<Packages>,
}

/// Packages of dictionaries that are part of the binary.
fn is_bundled_package(import: &str) -> bool {
    static LIST: &str = include_str!("../assets/DICTIONARIES.md");
    let name: Vec<&str> = import.splitn(3, '/').take(2).collect();
    LIST.split(|c: char| c.is_whitespace() || c == '|' || c == '`').any(|w| w == name.join("/"))
}

impl Loader {
    pub fn new(glob_root: Option<String>, cwd: &str) -> Loader {
        Loader { glob_root, cwd: PathBuf::from(cwd), places: search_places(), files: Default::default(), found: Default::default(), packages: None }
    }

    fn scan(&self, dir: &Path) -> Option<PathBuf> {
        let names = |d: &Path| -> Vec<String> {
            std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| !t.is_dir())).map(|e| e.file_name().to_string_lossy().into_owned()).collect()
        };
        let here = names(dir);
        let (vscode, config) = (names(&dir.join(".vscode")), names(&dir.join(".config")));
        self.places.iter().find_map(|p| {
            let (list, name) = match p.split_once('/') {
                Some((".vscode", n)) => (&vscode, n),
                Some((_, n)) => (&config, n),
                None => (&here, p.as_str()),
            };
            let file = dir.join(p);
            let ok = list.iter().any(|n| n == name) && (p != "package.json" || read_value(&file).is_ok_and(|v| v.is_object() || v.is_array()));
            ok.then_some(file)
        })
    }

    /// Nearest configuration file, looking upward from `dir`.
    pub fn search(&mut self, dir: &Path, stops: &[(PathBuf, bool)]) -> Option<PathBuf> {
        if let Some(found) = self.found.get(dir) {
            return found.clone();
        }
        let stop = stops.iter().find(|(s, _)| s == dir);
        let mut found = if stop.is_some_and(|s| s.1) { None } else { self.scan(dir) };
        if found.is_none() && stop.is_none() && let Some(parent) = dir.parent() {
            found = self.search(parent, stops);
        }
        self.found.insert(dir.to_owned(), found.clone());
        found
    }

    /// Configuration files that were read or could not be read.
    pub fn loaded(&self) -> impl Iterator<Item = &PathBuf> {
        self.files.keys()
    }

    /// Forgets search results that were made with other stops.
    pub fn reset_search(&mut self) {
        self.found.clear();
    }

    /// Path below the current folder, as shown in messages.
    fn short(&self, path: &Path) -> String {
        {
            let near = crate::glob::relative(&crate::glob::dir(&self.cwd.text(), "/"), &path.text());
            if near.starts_with("..") { near } else { format!("./{near}") }
        }
    }

    /// File of a package or of a file in a package.
    fn resolve_package(&self, name: &str, from: &Path) -> Option<PathBuf> {
        let dir = from.parent().unwrap_or(Path::new("/"));
        let (package, rest) = name.match_indices('/').nth(name.starts_with('@') as usize).map_or((name, ""), |(i, _)| (&name[..i], &name[i + 1..]));
        let linked = self.packages.as_ref().and_then(|p| p.resolve(package, from));
        linked.into_iter().chain(dir.ancestors().map(|d| d.join("node_modules").join(package))).find_map(|p| {
            let pkg: Value = serde_json::from_str(&read_plain(&p.join("package.json")).unwrap_or_default()).unwrap_or_default();
            let file = |v: &Value| v.as_str().map(|f| crate::glob::normalize(&p.join(f)));
            let exported = |v: &Value| [v, &v["import"], &v["import"]["default"], &v["require"], &v["require"]["default"], &v["default"]].into_iter().find_map(file);
            let options = if rest.is_empty() {
                let main = pkg["main"].as_str().unwrap_or("index.js");
                let main = [main.to_owned(), format!("{main}.js"), format!("{main}/index.js")].map(|f| file(&Value::String(f)));
                [exported(&pkg["exports"]), exported(&pkg["exports"]["."])].into_iter().chain(main).collect()
            } else {
                vec![Some(crate::glob::normalize(&p.join(rest))), exported(&pkg["exports"][format!("./{rest}")]), Some(crate::glob::normalize(&p.join(format!("{rest}.js"))))]
            };
            options.into_iter().flatten().find(|f| is_file(f))
        })
    }

    /// Whether `name` can be imported by the configuration file `from` as a package.
    pub fn has_package(&self, name: &str, from: &Path) -> bool {
        !name.starts_with(['.', '~']) && !paths::is_absolute(name) && (is_bundled_package(name) || self.resolve_package(name, from).is_some())
    }

    /// Own settings of a file.
    pub fn raw(&self, file: &Path) -> Result<Value> {
        self.value(file).0
    }

    fn resolve_import(&self, name: &str, from: &Path) -> Result<Option<PathBuf>> {
        let path = resolve_path(name, from.parent().unwrap_or(Path::new("/")));
        if is_file(&path) {
            return Ok(Some(path));
        }
        if !name.starts_with(['.', '~']) && !paths::is_absolute(name) {
            if is_bundled_package(name) {
                return Ok(None);
            }
            if let Some(file) = self.resolve_package(name, from) {
                return Ok(Some(file));
            }
        }
        Err(anyhow!("Failed to resolve configuration file: \"{name}\" referenced from \"{}\"", self.short(from)))
    }

    /// Settings of a file, and the other files they come from.
    fn value(&self, file: &Path) -> (Result<Value>, Vec<PathBuf>) {
        if !is_script(file) {
            return (read_value(file), vec![]);
        }
        let (value, files) = crate::js::load(file, &|name, from| self.resolve_package(name, from));
        let value = value.or_else(|e| if crate::node::allowed() { crate::node::settings(file) } else { Err(anyhow!("{SCRIPT}\n  {e}")) });
        (value, files)
    }

    pub fn load(&mut self, file: &Path) -> Arc<Settings> {
        if let Some(known) = self.files.get(file) {
            return known.clone().unwrap_or_default();
        }
        self.files.insert(file.to_owned(), None);
        let settings = Arc::new(self.read(file).unwrap_or_else(|e| Settings { errors: vec![self.explain(file, e)], ..Default::default() }));
        self.files.insert(file.to_owned(), Some(settings.clone()));
        settings
    }

    fn explain(&self, file: &Path, error: anyhow::Error) -> String {
        let reason = if error.to_string().starts_with(SCRIPT) {
            error.to_string()
        } else if is_file(file) {
            format!("Unable to parse file://{}\n  {error}", paths::in_address(&file.text()))
        } else {
            let name = file.strip_prefix(&self.cwd).unwrap_or(file);
            format!("Failed to resolve configuration file: \"{}\" referenced from \"./\"", name.show())
        };
        format!("Error: Failed to read config file: \"{}\"\n  {reason}", file.show())
    }

    fn read(&mut self, file: &Path) -> Result<Settings> {
        let (value, files) = self.value(file);
        let value = value?;
        let mut own = parse(&value, &Origin { file, glob_root: self.glob_root(&value, file) });
        if is_script(file) {
            own.computed = vec![crate::cache::hash(value.to_string().as_bytes())];
        }
        if value["usePnP"].as_bool() == Some(true) && self.packages.is_none() {
            let names = value["pnpFiles"].as_array().map_or_else(|| vec![".pnp.cjs".into(), ".pnp.js".into()], |a| a.iter().filter_map(|n| n.as_str().map(str::to_owned)).collect::<Vec<_>>());
            self.packages = Packages::find(file.parent().unwrap_or(file), &names);
        }
        let imports: Vec<&str> = match &value["import"] {
            Value::String(s) => vec![s],
            Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
            _ => vec![],
        };
        let mut merged: Option<Settings> = None;
        let mut errors = vec![];
        for name in imports {
            match self.resolve_import(name, file) {
                Ok(None) => {}
                Err(e) => errors.push(format!("Configuration Loader Error: {e}")),
                Ok(Some(path)) => {
                    let imported = self.load(&path);
                    match &mut merged {
                        Some(m) => m.merge(&imported),
                        None => merged = Some((*imported).clone()),
                    }
                }
            }
        }
        let mut result = match merged {
            Some(mut m) => {
                m.merge(&own);
                m
            }
            None => own,
        };
        result.errors.extend(errors);
        result.sources.push(file.to_owned());
        result.sources.extend(files.into_iter().filter(|f| f != file));
        Ok(result)
    }

    /// `resolveGlobRoot`
    fn glob_root(&self, v: &Value, file: &Path) -> String {
        let mut dir = file.parent().unwrap_or(Path::new("/"));
        if dir.file_name().is_some_and(|n| n == ".vscode" || n == ".config") {
            dir = dir.parent().unwrap_or(dir);
        }
        let version = &v["version"];
        let is_first = version.as_str() == Some("0.1") || version.as_f64() == Some(0.1);
        let no_version = version.is_null() || version.as_str() == Some("");
        match v["globRoot"].as_str() {
            Some(r) if r.starts_with("${cwd}") => r.to_owned(),
            Some(r) => resolve_path(r, dir).text().into_owned(),
            None if is_first || no_version && (self.glob_root.is_some() || file.parent().is_some_and(|d| d.ends_with(".vscode"))) => {
                self.glob_root.clone().unwrap_or_else(|| CWD.to_owned())
            }
            None => dir.text().into_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jsonc() {
        let v: Value = serde_json::from_str(&strip_jsonc("{ // c\n \"a\": [\"x//y\", 1,], /* , */ }")).unwrap();
        assert_eq!(v, serde_json::json!({"a": ["x//y", 1]}));
    }

    #[test]
    fn utf16() {
        assert_eq!(decode_text(vec![0xff, 0xfe, b'a', 0]), "a");
        assert_eq!(decode_text(vec![b'a', 0, b'b', 0]), "ab");
        assert_eq!(decode_text(vec![0, b'a']), "a");
        assert_eq!(decode_text(vec![0xef, 0xbb, 0xbf, b'a']), "a");
    }
}
