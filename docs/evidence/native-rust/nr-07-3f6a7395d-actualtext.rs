use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str, TextStr};
use pdf_writer::types::{ActionType, AnnotationType};

fn sample(tagged: bool) -> Vec<u8> {
    let mut pdf = Pdf::new();
    let [catalog, pages, page, font, stream, link] = [1, 2, 3, 4, 5, 6].map(Ref::new);
    pdf.catalog(catalog).pages(pages);
    pdf.pages(pages).kids([page]).count(1);
    let mut item = pdf.page(page);
    item.parent(pages).media_box(Rect::new(0.0, 0.0, 595.28, 841.89));
    item.contents(stream).annotations([link]);
    item.resources().fonts().pair(Name(b"F1"), font);
    item.finish();

    let mut annotation = pdf.annotation(link);
    annotation.subtype(AnnotationType::Link).rect(Rect::new(72.0, 719.0, 100.0, 734.0));
    annotation.action().action_type(ActionType::Uri).uri(Str(b"https://example.invalid/proof"));
    annotation.finish();
    pdf.type1_font(font).base_font(Name(b"Helvetica"));

    let mut content = Content::new();
    if tagged {
        content.begin_marked_content_with_properties(Name(b"Span"))
            .properties().actual_text(TextStr("ABC"));
    }
    for (x, y, size, glyph) in [(72.0, 720.0, 12.0, b"A"), (81.0, 725.0, 5.0, b"X"), (86.0, 720.0, 12.0, b"C")] {
        content.save_state();
        content.rect(x, y - 1.0, if glyph == b"X" { 2.5 } else { 14.0 }, 15.0);
        content.clip_nonzero().end_path();
        content.begin_text().set_font(Name(b"F1"), size).next_line(x, y).show(Str(glyph)).end_text();
        content.restore_state();
    }
    if tagged {
        content.end_marked_content();
    }
    pdf.stream(stream, &content.finish());
    pdf.finish()
}

fn main() -> std::io::Result<()> {
    let directory = std::path::PathBuf::from(std::env::args_os().nth(1).expect("output directory"));
    std::fs::write(directory.join("control.pdf"), sample(false))?;
    std::fs::write(directory.join("actualtext.pdf"), sample(true))
}
