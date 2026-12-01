//! R02 (NR-01): the editor reaches the document engine only through `rhwp-wrap`.
//!
//! These checks read the manifests, lock files and sources of the checkout. They complement the
//! Cargo graph audit in `scripts/Test-NativePreparedEngine.ps1` and the R04 adapter isolation test:
//! no editor manifest declares the engine crate, the lock files resolve the engine only below the
//! wrapper, no editor source names the engine crate, the types the wrapper re-exports from its engine
//! adapter carry no engine type, and an outside consumer opens, lays out and re-encodes documents with
//! facade types alone.

use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, Jueony, PageLayout, Paragraph, ReplaceText, TextRange, open,
};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// The engine crate name, built at run time so this file never contains its path prefix.
fn engine() -> String {
    ["rh", "wp"].concat()
}

fn editor_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn wrapper_root() -> PathBuf {
    editor_root().join("../../engine/rhwp-wrap")
}

fn rust_files(directory: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else { return };
    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
}

/// `(section, key, value)` for every `key = value` line of a Cargo manifest dependency table.
fn manifest_dependencies(manifest: &str) -> Vec<(String, String, String)> {
    let mut section = String::new();
    let mut found = Vec::new();
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = line.trim_matches(&['[', ']'][..]).trim().to_owned();
            continue;
        }
        let is_dependency_table = section.ends_with("dependencies");
        let is_dependency_subtable = section.contains("dependencies.");
        if !is_dependency_table && !is_dependency_subtable {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let key = key.trim().trim_matches('"');
        if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            continue;
        }
        found.push((section.clone(), key.to_owned(), value.trim().to_owned()));
    }
    found
}

/// Engine declarations in one manifest: the crate key itself, a renamed `package`, or a subtable.
fn engine_declarations(manifest: &str) -> Vec<String> {
    let engine = engine();
    let renamed = format!("package = \"{engine}\"");
    let mut found = Vec::new();
    for (section, key, value) in manifest_dependencies(manifest) {
        let compact = value.replace(' ', "");
        let subtable = section.rsplit('.').next().unwrap_or_default().trim_matches('"') == engine;
        if key == engine || value.contains(&renamed) || compact.contains(&renamed.replace(' ', "")) || subtable {
            found.push(format!("[{section}] {key} = {value}"));
        }
    }
    found
}

#[test]
fn r02_editor_manifests_reach_the_engine_only_through_the_wrapper() {
    let editor = fs::read_to_string(editor_root().join("Cargo.toml")).unwrap();
    let history = fs::read_to_string(editor_root().join("document-history-gix/Cargo.toml")).unwrap();
    for (name, manifest) in [("editor", &editor), ("document history", &history)] {
        let declarations = engine_declarations(manifest);
        assert!(declarations.is_empty(), "{name} manifest declares the engine crate directly:\n{}", declarations.join("\n"));
    }
    let wrapper = manifest_dependencies(&editor).into_iter().find(|(section, key, _)| section == "dependencies" && key == "rhwp-wrap");
    let (_, _, value) = wrapper.expect("the editor must depend on rhwp-wrap in [dependencies]");
    assert!(value.replace('\\', "/").contains("engine/rhwp-wrap"), "rhwp-wrap must be the local wrapper path: {value}");
}

#[test]
fn r02_manifest_scan_flags_direct_renamed_and_subtable_engine_declarations() {
    let engine = engine();
    let sample = format!(
        "[package]\nname = \"sample\"\n\n[dependencies]\nrhwp-wrap = {{ path = \"../w\" }}\n{engine} = \"1\"\n\n\
         [target.'cfg(windows)'.dev-dependencies]\nalias = {{ package = \"{engine}\", path = \"../e\" }}\n\n\
         [build-dependencies.{engine}]\nversion = \"1\"\n\n[patch.crates-io]\n{engine} = {{ path = \"../p\" }}\n"
    );
    let found = engine_declarations(&sample);
    assert_eq!(found.len(), 3, "{found:#?}");
    assert!(found[0].starts_with("[dependencies]"));
    assert!(found[1].starts_with("[target.'cfg(windows)'.dev-dependencies] alias"));
    assert!(found[2].starts_with(&format!("[build-dependencies.{engine}]")));
}

/// `name -> direct dependency names` for every package in a Cargo.lock.
fn lock_packages(lock: &str) -> Vec<(String, Vec<String>)> {
    let mut packages: Vec<(String, Vec<String>)> = Vec::new();
    let mut in_dependencies = false;
    for line in lock.lines() {
        let trimmed = line.trim();
        if trimmed == "[[package]]" {
            packages.push((String::new(), Vec::new()));
            in_dependencies = false;
        } else if let Some(name) = trimmed.strip_prefix("name = ") {
            if let Some(package) = packages.last_mut() {
                package.0 = name.trim_matches('"').to_owned();
            }
        } else if let Some(rest) = trimmed.strip_prefix("dependencies = [") {
            let (items, closed) = match rest.strip_suffix(']') {
                Some(inner) => (inner, true),
                None => (rest, false),
            };
            if let Some(package) = packages.last_mut() {
                push_lock_dependencies(&mut package.1, items);
            }
            in_dependencies = !closed;
        } else if in_dependencies {
            let (items, closed) = match trimmed.strip_suffix(']') {
                Some(inner) => (inner, true),
                None => (trimmed, false),
            };
            if let Some(package) = packages.last_mut() {
                push_lock_dependencies(&mut package.1, items);
            }
            in_dependencies = !closed;
        }
    }
    packages
}

/// Adds the package names of `"name"`, `"name version"` or `"name version (source)"` entries.
fn push_lock_dependencies(dependencies: &mut Vec<String>, items: &str) {
    for item in items.split(',') {
        let entry = item.trim().trim_matches('"');
        if let Some(name) = entry.split(' ').next().filter(|name| !name.is_empty()) {
            dependencies.push(name.to_owned());
        }
    }
}

fn engine_dependents(lock: &str) -> BTreeSet<String> {
    let engine = engine();
    lock_packages(lock).into_iter().filter(|(_, dependencies)| dependencies.contains(&engine)).map(|(name, _)| name).collect()
}

#[test]
fn r02_lockfiles_resolve_the_engine_only_below_the_wrapper() {
    let engine = engine();
    let wrapper_only: BTreeSet<String> = ["rhwp-wrap".to_owned()].into_iter().collect();
    for lock_path in [editor_root().join("Cargo.lock"), wrapper_root().join("Cargo.lock")] {
        let lock = fs::read_to_string(&lock_path).unwrap();
        let packages = lock_packages(&lock);
        assert_eq!(packages.iter().filter(|(name, _)| *name == engine).count(), 1, "{}: one engine package", lock_path.display());
        assert_eq!(engine_dependents(&lock), wrapper_only, "{}: only rhwp-wrap may depend on the engine", lock_path.display());
    }
    let editor_lock = fs::read_to_string(editor_root().join("Cargo.lock")).unwrap();
    let editor = lock_packages(&editor_lock).into_iter().find(|(name, _)| name == "jueony-editor-native").unwrap();
    assert!(editor.1.iter().any(|name| name == "rhwp-wrap"));
    assert!(!editor.1.contains(&engine));
}

#[test]
fn r02_lock_scan_reports_a_second_engine_dependent() {
    let engine = engine();
    let lock = format!(
        "[[package]]\nname = \"{engine}\"\nversion = \"1.0.0\"\n\n\
         [[package]]\nname = \"rhwp-wrap\"\nversion = \"0.1.0\"\ndependencies = [\n \"png 0.18.1\",\n \"{engine}\",\n]\n\n\
         [[package]]\nname = \"bypass\"\nversion = \"0.1.0\"\ndependencies = [\"{engine} 1.0.0\"]\n"
    );
    let dependents: Vec<String> = engine_dependents(&lock).into_iter().collect();
    assert_eq!(dependents, ["bypass", "rhwp-wrap"]);
}

/// Source lines outside comments that name the engine crate by path or `extern crate`.
fn engine_references(source: &str) -> Vec<(usize, String)> {
    let path = format!("{}::", engine());
    let declaration = format!("extern crate {}", engine());
    let mut found = Vec::new();
    for (index, line) in source.lines().enumerate() {
        let code = line.split("//").next().unwrap_or_default();
        let mut named = code.contains(&declaration);
        let mut start = 0;
        while let Some(offset) = code[start..].find(&path) {
            let at = start + offset;
            let before = code[..at].chars().next_back();
            if !before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
                named = true;
            }
            start = at + path.len();
        }
        if named {
            found.push((index + 1, line.trim().to_owned()));
        }
    }
    found
}

#[test]
fn r02_editor_sources_never_name_the_engine_crate() {
    let root = editor_root();
    let mut files = Vec::new();
    for directory in ["src", "tests", "examples", "document-history-gix/src"] {
        rust_files(&root.join(directory), &mut files);
    }
    assert!(files.len() > 100, "the editor source tree was not found");
    let mut leaks = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).unwrap();
        for (line, code) in engine_references(&text) {
            leaks.push(format!("{}:{line}: {code}", file.strip_prefix(&root).unwrap().display()));
        }
    }
    assert!(leaks.is_empty(), "editor sources name the engine crate:\n{}", leaks.join("\n"));
}

#[test]
fn r02_source_scan_flags_engine_paths_and_skips_the_wrapper_and_comments() {
    let engine = engine();
    let sample = format!(
        "use rhwp_wrap::Document;\n// a note about {engine}::model\nlet a = {engine}::open();\n\
         let b = ::{engine}::Core::new();\nlet c = crate::adapters::rhwp_wrap::give();\nextern crate {engine};\n\
         let d = my_{engine}::x(); // {engine}::y\n"
    );
    let found: Vec<usize> = engine_references(&sample).into_iter().map(|(line, _)| line).collect();
    assert_eq!(found, vec![3, 4, 6]);
}

/// The text of one item that starts at `start`: a signature up to its body for functions, or the whole
/// declaration up to its closing brace or semicolon.
fn item_text(lines: &[&str], start: usize, signature_only: bool) -> String {
    let mut text = String::new();
    let mut depth = 0i64;
    let mut opened = false;
    for line in &lines[start..] {
        if signature_only {
            if let Some(cut) = line.find('{') {
                text.push_str(&line[..cut]);
                break;
            }
            text.push_str(line);
            text.push('\n');
            if line.trim_end().ends_with(';') {
                break;
            }
            continue;
        }
        text.push_str(line);
        text.push('\n');
        depth += line.matches('{').count() as i64 - line.matches('}').count() as i64;
        opened |= line.contains('{');
        if (opened && depth <= 0) || (!opened && line.trim_end().ends_with(';')) {
            break;
        }
    }
    text
}

/// Names the wrapper re-exports from its private engine adapter module (`pub use <adapter>::...;`).
fn adapter_reexports(lib: &str) -> Vec<String> {
    let prefix = format!("pub use {}::", engine());
    let mut names = Vec::new();
    let lines: Vec<&str> = lib.lines().collect();
    for (index, line) in lines.iter().enumerate() {
        if !line.starts_with(&prefix) {
            continue;
        }
        let statement = item_text(&lines, index, false);
        let statement = statement.trim().trim_end_matches(';');
        let list = match (statement.find('{'), statement.rfind('}')) {
            (Some(open), Some(close)) if open < close => statement[open + 1..close].to_owned(),
            _ => statement.rsplit("::").next().unwrap_or_default().to_owned(),
        };
        for item in list.split(',') {
            let item = item.trim();
            let item = item.split(" as ").next().unwrap_or_default();
            let name = item.rsplit("::").next().unwrap_or_default().trim();
            if !name.is_empty() && name != "self" {
                names.push(name.to_owned());
            }
        }
    }
    names
}

/// Public declarations of the wrapper that name an upstream engine path (`::<engine>::`).
fn public_engine_leaks(lib: &str, adapter_files: &[(String, String)]) -> Vec<String> {
    let upstream = format!("::{}::", engine());
    let upstream_use = format!("pub use ::{}", engine());
    let mut leaks = Vec::new();
    let lines: Vec<&str> = lib.lines().collect();
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        let is_function = trimmed.starts_with("pub fn ") || trimmed.starts_with("pub const fn ");
        let is_item = ["pub struct ", "pub enum ", "pub type ", "pub trait ", "pub use ", "pub const ", "pub static "]
            .iter()
            .any(|prefix| trimmed.starts_with(prefix));
        if !is_function && !is_item {
            continue;
        }
        let text = item_text(&lines, index, is_function);
        if text.contains(&upstream) || text.contains(&upstream_use) || trimmed.starts_with("pub extern crate") {
            leaks.push(format!("lib.rs:{}: {}", index + 1, trimmed));
        }
    }
    for name in adapter_reexports(lib) {
        for (file, source) in adapter_files {
            let lines: Vec<&str> = source.lines().collect();
            for (index, line) in lines.iter().enumerate() {
                let trimmed = line.trim_start();
                let defines = ["pub struct ", "pub enum ", "pub type ", "pub trait "].iter().any(|prefix| {
                    trimmed.strip_prefix(prefix).is_some_and(|rest| {
                        rest.starts_with(name.as_str())
                            && !rest[name.len()..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
                    })
                });
                if defines && item_text(&lines, index, false).contains(&upstream) {
                    leaks.push(format!("{file}:{}: {name}", index + 1));
                }
            }
        }
    }
    leaks
}

#[test]
fn r02_wrapper_public_surface_carries_no_engine_type() {
    let source = wrapper_root().join("src");
    let lib = fs::read_to_string(source.join("lib.rs")).unwrap();
    let mut files = Vec::new();
    rust_files(&source, &mut files);
    let adapter_files: Vec<(String, String)> = files
        .iter()
        .filter(|file| file.file_name().is_some_and(|name| name != "lib.rs"))
        .map(|file| (file.strip_prefix(&source).unwrap().display().to_string(), fs::read_to_string(file).unwrap()))
        .collect();
    assert!(adapter_reexports(&lib).len() > 10, "the wrapper's adapter re-exports were not found");
    let leaks = public_engine_leaks(&lib, &adapter_files);
    assert!(leaks.is_empty(), "public wrapper items name engine types:\n{}", leaks.join("\n"));
}

#[test]
fn r02_wrapper_surface_scan_flags_engine_types_in_public_items() {
    let engine = engine();
    let lib = format!(
        "mod {engine};\npub use {engine}::{{\n    Safe,\n    Leaky as Renamed,\n}};\n\
         pub fn fine(x: u32) -> u32 {{\n    ::{engine}::inner(x)\n}}\n\
         pub fn leaks() -> ::{engine}::Core {{\n    todo!()\n}}\npub enum Error {{\n    Engine(::{engine}::Error),\n}}\n"
    );
    let adapter = format!(
        "pub struct Safe {{\n    pub value: u32,\n}}\npub struct Leaky {{\n    pub core: ::{engine}::Core,\n}}\n\
         pub struct SafeExtra {{\n    pub core: ::{engine}::Core,\n}}\n"
    );
    assert_eq!(adapter_reexports(&lib), ["Safe", "Leaky"]);
    let leaks = public_engine_leaks(&lib, &[("adapter.rs".to_owned(), adapter)]);
    assert_eq!(leaks.len(), 3, "{leaks:#?}");
    assert!(leaks[0].starts_with("lib.rs:9:"));
    assert!(leaks[1].starts_with("lib.rs:12:"));
    assert_eq!(leaks[2], "adapter.rs:4: Leaky");
}

// An outside consumer written against the facade only, as in the R02/R04 facade probe.
fn inspect(editor: &Jueony, version: DocumentVersion) -> Result<PageLayout, DocumentError> {
    editor.page_layout(version, 0..1)
}

fn reopen(editor: &mut Jueony, version: DocumentVersion, format: DocumentFormat) -> Result<DocumentVersion, DocumentError> {
    let bytes = editor.encode_document(version, format)?;
    editor.open_document(&bytes)
}

#[test]
fn r02_outside_consumer_uses_facade_types_for_both_formats() {
    const BODY: Paragraph = Paragraph { section: 0, index: 0 };
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let edited = editor
        .replace_text(ReplaceText { version: blank, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: "경계 검사" })
        .unwrap();
    assert_eq!(inspect(&editor, edited).unwrap().total_pages, 1);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let reopened = reopen(&mut editor, edited, format).unwrap();
        assert_eq!(editor.paragraph(reopened, BODY).unwrap(), "경계 검사");
        assert_eq!(inspect(&editor, reopened).unwrap().total_pages, 1);
        editor.close_document(reopened).unwrap();
    }
    assert_eq!(editor.paragraph(blank, BODY), Err(DocumentError::StaleVersion));
}
