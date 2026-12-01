//! R04 (NR-03): only the engine adapter names the wrapper crate.
//!
//! Product code everywhere else in the editor (the library, the services, the facade, the window
//! and the binaries) reaches the engine through the Jueony facade and `adapters/`. Test code may
//! still build wrapper fixtures, so test files (`tests.rs`, `*_test.rs`, `*_tests.rs`) and items
//! under a `#[cfg(test)]`-style attribute are not product code. An inline test module is taken to
//! run to the end of its file, as test modules here do.

use std::fs;
use std::path::{Path, PathBuf};

fn rust_files(directory: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
}

fn is_test_file(path: &Path) -> bool {
    let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or_default();
    stem == "tests" || stem.ends_with("_test") || stem.ends_with("_tests")
}

fn is_test_attribute(line: &str) -> bool {
    ["#[cfg(test)]", "#[cfg(all(test", "#[cfg(any(test"].iter().any(|prefix| line.starts_with(prefix))
}

fn names_wrapper(line: &str) -> bool {
    line.contains("rhwp_wrap::") || line.contains("use rhwp_wrap")
}

fn braces(line: &str) -> i64 {
    line.matches('{').count() as i64 - line.matches('}').count() as i64
}

/// The product lines of one source file that name the wrapper crate, with their line numbers.
fn product_wrapper_lines(source: &str) -> Vec<(usize, String)> {
    let mut lines = source.lines().enumerate().peekable();
    let mut found = Vec::new();
    while let Some((index, line)) = lines.next() {
        let trimmed = line.trim_start();
        if is_test_attribute(trimmed) {
            while lines.peek().is_some_and(|(_, next)| next.trim_start().starts_with("#[")) {
                lines.next();
            }
            let Some((_, item)) = lines.next() else { break };
            let item = item.trim_start();
            let is_module = ["mod ", "pub mod ", "pub(crate) mod ", "pub(super) mod "].iter().any(|prefix| item.starts_with(prefix));
            if is_module {
                if item.trim_end().ends_with('{') {
                    break;
                }
                continue;
            }
            let mut depth = braces(item);
            while depth > 0 {
                let Some((_, next)) = lines.next() else { break };
                depth += braces(next);
            }
            continue;
        }
        if names_wrapper(line) {
            found.push((index + 1, line.trim().to_owned()));
        }
    }
    found
}

#[test]
fn product_code_outside_the_adapter_never_names_the_wrapper_crate() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let adapters = source.join("adapters");
    let mut files = Vec::new();
    rust_files(&source, &mut files);
    assert!(files.len() > 100, "the source tree was not found");
    let mut leaks = Vec::new();
    for file in files.iter().filter(|file| !file.starts_with(&adapters) && !is_test_file(file)) {
        let text = fs::read_to_string(file).unwrap();
        for (line, code) in product_wrapper_lines(&text) {
            leaks.push(format!("{}:{line}: {code}", file.strip_prefix(&source).unwrap().display()));
        }
    }
    assert!(leaks.is_empty(), "engine types outside adapters/:\n{}", leaks.join("\n"));
}

#[test]
fn the_isolation_scan_flags_product_code_and_skips_test_items() {
    let sample = "\
use crate::contracts::DocumentError;
fn product() { let _ = rhwp_wrap::new_document(); }
#[cfg(test)]
fn helper() {
    let _ = rhwp_wrap::open_document(&[]);
}
#[cfg(all(test, feature = \"x\"))]
use rhwp_wrap::Document;
fn later() -> rhwp_wrap::DocumentFormat { todo!() }
#[cfg(test)]
#[path = \"sample_tests.rs\"]
mod sample_tests;
#[path = \"adapters/rhwp_wrap.rs\"]
mod adapters;
#[cfg(test)]
mod tests {
    use rhwp_wrap::NewDocument;
}
";
    let found: Vec<usize> = product_wrapper_lines(sample).into_iter().map(|(line, _)| line).collect();
    assert_eq!(found, vec![2, 9]);
    assert!(is_test_file(Path::new("src/window_tabs_test.rs")));
    assert!(is_test_file(Path::new("src/workspaces/store_tests.rs")));
    assert!(!is_test_file(Path::new("src/preview.rs")));
}
