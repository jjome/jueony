//! Writes every Hangul-made fixture as Jueony saves it, unedited, in its own format, beside a
//! copy of the original, so Hangul can open both and compare them (pages and text). Run on demand:
//!
//! `JUEONY_RESAVE_OUT=<folder> cargo test -p rhwp-wrap --test resave_corpus -- --ignored`

use std::path::{Path, PathBuf};

use rhwp_wrap::{open_document, DocumentFormat};

fn documents(root: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(root) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            documents(&path, found);
        } else if matches!(path.extension().and_then(|ext| ext.to_str()), Some("hwp" | "hwpx")) {
            found.push(path);
        }
    }
}

fn hangul_made(path: &Path, bytes: &[u8]) -> bool {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("hwp") => !bytes.windows(b"JueonyWriteProtection".len()).any(|part| part == b"JueonyWriteProtection"),
        Some("hwpx") => String::from_utf8_lossy(bytes).contains("Hancom"),
        _ => false,
    }
}

#[test]
#[ignore = "writes a corpus for Hangul to compare; set JUEONY_RESAVE_OUT"]
fn resave_corpus() {
    let out = PathBuf::from(std::env::var("JUEONY_RESAVE_OUT").expect("JUEONY_RESAVE_OUT"));
    std::fs::create_dir_all(&out).unwrap();
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut paths = Vec::new();
    for folder in ["apps/editor-native/tests/fixtures", "engine/rhwp-wrap/tests/fixtures"] {
        documents(&repository.join(folder), &mut paths);
    }
    paths.sort();
    let (mut written, mut refused) = (0, Vec::new());
    for path in &paths {
        let Ok(bytes) = std::fs::read(path) else { continue };
        if !hangul_made(path, &bytes) {
            continue;
        }
        let ext = path.extension().and_then(|ext| ext.to_str()).unwrap_or_default();
        let format = if ext == "hwpx" { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
        let stem = path.strip_prefix(&repository).unwrap_or(path).to_string_lossy().replace(['\\', '/'], "__");
        let saved = std::panic::catch_unwind(|| open_document(&bytes).ok().and_then(|document| document.encode(format).ok()));
        match saved {
            Ok(Some(saved)) => {
                std::fs::write(out.join(format!("{stem}.orig.{ext}")), &bytes).unwrap();
                std::fs::write(out.join(format!("{stem}.jueony.{ext}")), saved).unwrap();
                written += 1;
            }
            Ok(None) => refused.push(format!("refused\t{stem}")),
            Err(_) => refused.push(format!("PANIC\t{stem}")),
        }
    }
    std::fs::write(out.join("_refused.txt"), refused.join("\n")).unwrap();
    println!("written {written}, refused {}", refused.len());
}

/// The page count the engine lays each Hangul-made fixture out in, to set beside the count
/// Hangul gives the same file (`hresave.ps1`'s pages_orig). Writes `<name>\t<pages>` lines.
#[test]
#[ignore = "writes engine page counts; set JUEONY_PAGE_COUNTS"]
fn page_counts() {
    let out = PathBuf::from(std::env::var("JUEONY_PAGE_COUNTS").expect("JUEONY_PAGE_COUNTS"));
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut paths = Vec::new();
    for folder in ["apps/editor-native/tests/fixtures", "engine/rhwp-wrap/tests/fixtures"] {
        documents(&repository.join(folder), &mut paths);
    }
    paths.sort();
    let mut lines = Vec::new();
    for path in &paths {
        let Ok(bytes) = std::fs::read(path) else { continue };
        if !hangul_made(path, &bytes) {
            continue;
        }
        let ext = path.extension().and_then(|ext| ext.to_str()).unwrap_or_default();
        let stem = path.strip_prefix(&repository).unwrap_or(path).to_string_lossy().replace(['\\', '/'], "__");
        let pages = std::panic::catch_unwind(|| {
            open_document(&bytes).ok().and_then(|document| document.layout(rhwp_wrap::PageRange(0..1)).ok().map(|layout| layout.total_pages))
        });
        lines.push(match pages {
            Ok(Some(pages)) => format!("{stem}.orig.{ext}\t{pages}"),
            Ok(None) => format!("{stem}.orig.{ext}\t-"),
            Err(_) => format!("{stem}.orig.{ext}\tPANIC"),
        });
    }
    std::fs::write(&out, lines.join("\n")).unwrap();
    println!("documents {}", lines.len());
}
