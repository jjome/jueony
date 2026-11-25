mod print_raster;

use jueony_editor_native::{DocumentFormat, DocumentError, Paragraph, TextPosition, open};
use print_raster::render_page_sequence;
use std::{env, fs, ops::ControlFlow, time::Instant};

fn raster(pdf: &[u8], pages: &[u32]) -> Vec<(u32, u32, Vec<u8>)> {
    let mut images = Vec::new();
    render_page_sequence(pdf, pages.iter().copied(), 192, |page| {
        images.push((page.width, page.height, page.bgrx));
        ControlFlow::Continue(())
    }).unwrap();
    images
}

fn fixture(count: u32, format: DocumentFormat) -> Vec<u8> {
    let mut editor = open();
    let mut v = editor.create_document().unwrap();
    let mut at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    for index in 1..=count {
        let label = format!("G127 BENCH PAGE {index:03} — 한글 문서\n{}", "Synthetic print content. ".repeat(12));
        let edit = editor.paste_body(v, at, at, &label).unwrap();
        v = edit.version;
        at = edit.caret;
        if index < count {
            let split = editor.insert_page_break(v, at).unwrap();
            v = split.version;
            at = split.caret;
        }
    }
    editor.encode_document(v, format).unwrap()
}

fn exercise(source: &[u8], count: u32, reverse: bool) {
    let mut editor = open();
    let version = editor.open_document(source).unwrap();
    assert_eq!(editor.page_layout(version, 0..0).unwrap().total_pages, count);
    assert!(matches!(editor.preview_pdf_pages(version, &[]), Err(DocumentError::InvalidPageRange)));
    assert!(matches!(editor.preview_pdf_pages(version, &[0, count]), Err(DocumentError::InvalidPageRange)));
    let pages = if reverse { [count - 1, 0] } else { [0, count - 1] };
    let run = |sparse| {
        let start = Instant::now();
        let pdf = if sparse {
            editor.preview_pdf_pages(version, &pages)
        } else {
            editor.pdf_bytes(version, 0..count)
        }.unwrap();
        println!("sparse={sparse} reverse={reverse} count={} prepare_us={} bytes={}",
            if sparse { 2 } else { count }, start.elapsed().as_micros(), pdf.len());
        raster(&pdf, if sparse { &[0, 1] } else { &pages })
    };
    let (first, second) = if reverse { (run(true), run(false)) } else { (run(false), run(true)) };
    assert!(first[0] != first[1]);
    assert!(first == second, "page pixels or dimensions differ");
}

fn link_check(source: &[u8]) {
    let mut core = rhwp::DocumentCore::from_bytes(source).unwrap();
    let uri = "https://example.invalid/g127-selected-page";
    core.insert_hyperlink_native(
        &rhwp::document_core::hyperlink::HyperlinkTarget::body(0, 0), 0, 3, uri,
    ).unwrap();
    let linked = core.export_hwp_with_adapter_snapshot().unwrap();
    let mut editor = open();
    let version = editor.open_document(&linked).unwrap();
    let selected = editor.preview_pdf_pages(version, &[4, 0]).unwrap();
    let omitted = editor.preview_pdf_pages(version, &[4]).unwrap();
    assert!(selected.windows(uri.len()).any(|part| part == uri.as_bytes()));
    assert!(!omitted.windows(uri.len()).any(|part| part == uri.as_bytes()));
    println!("external link survives on the selected original page only");
}

fn main() {
    let args: Vec<_> = env::args().collect();
    let path = &args[1];
    let count: u32 = args[2].parse().unwrap();
    if !std::path::Path::new(path).exists() {
        let format = if path.ends_with(".hwpx") { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
        fs::write(path, fixture(count, format)).unwrap();
    }
    let source = fs::read(path).unwrap();
    exercise(&source, count, false);
    exercise(&source, count, true);
    if count == 5 {
        link_check(&source);
    }
    assert_eq!(fs::read(path).unwrap(), source);
}
