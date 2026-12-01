//! R12 boundary check. The window and dialog modules are the UI. They do not open stores, start
//! model jobs, pick provider ports, build provider adapters or call the engine wrapper
//! themselves. Those calls belong to the sessions (`preference_session`, `workspace_session`,
//! `credential_session`, `model_launch`, `model_port_router`) and to the document services.
//!
//! The check reads the source files, blanks comments and literals, and skips every item or
//! statement under a `#[cfg(...)]` that needs `test`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Calls the UI may not make itself, matched as written in code.
const FORBIDDEN: &[&str] = &[
    "ModelJob::spawn",
    "ports::",
    "OpenAiResponses::new",
    "OpenAiResponses::loopback",
    "AnthropicMessages::new",
    "GeminiGenerateContent::new",
    "HyperClovaChatCompletions::new",
    "rhwp_wrap::",
    "RhwpWrap::",
];

fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Blanks comments, string literals and character literals. Line breaks stay where they were.
fn code_only(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        let previous = if i > 0 { chars[i - 1] } else { ' ' };
        if c == '/' && next == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && next == Some('*') {
            i += 2;
            while i < chars.len() && !(chars[i] == '*' && chars.get(i + 1) == Some(&'/')) {
                if chars[i] == '\n' {
                    out.push('\n');
                }
                i += 1;
            }
            i += 2;
            continue;
        }
        // Raw strings: r"…", r#"…"#, br#"…"#.
        if (c == 'r' || (c == 'b' && next == Some('r'))) && !is_ident(previous) {
            let mut j = if c == 'b' { i + 2 } else { i + 1 };
            let mut hashes = 0;
            while chars.get(j) == Some(&'#') {
                hashes += 1;
                j += 1;
            }
            if chars.get(j) == Some(&'"') {
                j += 1;
                while j < chars.len() {
                    if chars[j] == '"' && (0..hashes).all(|k| chars.get(j + 1 + k) == Some(&'#')) {
                        j += 1 + hashes;
                        break;
                    }
                    if chars[j] == '\n' {
                        out.push('\n');
                    }
                    j += 1;
                }
                out.push_str("\"\"");
                i = j;
                continue;
            }
        }
        if c == '"' {
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' {
                    i += 1;
                }
                if chars.get(i) == Some(&'\n') {
                    out.push('\n');
                }
                i += 1;
            }
            i += 1;
            out.push_str("\"\"");
            continue;
        }
        if c == '\'' {
            // A character literal. A lifetime such as `'a` has no closing quote right after it.
            if next == Some('\\') {
                if let Some(end) = (i + 3..(i + 12).min(chars.len())).find(|&k| chars[k] == '\'') {
                    i = end + 1;
                    out.push_str("' '");
                    continue;
                }
            } else if chars.get(i + 2) == Some(&'\'') {
                i += 3;
                out.push_str("' '");
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// True for a `#[cfg(...)]` that needs `test` and has no `not(...)`.
fn needs_test(attribute: &str) -> bool {
    !attribute.contains("not(")
        && attribute.split(|c: char| !is_ident(c)).any(|word| word == "test")
}

/// Production lines of blanked code, as (1-based line, code). Test items and statements are left out.
fn production_lines(code: &str) -> Vec<(usize, String)> {
    let mut lines = Vec::new();
    let mut depth: i64 = 0;
    let mut skip_from: Option<i64> = None;
    let mut pending = false;
    for (index, line) in code.lines().enumerate() {
        let trimmed = line.trim();
        let mut starts = false;
        if trimmed.starts_with("#[cfg(") {
            if needs_test(trimmed) {
                pending = true;
                // An item can follow the attribute on the same line.
                let rest = trimmed.find(")]").map_or("", |end| trimmed[end + 2..].trim());
                if !rest.is_empty() && !rest.starts_with("#[") {
                    starts = true;
                    pending = false;
                }
            }
        } else if !trimmed.is_empty() && !trimmed.starts_with("#[") && !trimmed.starts_with("#![") {
            starts = pending;
            pending = false;
        }
        if starts && skip_from.is_none() {
            skip_from = Some(depth);
        }
        let opens = line.matches('{').count() as i64;
        let closes = line.matches('}').count() as i64;
        if skip_from.is_none() {
            lines.push((index + 1, line.to_owned()));
        }
        depth += opens - closes;
        if let Some(level) = skip_from {
            let one_line = starts && opens == closes && (trimmed.ends_with(';') || trimmed.ends_with(','));
            if one_line || (closes > 0 && depth <= level) {
                skip_from = None;
            }
        }
    }
    lines
}

/// Every occurrence of `pattern` that does not continue an identifier.
fn has_token(line: &str, pattern: &str) -> bool {
    line.match_indices(pattern).any(|(at, _)| !line[..at].chars().next_back().is_some_and(is_ident))
}

/// A store opened or read directly: `…Store::open`, `open_*`, `preview_*`, `with_protected_original_policy`.
fn has_store_call(line: &str) -> bool {
    line.match_indices("Store::").any(|(at, found)| {
        let rest = &line[at + found.len()..];
        let opens = rest.strip_prefix("open").is_some_and(|after| !after.starts_with(|c: char| c.is_ascii_alphanumeric()));
        opens || rest.starts_with("preview_") || rest.starts_with("with_protected_original_policy")
    })
}

/// Production lines of `source` that make a call the UI may not make.
fn violations(source: &str) -> Vec<(usize, String)> {
    production_lines(&code_only(source)).into_iter()
        .filter(|(_, line)| has_store_call(line) || FORBIDDEN.iter().any(|pattern| has_token(line, pattern)))
        .collect()
}

/// Files that `source` includes with `#[path = "…"]`. `only_tests` keeps the ones behind a test cfg.
fn path_includes(source: &str, only_tests: bool) -> Vec<String> {
    let code = code_only(source);
    let mut found = Vec::new();
    let (mut test, mut path) = (false, None::<String>);
    for (raw, line) in source.lines().zip(code.lines()) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("#[") {
            if trimmed.starts_with("#[cfg(") && needs_test(trimmed) {
                test = true;
            }
            if let Some(name) = raw.trim().strip_prefix("#[path = \"").and_then(|rest| rest.split('"').next()) {
                path = Some(name.to_owned());
            }
            // An item can follow the attribute on the same line, as in `#[cfg(test)] mod tests;`.
            let rest = trimmed.find(']').map_or("", |end| trimmed[end + 1..].trim());
            if rest.is_empty() || rest.starts_with("#[") {
                continue;
            }
        }
        if let Some(name) = path.take() {
            if test || !only_tests {
                found.push(name);
            }
        }
        test = false;
    }
    found
}

/// The top-level window and dialog sources that ship in the editor.
fn ui_files(source: &Path) -> Vec<PathBuf> {
    let files: Vec<PathBuf> = std::fs::read_dir(source).unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
        .collect();
    let name = |path: &Path| path.file_name().unwrap().to_string_lossy().into_owned();
    // Test files and everything they include, plus files included only behind a test cfg.
    let mut test_only: BTreeSet<String> = files.iter().map(|path| name(path))
        .filter(|file| file.ends_with("_test.rs") || file.ends_with("_tests.rs"))
        .collect();
    loop {
        let before = test_only.len();
        for path in &files {
            let text = String::from_utf8_lossy(&std::fs::read(path).unwrap()).into_owned();
            let all = test_only.contains(&name(path));
            test_only.extend(path_includes(&text, !all));
        }
        if test_only.len() == before {
            break;
        }
    }
    files.into_iter()
        .filter(|path| {
            let file = name(path);
            (file.starts_with("window") || file.ends_with("_dialog.rs")) && !test_only.contains(&file)
        })
        .collect()
}

#[test]
fn r12_boundary_scan_skips_comments_literals_and_test_code_only() {
    let source = concat!(
        "fn real() {\n",
        "    let _ = WorkspaceStore::open(path);\n",
        "}\n",
        "// WorkspaceStore::open(comment)\n",
        "const TEXT: &str = \"ModelJob::spawn_x\";\n",
        "#[cfg(test)]\n",
        "mod tests {\n",
        "    fn t() { ModelJob::spawn_y(); }\n",
        "}\n",
        "fn after() {\n",
        "    #[cfg(all(test, feature = \"x\"))]\n",
        "    if true {\n",
        "        let _ = OpenAiResponses::loopback(1);\n",
        "    }\n",
        "    #[cfg(not(test))]\n",
        "    let _ = ports::openai_text(\"x\");\n",
        "    let c = '\"';\n",
        "    let _ = MacroStore::preview_manual_import(a, b);\n",
        "    let _ = WorkspaceSession::store_at(directory);\n",
        "    let _ = supports::check();\n",
        "}\n",
        "#[cfg(test)] fn one_line() { let _ = CredentialStore::open(d); }\n",
        "pub(crate) fn keep(s: &'static str) -> bool { s.is_empty() }\n",
    );
    let lines: Vec<usize> = violations(source).into_iter().map(|(line, _)| line).collect();
    assert_eq!(lines, vec![2, 16, 18]);

    let includes = concat!(
        "#[cfg(all(test, feature = \"x\"))]\n",
        "#[path = \"window_probe.rs\"]\n",
        "mod probe;\n",
        "#[cfg(test)] mod inline_tests;\n",
        "#[path = \"window_real.rs\"]\n",
        "mod real;\n",
    );
    assert_eq!(path_includes(includes, true), vec!["window_probe.rs".to_owned()]);
    assert_eq!(path_includes(includes, false), vec!["window_probe.rs".to_owned(), "window_real.rs".to_owned()]);
}

#[test]
fn r12_window_and_dialog_modules_reach_stores_models_and_engine_only_through_sessions() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let files = ui_files(&source);
    assert!(files.iter().any(|path| path.ends_with("window.rs")), "the scan must include the window shell");
    assert!(files.iter().any(|path| path.ends_with("workspace_dialog.rs")), "the scan must include the dialogs");
    let mut found = Vec::new();
    for path in &files {
        let text = String::from_utf8_lossy(&std::fs::read(path).unwrap()).into_owned();
        for (line, code) in violations(&text) {
            found.push(format!("{}:{line}: {}", path.file_name().unwrap().to_string_lossy(), code.trim()));
        }
    }
    assert!(found.is_empty(),
        "UI modules open stores, start model jobs or reach providers or the engine directly:\n{}", found.join("\n"));
}
