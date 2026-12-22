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

/// The documents Hangul will not take without a security answer (숨은 설명 under 문서 보안 높음):
/// their original and Jueony's resave, compared by the engine — pages, body text and the text of
/// every hidden comment. Reads the folder `resave_corpus` wrote (`JUEONY_RESAVE_OUT`).
#[test]
#[ignore = "compares hidden-comment documents in JUEONY_RESAVE_OUT"]
fn hidden_comment_documents_keep_their_comments() {
    use rhwp_wrap::{BodyParagraph, PageRange};
    let dir = PathBuf::from(std::env::var("JUEONY_RESAVE_OUT").expect("JUEONY_RESAVE_OUT"));
    let read = |document: &rhwp_wrap::Document| {
        let pages = document.layout(PageRange(0..1)).map(|layout| layout.total_pages).unwrap_or(0);
        let body: Vec<String> = document.story_paragraphs().into_iter().map(|paragraph| paragraph.text).collect();
        let mut comments = Vec::new();
        for section in 0..8 {
            for paragraph in 0..2000 {
                let place = BodyParagraph { section, paragraph };
                if document.paragraph_text(place).is_err() {
                    break;
                }
                for control in 0..64 {
                    if let Ok(story) = document.hidden_comment_story(place, control) {
                        let text = rhwp_wrap::translation_texts(&story).map(|parts| parts.concat().concat()).unwrap_or_default();
                        comments.push(format!("{section}/{paragraph}/{control}:{text}"));
                    }
                }
            }
        }
        (pages, body, comments)
    };
    let mut lines = Vec::new();
    let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.contains(".orig.") && (name.contains("comment") || name.contains("hangul-modify.")))
        .collect();
    names.sort();
    let mut differ = 0;
    for name in &names {
        let original = open_document(&std::fs::read(dir.join(name)).unwrap()).unwrap();
        let resaved = open_document(&std::fs::read(dir.join(name.replace(".orig.", ".jueony."))).unwrap()).unwrap();
        let (a, b) = (read(&original), read(&resaved));
        let same = a == b;
        differ += usize::from(!same);
        lines.push(format!("{}\t{name}\tpages {}\tparagraphs {}\thidden comments {}", if same { "SAME" } else { "DIFF" }, a.0, a.1.len(), a.2.len()));
    }
    println!("{}", lines.join("\n"));
    assert_eq!(differ, 0, "{}", lines.join("\n"));
}

/// Prints the text the engine lays out on each page of `JUEONY_PAGE_TEXT` (a document path), as
/// Hangul's `GetPageText` gives it, to set the two side by side.
#[test]
#[ignore = "prints page texts of JUEONY_PAGE_TEXT"]
fn page_texts() {
    let path = std::env::var("JUEONY_PAGE_TEXT").expect("JUEONY_PAGE_TEXT");
    let document = open_document(&std::fs::read(path).unwrap()).unwrap();
    let total = document.layout(rhwp_wrap::PageRange(0..1)).unwrap().total_pages;
    let layout = document.layout(rhwp_wrap::PageRange(0..total)).unwrap();
    for page in &layout.pages {
        let text: String = page.text.iter().map(|run| run.text.as_str()).collect::<Vec<_>>().join(" ");
        println!("PAGE p{}: [{}]", page.index + 1, text.chars().take(90).collect::<String>());
    }
}

/// Prints page and top (HWPUNIT from the page top) of every run of `JUEONY_PAGE_TEXT` that holds
/// `JUEONY_PAGE_FIND`.
#[test]
#[ignore = "prints run places of JUEONY_PAGE_TEXT"]
fn run_places() {
    let path = std::env::var("JUEONY_PAGE_TEXT").expect("JUEONY_PAGE_TEXT");
    let find = std::env::var("JUEONY_PAGE_FIND").expect("JUEONY_PAGE_FIND");
    let document = open_document(&std::fs::read(path).unwrap()).unwrap();
    let total = document.layout(rhwp_wrap::PageRange(0..1)).unwrap().total_pages;
    let layout = document.layout(rhwp_wrap::PageRange(0..total)).unwrap();
    for page in &layout.pages {
        for run in page.text.iter().filter(|run| run.text.contains(find.as_str())) {
            println!("RUN p{} y {:.0} h {:.0} {}", page.index + 1, (run.bounds.y - page.size.y) * 7200.0 / 96.0, run.bounds.height * 7200.0 / 96.0, run.text);
        }
    }
}

/// Compatible-layout documents paginate as Hangul 2024 does (12-22, the page count Hangul gives
/// each as it opens it): objects running past the page bottom, a 자리 차지 object and its line
/// going on together, a MS Word float table reaching into the bottom margin, and a 훈민정음 line
/// whose big blank does not make it taller; and rare letters of 함초롬바탕 at Hangul's widths.
#[test]
fn compatible_documents_paginate_as_hangul() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    for (name, hangul_pages) in [
        ("hangul-compatible-layout-objects-hangul.hwpx", 9),
        ("hangul-compatible-layout-objects-hunmin.hwpx", 8),
        ("hangul-compatible-layout-object-page-end-word.hwpx", 23),
        ("hangul-compatible-layout-object-page-end-hangul.hwpx", 27),
        ("hangul-compatible-layout-table-anchor-word.hwpx", 29),
        ("hangul-compatible-layout-table-anchor-word-held.hwp", 29),
        ("hangul-compatible-layout-hunmin-hunmin.hwpx", 2),
        // Letters 함초롬바탕 lacks, as wide as Hangul lays them out.
        ("../../../../apps/editor-native/tests/fixtures/char-convert-source.hwpx", 19),
    ] {
        let document = open_document(&std::fs::read(fixtures.join(name)).unwrap()).unwrap();
        let pages = document.layout(rhwp_wrap::PageRange(0..1)).unwrap().total_pages;
        assert_eq!(pages, hangul_pages, "{name}");
    }
}
