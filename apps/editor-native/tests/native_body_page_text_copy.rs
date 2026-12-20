use jueony_editor_native::{DocumentError, DocumentFormat, Paragraph, TextPosition, open};
use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};

fn fixture(text: &str, breaks: &[usize]) -> rhwp_wrap::Document {
    let mut document = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let first = BodyParagraph { section: 0, paragraph: 0 };
    document.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: first, bytes: 0..0 }, replacement: text,
    }).unwrap();
    for (paragraph, &byte) in breaks.iter().enumerate() {
        document.insert_page_break(rhwp_wrap::TextPosition {
            paragraph: BodyParagraph { paragraph, ..first }, byte,
        }).unwrap();
    }
    document
}

#[test]
fn copies_one_proven_page_as_text_with_bound_revisions_and_one_undo() {
    let source_fixture = fixture("앞쪽복사 본문끝쪽", &["앞쪽".len(), "복사 본문".len()]);
    let target_fixture = fixture("왼쪽오른쪽", &[]);
    let mut editor = open();
    let scratch = tempfile::tempdir().unwrap();
    let first = Paragraph { section: 0, index: 0 };
    let source_paragraph = Paragraph { section: 0, index: 1 };
    let at = TextPosition { paragraph: first, byte: "왼쪽".len() };
    for (wire, format, extension) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
    ] {
        let source = editor.open_document(&source_fixture.encode(wire).unwrap()).unwrap();
        let target = editor.open_document(&target_fixture.encode(wire).unwrap()).unwrap();
        let original = editor.encode_document(source, format).unwrap();
        let before = editor.encode_document(target, format).unwrap();
        let paper = editor.section_page_setup(target, 0).unwrap();

        assert!(matches!(editor.preview_body_page_text_copy(source, 0, target, at), Err(DocumentError::Unsupported)));
        assert!(matches!(editor.preview_body_page_text_copy(source, 1, target, TextPosition { byte: 1, ..at }), Err(DocumentError::InvalidRange)));
        assert!(matches!(editor.preview_body_page_text_copy(source, 1, source, TextPosition {
            paragraph: source_paragraph, byte: 0,
        }), Err(DocumentError::InvalidRange)));
        let complex = editor.open_document(&original).unwrap();
        let complex = editor.set_section_solid_background(complex, 0, Some([20, 60, 90])).unwrap();
        assert!(matches!(editor.preview_body_page_text_copy(complex, 1, target, at), Err(DocumentError::Unsupported)));

        let stale = editor.preview_body_page_text_copy(source, 1, target, at).unwrap();
        let changed = editor.paste_body(target, at, at, "!").unwrap().version;
        let changed_bytes = editor.encode_document(changed, format).unwrap();
        assert_eq!(editor.paste_body_page_text(stale), Err(DocumentError::StaleVersion));
        assert_eq!(editor.encode_document(changed, format).unwrap(), changed_bytes);
        let target = editor.undo(changed).unwrap();
        assert_eq!(editor.encode_document(target, format).unwrap(), before);

        let stale = editor.preview_body_page_text_copy(source, 1, target, at).unwrap();
        let source_edit = TextPosition { paragraph: first, byte: 0 };
        let changed = editor.paste_body(source, source_edit, source_edit, "!").unwrap().version;
        assert_eq!(editor.paste_body_page_text(stale), Err(DocumentError::StaleVersion));
        assert_eq!(editor.encode_document(target, format).unwrap(), before);
        let source = editor.undo(changed).unwrap();
        assert_eq!(editor.encode_document(source, format).unwrap(), original);

        let approval = editor.preview_body_page_text_copy(source, 1, target, at).unwrap();
        assert_eq!((approval.page(), approval.text(), approval.destination()), (1, "복사 본문", (target, at)));
        let result = editor.paste_body_page_text(approval).unwrap();
        assert_eq!(result.version.revision, target.revision + 1);
        assert_eq!(result.caret, TextPosition { byte: at.byte + "복사 본문".len(), ..at });
        let path = scratch.path().join(format!("copied.{extension}"));
        editor.save_new_file(result.version, path.clone()).unwrap();
        let reopened = editor.open_file(path).unwrap();
        assert_eq!(editor.paragraph(reopened, first).unwrap(), "왼쪽복사 본문오른쪽");
        assert_eq!(editor.section_page_setup(reopened, 0).unwrap(), paper);
        assert_eq!(editor.page_layout(reopened, 0..1).unwrap().total_pages, 1);
        assert_eq!(editor.encode_document(source, format).unwrap(), original);
        let restored = editor.undo(result.version).unwrap();
        assert_eq!(editor.encode_document(restored, format).unwrap(), before);
        assert_eq!(editor.undo(restored), Err(DocumentError::HistoryUnavailable));

        let mut foreign = open();
        assert_eq!(foreign.paste_body_page_text(editor.preview_body_page_text_copy(source, 1, restored, at).unwrap()), Err(DocumentError::StaleVersion));

        let other_page = TextPosition { paragraph: first, byte: 0 };
        let approval = editor.preview_body_page_text_copy(source, 1, source, other_page).unwrap();
        let pasted = editor.paste_body_page_text(approval).unwrap().version;
        assert_eq!(editor.paragraph(pasted, first).unwrap(), "복사 본문앞쪽");
        assert_eq!(editor.paragraph(pasted, source_paragraph).unwrap(), "복사 본문");
        let restored = editor.undo(pasted).unwrap();
        assert_eq!(editor.encode_document(restored, format).unwrap(), original);
    }
}

#[test]
fn different_paper_page_text_keeps_the_destination_paper_and_page_boundaries() {
    use jueony_editor_native::{PageLength, PageOrientation};

    let source_fixture = fixture("원본앞옮길 텍스트원본뒤", &["원본앞".len(), "옮길 텍스트".len()]);
    let target_fixture = fixture("대상앞왼쪽오른쪽대상뒤", &["대상앞".len(), "왼쪽오른쪽".len()]);
    let mut editor = open();
    let target_paragraph = Paragraph { section: 0, index: 1 };
    let at = TextPosition { paragraph: target_paragraph, byte: "왼쪽".len() };
    let color = Some([217, 228, 239]);

    let formats = [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
    ];
    for (source_index, target_index) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        let scratch = tempfile::tempdir().unwrap();
        let (source_wire, source_format, source_ext) = formats[source_index];
        let (target_wire, target_format, target_ext) = formats[target_index];
        let source_path = scratch.path().join(format!("paper-source.{source_ext}"));
        let target_path = scratch.path().join(format!("paper-target.{target_ext}"));
        let output_path = scratch.path().join(format!("paper-output.{target_ext}"));

        let source_bytes = source_fixture.encode(source_wire).unwrap();
        std::fs::write(&source_path, &source_bytes).unwrap();
        let source = editor.open_file(source_path.clone()).unwrap();
        let source_before = editor.page_layout(source, 0..3).unwrap();
        let source_paper = editor.section_page_setup(source, 0).unwrap();

        let draft = editor.open_document(&target_fixture.encode(target_wire).unwrap()).unwrap();
        let mut target_paper = source_paper;
        target_paper.paper_height = PageLength(source_paper.paper_height.0 + 8000);
        target_paper.orientation = PageOrientation::Landscape;
        target_paper.margins.left = PageLength(source_paper.margins.left.0 + 1600);
        let draft = editor.set_section_page_setup(draft, 0, target_paper).unwrap();
        let draft = editor.set_section_solid_background(draft, 0, color).unwrap();
        editor.save_new_file(draft, target_path.clone()).unwrap();
        let target_bytes = std::fs::read(&target_path).unwrap();
        let target = editor.open_file(target_path.clone()).unwrap();
        let target_before = editor.page_layout(target, 0..3).unwrap();
        let undo_bytes = editor.encode_document(target, target_format).unwrap();
        let source_undo_bytes = editor.encode_document(source, source_format).unwrap();
        assert_eq!(editor.section_page_setup(target, 0), Ok(target_paper));
        assert_ne!(source_before.pages[1].size, target_before.pages[1].size);
        assert_eq!(editor.caret_rect(target, at).unwrap().page_index, 1);

        let protected = editor.open_document(&target_bytes).unwrap();
        let protected = editor.add_body_bookmark(protected, at, "대상 보호 앵커").unwrap().version;
        let protected_before = editor.encode_document(protected, target_format).unwrap();
        // Text goes in beside a bookmark, which stays (12-20).
        let beside = editor.preview_body_page_text_copy(source, 1, protected, at).unwrap();
        let beside = editor.paste_body_page_text(beside).unwrap().version;
        assert_eq!(editor.paragraph(beside, target_paragraph).unwrap(), "왼쪽옮길 텍스트오른쪽");
        let marks = editor.body_bookmarks(beside).unwrap();
        assert_eq!(marks.iter().map(|mark| mark.name.as_str()).collect::<Vec<_>>(), ["대상 보호 앵커"]);
        let undone = editor.undo(beside).unwrap();
        assert_eq!(editor.encode_document(undone, target_format).unwrap(), protected_before);

        let approved = editor.preview_body_page_text_copy(source, 1, target, at).unwrap();
        let pasted = editor.paste_body_page_text(approved).unwrap();
        assert_eq!(pasted.version.revision, target.revision + 1);
        assert_eq!(pasted.caret, TextPosition { byte: at.byte + "옮길 텍스트".len(), ..at });
        assert_eq!(editor.caret_rect(pasted.version, pasted.caret).unwrap().page_index, 1);
        editor.save_new_file(pasted.version, output_path.clone()).unwrap();
        let reopened = editor.open_file(output_path.clone()).unwrap();
        assert_eq!(editor.paragraph(reopened, target_paragraph).unwrap(), "왼쪽옮길 텍스트오른쪽");
        assert_eq!(editor.section_page_setup(reopened, 0), Ok(target_paper));
        assert_eq!(editor.section_solid_background(reopened, 0), Ok(color));
        assert_eq!(editor.caret_rect(reopened, pasted.caret).unwrap().page_index, 1);
        let after = editor.page_layout(reopened, 0..3).unwrap();
        assert_eq!(after.total_pages, 3);
        assert_eq!(after.pages[0], target_before.pages[0]);
        assert_eq!(after.pages[1].size, target_before.pages[1].size);
        assert_eq!(after.pages[1].solid_background, target_before.pages[1].solid_background);
        assert_eq!(after.pages[2], target_before.pages[2]);

        let restored = editor.undo(pasted.version).unwrap();
        assert_eq!(editor.encode_document(restored, target_format).unwrap(), undo_bytes);
        assert_eq!(editor.undo(restored), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(restored).unwrap();
        assert_eq!(editor.page_layout(redone, 0..3).unwrap(), after);
        assert_eq!(editor.encode_document(redone, target_format).unwrap(), std::fs::read(output_path).unwrap());
        println!("{source_format:?} -> {target_format:?}: target paper, reopen, Undo and Redo matched");
        assert_eq!(editor.page_layout(source, 0..3).unwrap(), source_before);
        assert_eq!(editor.encode_document(source, source_format).unwrap(), source_undo_bytes);
        assert_eq!(std::fs::read(source_path).unwrap(), source_bytes);
        assert_eq!(std::fs::read(target_path).unwrap(), target_bytes);
    }
}

#[test]
fn same_document_page_selection_preserves_weight_and_rejects_unrepresented_format() {
    use jueony_editor_native::{CharacterFormat, FontSlant, FontWeight, FormatBodyText, ParagraphAlignment, TextRange};

    let source_text = "제외보통굵게끝";
    let page_fixture = fixture(&format!("이전{source_text}왼쪽오른쪽"), &["이전".len(), source_text.len()]);
    let mut editor = open();
    let scratch = tempfile::tempdir().unwrap();
    let source = Paragraph { section: 0, index: 1 };
    let target = Paragraph { section: 0, index: 2 };
    let at = TextPosition { paragraph: target, byte: "왼쪽".len() };
    let selection = "제외".len().."제외보통굵게".len();
    for (wire, format, extension) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
    ] {
        let plain = editor.open_document(&page_fixture.encode(wire).unwrap()).unwrap();
        let changed = editor.set_body_character_format(FormatBodyText {
            version: plain,
            range: TextRange { paragraph: source, bytes: "제외보통".len().."제외보통굵게".len() },
            format: CharacterFormat { weight: Some(FontWeight::Bold), slant: None },
        }).unwrap();
        let version = editor.open_document(&editor.encode_document(changed, format).unwrap()).unwrap();
        let original = editor.encode_document(version, format).unwrap();
        let before = editor.page_layout(version, 0..3).unwrap();
        let style = editor.paragraph_style(version, target).unwrap();
        let paper = editor.section_page_setup(version, 0).unwrap();

        assert!(matches!(editor.preview_body_page_weight_copy(version, 1, 1..selection.end, at), Err(DocumentError::InvalidRange)));
        let different = editor.open_document(&original).unwrap();
        let different = editor.set_paragraph_alignment(different, target, ParagraphAlignment::Right).unwrap();
        let stable = editor.encode_document(different, format).unwrap();
        assert!(matches!(editor.preview_body_page_weight_copy(different, 1, selection.clone(), at), Err(DocumentError::Unsupported)));
        assert_eq!(editor.encode_document(different, format).unwrap(), stable);
        let slanted = editor.open_document(&original).unwrap();
        let slanted = editor.set_body_character_format(FormatBodyText {
            version: slanted,
            range: TextRange { paragraph: target, bytes: 0.."왼쪽".len() },
            format: CharacterFormat { weight: None, slant: Some(FontSlant::Italic) },
        }).unwrap();
        let stable = editor.encode_document(slanted, format).unwrap();
        assert!(matches!(editor.preview_body_page_weight_copy(slanted, 1, selection.clone(), at), Err(DocumentError::Unsupported)));
        assert_eq!(editor.encode_document(slanted, format).unwrap(), stable);

        let stale_doc = editor.open_document(&original).unwrap();
        let stale = editor.preview_body_page_weight_copy(stale_doc, 1, selection.clone(), at).unwrap();
        let changed = editor.paste_body(stale_doc, at, at, "!").unwrap().version;
        let stable = editor.encode_document(changed, format).unwrap();
        assert_eq!(editor.paste_body_page_weight(stale), Err(DocumentError::StaleVersion));
        assert_eq!(editor.encode_document(changed, format).unwrap(), stable);

        let approved = editor.preview_body_page_weight_copy(version, 1, selection.clone(), at).unwrap();
        assert_eq!(approved.text(), "보통굵게");
        let pasted = editor.paste_body_page_weight(approved).unwrap();
        assert_eq!(pasted.version.revision, version.revision + 1);
        assert_eq!(pasted.caret, TextPosition { byte: "왼쪽보통굵게".len(), ..at });
        let path = scratch.path().join(format!("weight.{extension}"));
        editor.save_new_file(pasted.version, path.clone()).unwrap();
        let reopened = editor.open_file(path).unwrap();
        assert_eq!(editor.paragraph(reopened, target).unwrap(), "왼쪽보통굵게오른쪽");
        for (prefix, weight) in [
            ("", FontWeight::Regular), ("왼쪽", FontWeight::Regular),
            ("왼쪽보통", FontWeight::Bold), ("왼쪽보통굵게", FontWeight::Regular),
        ] {
            let format = editor.body_character_format_at(reopened, TextPosition { byte: prefix.len(), ..at }).unwrap();
            assert_eq!(format.weight, weight);
            assert_eq!(format.slant, FontSlant::Upright);
        }
        assert_eq!(editor.paragraph_style(reopened, target), Ok(style));
        assert_eq!(editor.section_page_setup(reopened, 0), Ok(paper));
        let after = editor.page_layout(reopened, 0..3).unwrap();
        assert_eq!(after.total_pages, 3);
        assert_eq!(&after.pages[..2], &before.pages[..2]);
        let restored = editor.undo(pasted.version).unwrap();
        assert_eq!(editor.encode_document(restored, format).unwrap(), original);
        assert_eq!(editor.undo(restored), Err(DocumentError::HistoryUnavailable));
    }
}

#[cfg(windows)]
#[test]
fn picture_page_copy_is_rejected_and_original_png_reopens_exactly() {
    let first = BodyParagraph { section: 0, paragraph: 1 };
    let mut png_bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png_bytes, 2, 1);
        encoder.set_color(png::ColorType::Rgb);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[8, 64, 255, 7, 12, 184]).unwrap();
        writer.finish().unwrap();
    }
    let mut input = fixture("앞쪽그림본문뒤쪽", &["앞쪽".len(), "그림본문".len()]);
    let size = (rhwp_wrap::PageLength(1800), rhwp_wrap::PageLength(1200));
    let address = input.insert_inline_png(
        rhwp_wrap::TextPosition { paragraph: first, byte: "그림본문".len() },
        size.0, size.1, &png_bytes,
    ).unwrap();
    let picture = input.body_png_picture(address).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    for (wire, format, ext) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
    ] {
        let original = input.encode(wire).unwrap();
        let path = scratch.path().join(format!("png-page.{ext}"));
        std::fs::write(&path, &original).unwrap();
        let source = editor.open_file(path.clone()).unwrap();
        let target = editor.open_document(&fixture("별도 대상", &[]).encode(wire).unwrap()).unwrap();
        let target_before = editor.encode_document(target, format).unwrap();
        let before = editor.encode_document(source, format).unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        assert!(matches!(editor.preview_body_page_text_copy(source, 1, target, at), Err(DocumentError::Unsupported)));
        assert!(matches!(editor.preview_body_page_text_copy(source, 1, source, at), Err(DocumentError::Unsupported)));
        assert!(matches!(editor.preview_body_page_weight_copy(source, 1, 0.."그림".len(), at), Err(DocumentError::Unsupported)));
        assert_eq!(editor.encode_document(target, format).unwrap(), target_before);
        assert_eq!(editor.encode_document(source, format).unwrap(), before);
        assert_eq!(editor.undo(source), Err(DocumentError::HistoryUnavailable));
        assert_eq!(editor.undo(target), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(&path).unwrap(), original);

        let reopened = rhwp_wrap::open_document(&before).unwrap();
        assert_eq!(reopened.pictures_in_paragraph(first).unwrap(), [address]);
        assert_eq!(reopened.body_png_picture(address).unwrap(), picture);
        let layout = reopened.layout(rhwp_wrap::PageRange(0..3)).unwrap();
        assert_eq!(layout.total_pages, 3);
        assert!(layout.pages[0].pictures.is_empty() && layout.pages[2].pictures.is_empty());
        assert_eq!(layout.pages[1].pictures[0].address, address);
        let owner = editor.page_layout(source, 1..2).unwrap().pages[0].pictures[0].owner.unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 2 }, byte: 0 };
        assert_eq!(editor.duplicate_inline_png(source, 0, owner, at), Err(DocumentError::Unsupported));
        let copied = editor.duplicate_inline_png(source, 1, owner, at).unwrap();
        assert_eq!(copied.revision, source.revision + 1);
        let out = scratch.path().join(format!("png-duplicate.{ext}"));
        editor.save_new_file(copied, out.clone()).unwrap();
        let reopened = rhwp_wrap::open_document(&std::fs::read(out).unwrap()).unwrap();
        assert_eq!(reopened.body_png_picture(address).unwrap(), picture);
        let destination = BodyParagraph { section: 0, paragraph: 2 };
        let addresses = reopened.pictures_in_paragraph(destination).unwrap();
        assert_eq!(addresses.len(), 1);
        let duplicate = addresses[0];
        assert_eq!(reopened.body_png_picture(duplicate).unwrap(), picture);
        assert_eq!(reopened.body_picture_anchor(duplicate).unwrap().byte, 0);
        assert_eq!(reopened.layout(rhwp_wrap::PageRange(0..3)).unwrap().total_pages, 3);
        let restored = editor.undo(copied).unwrap();
        assert_eq!(editor.encode_document(restored, format).unwrap(), before);
        assert_eq!(editor.undo(restored), Err(DocumentError::HistoryUnavailable));

        assert!(matches!(editor.preview_png_body_page_append(restored, 1, owner, at), Err(DocumentError::InvalidRange)));
        let at = TextPosition { byte: "뒤쪽".len(), ..at };
        let complex = editor.open_document(&before).unwrap();
        let complex = editor.insert_table(complex, TextPosition { byte: 0, ..at }, 1, 1).unwrap();
        let protected = editor.encode_document(complex, format).unwrap();
        assert!(matches!(editor.preview_png_body_page_append(complex, 1, owner, at), Err(DocumentError::Unsupported)));
        assert_eq!(editor.encode_document(complex, format).unwrap(), protected);
        let approval = editor.preview_png_body_page_append(restored, 1, owner, at).unwrap();
        let foreign = editor.preview_png_body_page_append(restored, 1, owner, at).unwrap();
        assert_eq!(open().append_png_body_page(foreign), Err(DocumentError::StaleVersion));
        let pasted = editor.append_png_body_page(approval).unwrap();
        assert_eq!(pasted.version.revision, restored.revision + 1);
        assert_eq!(pasted.caret, TextPosition { paragraph: Paragraph { section: 0, index: 3 }, byte: "그림본문".len() });
        let output = scratch.path().join(format!("whole-png-page.{ext}"));
        editor.save_new_file(pasted.version, output.clone()).unwrap();
        let reopened = rhwp_wrap::open_document(&std::fs::read(output).unwrap()).unwrap();
        let appended = BodyParagraph { section: 0, paragraph: 3 };
        let new_owner = reopened.pictures_in_paragraph(appended).unwrap()[0];
        assert_eq!(reopened.paragraph_text(appended).unwrap(), "그림본문");
        assert_eq!(reopened.body_picture_anchor(new_owner).unwrap().byte, "그림본문".len());
        assert_eq!(reopened.body_png_picture(new_owner).unwrap(), picture);
        assert_eq!(reopened.body_png_picture(address).unwrap(), picture);
        let pages = reopened.layout(rhwp_wrap::PageRange(0..4)).unwrap();
        assert_eq!(pages.total_pages, 4);
        assert_eq!(pages.pages[..3], layout.pages);
        let undone = editor.undo(pasted.version).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), before);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));

        let target_input = scratch.path().join(format!("destination-original.{ext}"));
        let mut target_fixture = fixture("별도앞별도중별도끝", &["별도앞".len(), "별도중".len()]);
        target_fixture.insert_inline_png(
            rhwp_wrap::TextPosition { paragraph: first, byte: "별도중".len() },
            rhwp_wrap::PageLength(1600), rhwp_wrap::PageLength(1000), &png_bytes,
        ).unwrap();
        let target_file = target_fixture.encode(wire).unwrap();
        std::fs::write(&target_input, &target_file).unwrap();
        let destination = editor.open_file(target_input.clone()).unwrap();
        let target_before = editor.encode_document(destination, format).unwrap();
        let target_layout = editor.page_layout(destination, 0..3).unwrap();
        let at = TextPosition { byte: "별도끝".len(), ..at };
        let wrong_wire = if ext == "hwp" { rhwp_wrap::DocumentFormat::Hwpx } else { rhwp_wrap::DocumentFormat::Hwp };
        let wrong_format = editor.open_document(&target_fixture.encode(wrong_wire).unwrap()).unwrap();
        assert!(matches!(editor.preview_png_body_page_transfer(undone, 1, owner, wrong_format, at), Err(DocumentError::Unsupported)));
        let alternate = editor.open_document(&fixture("별도앞별도중별도끝", &["별도앞".len(), "별도중".len()]).encode(wire).unwrap()).unwrap();
        let mut paper = editor.section_page_setup(alternate, 0).unwrap();
        paper.paper_height.0 += 1000;
        let alternate = editor.set_section_page_setup(alternate, 0, paper).unwrap();
        assert!(matches!(editor.preview_png_body_page_transfer(undone, 1, owner, alternate, at), Err(DocumentError::Unsupported)));
        let approval = editor.preview_png_body_page_transfer(undone, 1, owner, destination, at).unwrap();
        let invalid = editor.preview_png_body_page_transfer(undone, 1, owner, destination, at).unwrap();
        assert_eq!(open().append_png_body_page_transfer(invalid), Err(DocumentError::StaleVersion));
        let applied = editor.append_png_body_page_transfer(approval).unwrap();
        assert_eq!(applied.version.revision, destination.revision + 1);
        assert_eq!(editor.encode_document(undone, format).unwrap(), before);
        let output = scratch.path().join(format!("transferred.{ext}"));
        editor.save_new_file(applied.version, output.clone()).unwrap();
        let reopened = rhwp_wrap::open_document(&std::fs::read(output).unwrap()).unwrap();
        let transferred = BodyParagraph { section: 0, paragraph: 3 };
        let picture_owner = reopened.pictures_in_paragraph(transferred).unwrap()[0];
        assert_eq!(reopened.body_png_picture(picture_owner).unwrap(), picture);
        assert_eq!(reopened.body_picture_anchor(picture_owner).unwrap().byte, "그림본문".len());
        assert_eq!(reopened.paragraph_text(transferred).unwrap(), "그림본문");
        assert_eq!(reopened.body_png_picture(reopened.pictures_in_paragraph(first).unwrap()[0]).unwrap().width, rhwp_wrap::PageLength(1600));
        let after = editor.page_layout(applied.version, 0..4).unwrap();
        assert_eq!(after.total_pages, 4);
        assert_eq!(after.pages[..3], target_layout.pages);
        let restored = editor.undo(applied.version).unwrap();
        assert_eq!(editor.encode_document(restored, format).unwrap(), target_before);
        assert_eq!(editor.undo(restored), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(target_input).unwrap(), target_file);
        assert_eq!(std::fs::read(&path).unwrap(), original);

        let stale = editor.preview_png_body_page_transfer(undone, 1, owner, restored, at).unwrap();
        let changed = editor.paste_body(restored, at, at, "!").unwrap().version;
        assert_eq!(editor.append_png_body_page_transfer(stale), Err(DocumentError::StaleVersion));
        assert_eq!(editor.page_layout(changed, 0..3).unwrap().total_pages, 3);
        let fresh = editor.undo(changed).unwrap();
        let stale = editor.preview_png_body_page_transfer(undone, 1, owner, fresh, at).unwrap();
        let front = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        editor.paste_body(undone, front, front, "!").unwrap();
        assert_eq!(editor.append_png_body_page_transfer(stale), Err(DocumentError::StaleVersion));
        assert_eq!(editor.encode_document(fresh, format).unwrap(), target_before);
    }
}

#[cfg(windows)]
fn with_hwpx_first_body_line(bytes: &[u8]) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    let mut source = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..source.len() {
        let mut entry = source.by_index(i).unwrap();
        let options = zip::write::SimpleFileOptions::default().compression_method(entry.compression());
        output.start_file(entry.name(), options).unwrap();
        if entry.name() == "Contents/section0.xml" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let start = xml.find("<hp:p id=\"1\"").unwrap();
            let end = start + xml[start..].find("</hp:p>").unwrap();
            xml.insert_str(end, concat!(
                "<hp:linesegarray><hp:lineseg textpos=\"0\" vertpos=\"0\" vertsize=\"2400\" ",
                "textheight=\"2400\" baseline=\"2040\" spacing=\"600\" horzpos=\"0\" ",
                "horzsize=\"42520\" flags=\"393216\"/></hp:linesegarray>",
            ));
            output.write_all(xml.as_bytes()).unwrap();
        } else {
            std::io::copy(&mut entry, &mut output).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

#[cfg(windows)]
#[test]
fn two_paragraph_png_page_composition_probe() {
    use jueony_editor_native::PageLength;
    let mut png_bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png_bytes, 2, 1);
        encoder.set_color(png::ColorType::Rgb);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[8, 64, 255, 7, 12, 184]).unwrap();
        writer.finish().unwrap();
    }
    let mut editor = open();
    let pos = |index, text: &str| TextPosition { paragraph: Paragraph { section: 0, index }, byte: text.len() };
    let assembled = fixture("앞쪽첫문단둘째문단뒤쪽", &["앞쪽".len(), "첫문단둘째문단".len()]);
    for (wire, format) in [(rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx)]
    {
        let opened = editor.open_document(&assembled.encode(wire).unwrap()).unwrap();
        let opened = editor.split_paragraph(opened, pos(1, "첫문단")).unwrap().version;
        let opened = editor.insert_inline_png(opened, pos(1, "첫문단"), PageLength(1800), PageLength(2400), &png_bytes).unwrap();
        let source = editor.open_document(&editor.encode_document(opened, format).unwrap()).unwrap();
        let before = editor.encode_document(source, format).unwrap();
        let old = editor.page_layout(source, 0..3).unwrap();
        assert_eq!(old.total_pages, 3);
        let picture = &old.pages[1].pictures[0];
        let owner = picture.owner.unwrap();
        assert!(matches!(editor.preview_png_body_page_append(source, 1, owner, pos(3, "뒤쪽")), Err(DocumentError::Unsupported)));
        assert_eq!(editor.encode_document(source, format).unwrap(), before);
        assert_eq!(editor.undo(source), Err(DocumentError::HistoryUnavailable));

        let target_seed = fixture("대상앞대상중대상뒤", &["대상앞".len(), "대상중".len()]);
        let mut target = open();
        let destination = target.open_document(&target_seed.encode(wire).unwrap()).unwrap();
        let at = pos(2, "대상뒤");
        let before_target = target.encode_document(destination, format).unwrap();
        let approval = target.preview_png_body_page_transfer_from(&editor, source, 1, owner, destination, at);
        if format == DocumentFormat::Hwp {
            assert!(matches!(approval, Err(DocumentError::Unsupported)));
        } else {
            let approval = approval.unwrap();
            let old_target = target.page_layout(destination, 0..3).unwrap();
            let changed = target.append_png_body_page_transfer_from(&editor, approval).unwrap();
            assert_eq!(changed.version.revision, destination.revision + 1);
            assert_eq!(changed.caret, pos(4, "둘째문단"));
            let persisted = target.encode_document(changed.version, format).unwrap();
            let reopened = target.open_document(&persisted).unwrap();
            let live = target.page_layout(changed.version, 0..4).unwrap();
            assert_eq!(target.page_layout(reopened, 0..4).unwrap(), live);
            assert_eq!(live.pages[..3], old_target.pages);
            let mut expected = old.pages[1].clone();
            expected.index = 3;
            expected.pictures[0].owner = live.pages[3].pictures[0].owner;
            assert_eq!(live.pages[3], expected);
            let restored = target.undo(changed.version).unwrap();
            assert_eq!(target.encode_document(restored, format).unwrap(), before_target);
            assert_eq!(target.undo(restored), Err(DocumentError::HistoryUnavailable));
            assert_eq!(editor.encode_document(source, format).unwrap(), before);
            let incompatible = target.open_document(&before_target).unwrap();
            let mut paper = target.section_page_setup(incompatible, 0).unwrap();
            paper.paper_width.0 += 100;
            let incompatible = target.set_section_page_setup(incompatible, 0, paper).unwrap();
            assert!(matches!(target.preview_png_body_page_transfer_from(
                &editor, source, 1, owner, incompatible, at,
            ), Err(DocumentError::Unsupported)));

            let stale = target.preview_png_body_page_transfer_from(&editor, source, 1, owner, restored, at).unwrap();
            let revised = target.paste_body(restored, at, at, "!").unwrap().version;
            assert_eq!(target.append_png_body_page_transfer_from(&editor, stale), Err(DocumentError::StaleVersion));
            let restored = target.undo(revised).unwrap();

            let mut other_origin = open();
            let original = other_origin.open_document(&before).unwrap();
            let stale = target.preview_png_body_page_transfer_from(&other_origin, original, 1, owner, restored, at).unwrap();
            other_origin.paste_body(original, pos(0, ""), pos(0, ""), "!").unwrap();
            assert_eq!(target.append_png_body_page_transfer_from(&other_origin, stale), Err(DocumentError::StaleVersion));
            assert_eq!(target.encode_document(restored, format).unwrap(), before_target);

            let explicit = editor.open_document(&with_hwpx_first_body_line(&before)).unwrap();
            assert!(matches!(target.preview_png_body_page_transfer_from(
                &editor, explicit, 1, owner, restored, at,
            ), Err(DocumentError::Unsupported)));
        }

        // The unguarded sequence reproduces the spacing drift without the row-state check.
        let copy = editor.open_document(&before).unwrap();
        let copy = editor.insert_page_break(copy, pos(3, "뒤쪽")).unwrap().version;
        let at = pos(4, "");
        let copy = editor.paste_body(copy, at, at, "첫문단\n둘째문단").unwrap().version;
        let before_png = editor.encode_document(copy, format).unwrap();
        let copy = editor.insert_inline_png(copy, pos(4, "첫문단"), PageLength(1800), PageLength(2400), &png_bytes).unwrap();
        let live = editor.page_layout(copy, 0..4).unwrap();
        let lines = |page: &jueony_editor_native::DocumentPage| page.text.iter()
            .map(|run| (run.bounds.y, run.bounds.height)).collect::<Vec<_>>();
        println!("{format:?}: before save {:?}, source next {:?}, live next {:?}",
            lines(&live.pages[3]), lines(&old.pages[2]), lines(&live.pages[2]));
        let reopened = editor.open_document(&editor.encode_document(copy, format).unwrap()).unwrap();
        let composed = editor.page_layout(reopened, 0..4).unwrap();
        assert_eq!(composed.total_pages, 4);
        let appended = &composed.pages[3];
        assert_eq!(appended.text.iter().map(|run| run.text.as_str()).collect::<Vec<_>>(), ["첫문단", "둘째문단"]);
        assert_eq!(appended.pictures[0].png, picture.png);
        let mut expected = old.pages[1].clone();
        expected.index = 3;
        expected.pictures[0].owner = appended.pictures[0].owner;
        assert_eq!(expected == *appended, format == DocumentFormat::Hwp, "{format:?}");
        if format == DocumentFormat::Hwpx {
            assert!(appended.text[1].bounds.y > expected.text[1].bounds.y);
        }
        assert_eq!(composed.pages[2], old.pages[2]);
        let restored = editor.undo(copy).unwrap();
        assert_eq!(editor.encode_document(restored, format).unwrap(), before_png);
        println!("{format:?}: same_projection={}, source_lines={:?}, appended_lines={:?}", expected == *appended,
            expected.text.iter().map(|run| (run.bounds.y, run.bounds.height, run.baseline_y)).collect::<Vec<_>>(),
            appended.text.iter().map(|run| (run.bounds.y, run.bounds.height, run.baseline_y)).collect::<Vec<_>>());
    }
}

#[test]
fn different_paper_body_page_is_a_separate_section_in_one_history_entry() {
    use jueony_editor_native::{PageLength, PageOrientation};

    let scratch = tempfile::tempdir().unwrap();
    for (wire, format, ext) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
    ] {
        let mut editor = open();
        let mut target_doc = fixture("처음가운데마지막", &["처음".len(), "가운데".len()]);
        let mut target_paper = target_doc.section_page_setup(0).unwrap();
        target_paper.orientation = rhwp_wrap::PageOrientation::Landscape;
        target_paper.paper_height = rhwp_wrap::PageLength(target_paper.paper_height.0 + 8000);
        target_doc.set_section_page_setup(0, target_paper).unwrap();
        let source_bytes = fixture("앞붙일 문단뒤", &["앞".len(), "붙일 문단".len()]).encode(wire).unwrap();
        let source_path = scratch.path().join(format!("source.{ext}"));
        std::fs::write(&source_path, &source_bytes).unwrap();
        let source = editor.open_file(source_path.clone()).unwrap();
        let target = editor.open_document(&target_doc.encode(wire).unwrap()).unwrap();
        let target_before = editor.encode_document(target, format).unwrap();
        let source_before = editor.encode_document(source, format).unwrap();
        for boundary in [0, 2] {
            assert!(matches!(editor.preview_body_page_removal(target, boundary), Err(DocumentError::Unsupported)));
            assert!(matches!(editor.preview_body_page_removal(source, boundary), Err(DocumentError::Unsupported)));
        }
        assert!(matches!(editor.preview_body_page_paper_paste(source, 1, source, 1), Err(DocumentError::InvalidRange)));

        let cancelled = editor.preview_body_page_paper_paste(source, 1, target, 1).unwrap();
        assert_eq!(cancelled.source_text(), "붙일 문단");
        drop(cancelled);
        assert_eq!(editor.encode_document(target, format).unwrap(), target_before);
        assert_eq!(editor.undo(target), Err(DocumentError::HistoryUnavailable));

        let approval = editor.preview_body_page_paper_paste(source, 1, target, 1).unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 1 }, byte: 0 };
        let changed_source = editor.paste_body(source, at, at, "수정").unwrap().version;
        assert_eq!(editor.apply_body_page_paper_paste(approval), Err(DocumentError::StaleVersion));
        let restored_source = editor.undo(changed_source).unwrap();
        let approval = editor.preview_body_page_paper_paste(restored_source, 1, target, 1).unwrap();
        let changed_target = editor.paste_body(target, at, at, "수정").unwrap().version;
        assert_eq!(editor.apply_body_page_paper_paste(approval), Err(DocumentError::StaleVersion));
        let target = editor.undo(changed_target).unwrap();
        assert_eq!(editor.encode_document(target, format).unwrap(), target_before);

        let approval = editor.preview_body_page_paper_paste(restored_source, 1, target, 1).unwrap();
        assert!(approval.restores_target_paper());
        let applied = editor.apply_body_page_paper_paste(approval).unwrap();
        assert_eq!(applied.version.revision, target.revision + 1);
        assert_eq!(applied.caret, TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 });
        let output = scratch.path().join(format!("pasted.{ext}"));
        editor.save_new_file(applied.version, output.clone()).unwrap();
        let reopened = editor.open_file(output).unwrap();
        let paper = editor.section_page_setup(reopened, 0).unwrap();
        assert_eq!(paper.orientation, PageOrientation::Landscape);
        assert_eq!(paper.paper_height, PageLength(target_paper.paper_height.0));
        assert_eq!(editor.section_page_setup(reopened, 1), editor.section_page_setup(restored_source, 0));
        assert_eq!(editor.section_page_setup(reopened, 2), Ok(paper));
        assert_eq!(editor.page_layout(reopened, 0..4).unwrap().total_pages, 4);
        for (section, index, text) in [(0, 0, "처음"), (0, 1, "가운데"), (1, 0, "붙일 문단"), (2, 0, "마지막")] {
            assert_eq!(editor.paragraph(reopened, Paragraph { section, index }).unwrap(), text);
        }
        let saved_layout = editor.page_layout(reopened, 0..4).unwrap();
        let undone = editor.undo(applied.version).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), target_before);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.page_layout(redone, 0..4).unwrap(), saved_layout);
        assert_eq!(editor.encode_document(restored_source, format).unwrap(), source_before);
        assert_eq!(std::fs::read(&source_path).unwrap(), source_bytes);

        let target = editor.undo(redone).unwrap();
        let last = editor.preview_body_page_paper_paste(restored_source, 1, target, 2).unwrap();
        assert!(!last.restores_target_paper());
        let applied = editor.apply_body_page_paper_paste(last).unwrap();
        assert_eq!(applied.version.revision, target.revision + 1);
        assert_eq!(applied.caret, TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 });
        let output = scratch.path().join(format!("appended.{ext}"));
        editor.save_new_file(applied.version, output.clone()).unwrap();
        let saved_bytes = std::fs::read(&output).unwrap();
        let reopened = editor.open_file(output).unwrap();
        assert_eq!(editor.page_layout(reopened, 0..4).unwrap().total_pages, 4);
        assert_eq!(editor.section_page_setup(reopened, 0), Ok(paper));
        assert_eq!(editor.section_page_setup(reopened, 1), editor.section_page_setup(restored_source, 0));
        assert!(editor.section_page_setup(reopened, 2).is_err());
        for (section, index, text) in [(0, 0, "처음"), (0, 1, "가운데"), (0, 2, "마지막"), (1, 0, "붙일 문단")] {
            assert_eq!(editor.paragraph(reopened, Paragraph { section, index }).unwrap(), text);
        }
        let undone = editor.undo(applied.version).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), target_before);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), saved_bytes);
        assert_eq!(editor.encode_document(restored_source, format).unwrap(), source_before);
        assert_eq!(std::fs::read(&source_path).unwrap(), source_bytes);

        let target = editor.undo(redone).unwrap();
        let first = editor.preview_body_page_paper_paste(restored_source, 1, target, 0).unwrap();
        assert_eq!(first.target(), (target, 0));
        assert!(first.restores_target_paper());
        let applied = editor.apply_body_page_paper_paste(first).unwrap();
        assert_eq!(applied.version.revision, target.revision + 1);
        assert_eq!(applied.caret, TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 });
        let output = scratch.path().join(format!("after-first.{ext}"));
        editor.save_new_file(applied.version, output.clone()).unwrap();
        let saved_bytes = std::fs::read(&output).unwrap();
        let reopened = editor.open_file(output).unwrap();
        assert_eq!(editor.page_layout(reopened, 0..4).unwrap().total_pages, 4);
        assert_eq!(editor.section_page_setup(reopened, 0), Ok(paper));
        assert_eq!(editor.section_page_setup(reopened, 1), editor.section_page_setup(restored_source, 0));
        assert_eq!(editor.section_page_setup(reopened, 2), Ok(paper));
        assert!(editor.section_page_setup(reopened, 3).is_err());
        for (section, index, text) in [(0, 0, "처음"), (1, 0, "붙일 문단"), (2, 0, "가운데"), (2, 1, "마지막")] {
            assert_eq!(editor.paragraph(reopened, Paragraph { section, index }).unwrap(), text);
        }
        let undone = editor.undo(applied.version).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), target_before);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), saved_bytes);
        assert_eq!(editor.encode_document(restored_source, format).unwrap(), source_before);
        assert_eq!(std::fs::read(&source_path).unwrap(), source_bytes);
    }
}

#[test]
fn different_paper_body_page_approval_binds_independent_editing_hosts() {
    for format in [rhwp_wrap::DocumentFormat::Hwp, rhwp_wrap::DocumentFormat::Hwpx] {
        let source_bytes = fixture("처음복사본문끝", &["처음".len(), "복사본문".len()]).encode(format).unwrap();
        let mut target_doc = fixture("앞가운데뒤", &["앞".len(), "가운데".len()]);
        let mut setup = target_doc.section_page_setup(0).unwrap();
        setup.orientation = rhwp_wrap::PageOrientation::Landscape;
        setup.paper_height.0 += 8_000;
        target_doc.set_section_page_setup(0, setup).unwrap();
        let target_bytes = target_doc.encode(format).unwrap();

        let mut origin = open();
        let mut foreign = open();
        let mut destination = open();
        let scratch = tempfile::tempdir().unwrap();
        let source_ext = if format == rhwp_wrap::DocumentFormat::Hwp { "hwp" } else { "hwpx" };
        let source_path = scratch.path().join(format!("source.{source_ext}"));
        std::fs::write(&source_path, &source_bytes).unwrap();
        let source = origin.open_file(source_path.clone()).unwrap();
        let unrelated = foreign.open_document(&source_bytes).unwrap();
        let target = destination.open_document(&target_bytes).unwrap();
        // Document IDs come from one process-wide counter (`host::allocate_document_id`), so the
        // three hosts never share a version; the approval must still bind to its source host.
        assert_ne!(source, unrelated);
        assert_ne!(source, target);
        assert_eq!((source.revision, unrelated.revision, target.revision), (0, 0, 0));

        let approval = destination.preview_body_page_paper_paste_from(&origin, source, 1, target, 1).unwrap();
        assert_eq!(
            destination.apply_body_page_paper_paste_from(&foreign, approval),
            Err(DocumentError::StaleVersion),
        );
        let approval = destination.preview_body_page_paper_paste_from(&origin, source, 1, target, 1).unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 1 }, byte: 0 };
        let changed = origin.paste_body(source, at, at, "수정").unwrap().version;
        assert_eq!(
            destination.apply_body_page_paper_paste_from(&origin, approval),
            Err(DocumentError::StaleVersion),
        );
        assert_eq!(destination.undo(target), Err(DocumentError::HistoryUnavailable));
        let source = origin.undo(changed).unwrap();
        let approval = destination.preview_body_page_paper_paste_from(&origin, source, 1, target, 1).unwrap();
        let applied = destination.apply_body_page_paper_paste_from(&origin, approval).unwrap();
        assert_eq!(destination.page_layout(applied.version, 0..4).unwrap().total_pages, 4);
        let restored = destination.undo(applied.version).unwrap();
        assert_eq!(destination.page_layout(restored, 0..3).unwrap().total_pages, 3);
        assert_eq!(destination.undo(restored), Err(DocumentError::HistoryUnavailable));
        assert_eq!(origin.paragraph(source, at.paragraph).unwrap(), "복사본문");

        let (app_format, ext) = match format {
            rhwp_wrap::DocumentFormat::Hwp => (DocumentFormat::Hwp, "hwp"),
            rhwp_wrap::DocumentFormat::Hwpx => (DocumentFormat::Hwpx, "hwpx"),
        };
        let original = origin.encode_document(source, app_format).unwrap();
        let pristine = destination.encode_document(restored, app_format).unwrap();
        let wrong_format = match format {
            rhwp_wrap::DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwpx,
            rhwp_wrap::DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwp,
        };
        let foreign_format = foreign.open_document(&target_doc.encode(wrong_format).unwrap()).unwrap();
        let one_page = origin.open_document(&fixture("한 쪽", &[]).encode(format).unwrap()).unwrap();
        assert!(origin.body_page_paper_source(one_page, 0).is_err());
        let mut target = restored;
        for (source_page, expected) in [(0, "처음"), (2, "끝")] {
            let owner = Paragraph { section: 0, index: source_page as usize };
            assert_eq!(origin.body_page_paper_source(source, source_page), Ok(owner));
            assert!(origin.preview_body_page_removal(source, source_page).is_err());
            assert!(origin.preview_body_page_text_copy(source, source_page, source, at).is_err());
            assert!(origin.preview_body_page_weight_copy(source, source_page, 0..expected.len(), at).is_err());
            assert!(foreign.preview_body_page_paper_paste_from(&origin, source, source_page, foreign_format, 1).is_err());

            let approval = destination.preview_body_page_paper_paste_from(&origin, source, source_page, target, 1).unwrap();
            assert_eq!(approval.source_text(), expected);
            assert!(approval.restores_target_paper());
            let applied = destination.apply_body_page_paper_paste_from(&origin, approval).unwrap();
            assert_eq!(applied.version.revision, target.revision + 1);
            let output = scratch.path().join(format!("source-edge-{source_page}.{ext}"));
            destination.save_new_file(applied.version, output.clone()).unwrap();
            let saved = std::fs::read(&output).unwrap();
            let reopened = destination.open_file(output).unwrap();
            assert_eq!(destination.page_layout(reopened, 0..4).unwrap().total_pages, 4);
            assert_eq!(destination.paragraph(reopened, Paragraph { section: 1, index: 0 }).unwrap(), expected);
            assert_eq!(destination.section_page_setup(reopened, 1), origin.section_page_setup(source, 0));
            assert_eq!(destination.section_page_setup(reopened, 0), destination.section_page_setup(reopened, 2));
            let undone = destination.undo(applied.version).unwrap();
            assert_eq!(destination.encode_document(undone, app_format).unwrap(), pristine);
            assert_eq!(destination.undo(undone), Err(DocumentError::HistoryUnavailable));
            let redone = destination.redo(undone).unwrap();
            assert_eq!(destination.encode_document(redone, app_format).unwrap(), saved);
            assert_eq!(origin.encode_document(source, app_format).unwrap(), original);
            assert_eq!(std::fs::read(&source_path).unwrap(), source_bytes);
            target = destination.undo(redone).unwrap();
        }
    }
}

#[test]
fn cross_document_body_weight_requires_identical_resolved_definitions() {
    use jueony_editor_native::{CharacterFormat, FontWeight, FormatBodyText};
    for (wire, format, ext) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
    ] {
        let scratch = tempfile::tempdir().unwrap();
        let mut origin = open();
        let mut target = open();
        let mut alternate = open();
        let source_paragraph = Paragraph { section: 0, index: 1 };
        let target_paragraph = Paragraph { section: 0, index: 0 };
        let at = TextPosition { paragraph: target_paragraph, byte: "앞".len() };
        let source = origin.open_document(&fixture("처음가나다끝", &["처음".len(), "가나다".len()]).encode(wire).unwrap()).unwrap();
        let source = origin.set_body_character_format(FormatBodyText {
            version: source,
            range: jueony_editor_native::TextRange { paragraph: source_paragraph, bytes: "가".len().."가나".len() },
            format: CharacterFormat { weight: Some(FontWeight::Bold), slant: None },
        }).unwrap();
        let source_bytes = origin.encode_document(source, format).unwrap();
        let source_path = scratch.path().join(format!("origin.{ext}"));
        std::fs::write(&source_path, &source_bytes).unwrap();
        let source = origin.open_file(source_path.clone()).unwrap();
        let target_bytes = if wire == rhwp_wrap::DocumentFormat::Hwpx {
            rewrite_g062_hwpx(&source_bytes, "Contents/section0.xml", ">처음</hp:t>", ">앞뒤</hp:t>")
        } else {
            fixture("앞뒤", &[]).encode(wire).unwrap()
        };
        let destination = target.open_document(&target_bytes).unwrap();
        if wire == rhwp_wrap::DocumentFormat::Hwpx {
            let different = alternate.open_document(&rewrite_g062_hwpx(&target_bytes, "Contents/header.xml", r#"<hh:font id="0" face="함초롬돋움""#, r#"<hh:font id="0" face="Arial""#)).unwrap();
            assert!(matches!(
                alternate.preview_body_page_weight_copy_from(&origin, source, 1, 0.."가나다".len(), different, at),
                Err(DocumentError::Unsupported),
            ));
        }
        let review = |target: &jueony_editor_native::Jueony, destination, origin: &jueony_editor_native::Jueony, source| {
            target.preview_body_page_weight_copy_from(origin, source, 1, 0.."가나다".len(), destination, at)
        };
        let before = target.encode_document(destination, format).unwrap();
        drop(review(&target, destination, &origin, source).unwrap());
        assert_eq!(target.undo(destination), Err(DocumentError::HistoryUnavailable));
        let approval = review(&target, destination, &origin, source).unwrap();
        let changed = target.paste_body(destination, at, at, "수정").unwrap().version;
        assert_eq!(target.paste_body_page_weight_from(&origin, approval), Err(DocumentError::StaleVersion));
        let destination = target.undo(changed).unwrap();

        let approval = review(&target, destination, &origin, source).unwrap();
        let source_at = TextPosition { paragraph: source_paragraph, byte: 0 };
        let changed = origin.paste_body(source, source_at, source_at, "수정").unwrap().version;
        assert_eq!(target.paste_body_page_weight_from(&origin, approval), Err(DocumentError::StaleVersion));
        let source = origin.undo(changed).unwrap();
        let approval = review(&target, destination, &origin, source).unwrap();
        let applied = target.paste_body_page_weight_from(&origin, approval).unwrap();
        let saved = scratch.path().join(format!("out.{ext}"));
        target.save_new_file(applied.version, saved.clone()).unwrap();
        let reopened = target.open_file(saved).unwrap();
        assert_eq!(target.paragraph(reopened, target_paragraph).unwrap(), "앞가나다뒤");
        assert_eq!(
            target.text_cut_bold_runs(reopened, jueony_editor_native::DocumentSourceLocation::Body(target_paragraph), 0.."앞가나다뒤".len()).unwrap(),
            vec!["앞가".len().."앞가나".len()],
        );
        let restored = target.undo(applied.version).unwrap();
        assert_eq!(target.encode_document(restored, format).unwrap(), before);
        assert_eq!(target.undo(restored), Err(DocumentError::HistoryUnavailable));
        assert_eq!(origin.encode_document(source, format).unwrap(), source_bytes);
        assert_eq!(std::fs::read(source_path).unwrap(), source_bytes);
    }
}

fn rewrite_g062_hwpx(bytes: &[u8], member: &str, old: &str, new: &str) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).unwrap();
        let options = zip::write::SimpleFileOptions::default().compression_method(entry.compression());
        output.start_file(entry.name(), options).unwrap();
        if entry.name() == member {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            assert!(xml.contains(old));
            output.write_all(xml.replacen(old, new, 1).as_bytes()).unwrap();
        } else {
            std::io::copy(&mut entry, &mut output).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

/// G060: a middle page's body pasted as text into another file's middle page reads back from
/// the saved file in the destination paper with the neighbouring pages unchanged, the reopened
/// file takes the same page again as one undoable edit, and neither input file changes.
#[test]
fn g060_page_text_paste_survives_file_reopen_and_pastes_again_in_both_formats() {
    let source_fixture = fixture("앞쪽복사 본문끝쪽", &["앞쪽".len(), "복사 본문".len()]);
    let target_fixture = fixture("처음왼쪽오른쪽마지막", &["처음".len(), "왼쪽오른쪽".len()]);
    let middle = Paragraph { section: 0, index: 1 };
    let at = TextPosition { paragraph: middle, byte: "왼쪽".len() };
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    for (wire, format, extension) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
    ] {
        let source_path = scratch.path().join(format!("g060-source.{extension}"));
        let target_path = scratch.path().join(format!("g060-target.{extension}"));
        let source_bytes = source_fixture.encode(wire).unwrap();
        let target_bytes = target_fixture.encode(wire).unwrap();
        std::fs::write(&source_path, &source_bytes).unwrap();
        std::fs::write(&target_path, &target_bytes).unwrap();
        let source = editor.open_file(source_path.clone()).unwrap();
        let target = editor.open_file(target_path.clone()).unwrap();
        let paper = editor.section_page_setup(target, 0).unwrap();
        let before = editor.page_layout(target, 0..3).unwrap();
        let approval = editor.preview_body_page_text_copy(source, 1, target, at).unwrap();
        assert_eq!((approval.page(), approval.text()), (1, "복사 본문"), "{format:?}");
        let pasted = editor.paste_body_page_text(approval).unwrap();
        assert_eq!(pasted.version.revision, target.revision + 1, "{format:?}");
        assert_eq!(pasted.caret, TextPosition { byte: "왼쪽복사 본문".len(), ..at }, "{format:?}");

        let output = scratch.path().join(format!("g060-pasted.{extension}"));
        editor.save_new_file(pasted.version, output.clone()).unwrap();
        let reopened = editor.open_file(output).unwrap();
        for (index, text) in ["처음", "왼쪽복사 본문오른쪽", "마지막"].into_iter().enumerate() {
            assert_eq!(editor.paragraph(reopened, Paragraph { section: 0, index }), Ok(text), "{format:?} paragraph {index}");
        }
        assert_eq!(editor.section_page_setup(reopened, 0), Ok(paper), "{format:?}");
        let after = editor.page_layout(reopened, 0..3).unwrap();
        assert_eq!(after.total_pages, 3, "{format:?}");
        assert_eq!(after.pages[0], before.pages[0], "{format:?}");
        assert_eq!(after.pages[2], before.pages[2], "{format:?}");
        assert_eq!(editor.caret_rect(reopened, pasted.caret).unwrap().page_index, 1, "{format:?}");

        let reopened_bytes = editor.encode_document(reopened, format).unwrap();
        let again = editor.preview_body_page_text_copy(source, 1, reopened, pasted.caret).unwrap();
        let twice = editor.paste_body_page_text(again).unwrap();
        assert_eq!(twice.version.revision, reopened.revision + 1, "{format:?}");
        assert_eq!(editor.paragraph(twice.version, middle), Ok("왼쪽복사 본문복사 본문오른쪽"), "{format:?}");
        let restored = editor.undo(twice.version).unwrap();
        assert_eq!(editor.encode_document(restored, format).unwrap(), reopened_bytes, "{format:?}");
        assert_eq!(std::fs::read(&source_path).unwrap(), source_bytes, "{format:?}: the source file is untouched");
        assert_eq!(std::fs::read(&target_path).unwrap(), target_bytes, "{format:?}: the target file is untouched");
    }
}

/// G061: a body page pasted with its original paper into a file of a different paper reads back
/// from the saved file as its own section, every page keeps the size of its own paper, and a
/// later paste into the new section and another save keep all three papers.
#[test]
fn g061_original_paper_page_keeps_every_page_size_through_reopen_and_a_later_paste_in_both_formats() {
    let scratch = tempfile::tempdir().unwrap();
    for (wire, format, extension) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
    ] {
        let mut editor = open();
        let mut target_doc = fixture("처음가운데마지막", &["처음".len(), "가운데".len()]);
        let mut target_paper = target_doc.section_page_setup(0).unwrap();
        target_paper.orientation = rhwp_wrap::PageOrientation::Landscape;
        target_paper.paper_height = rhwp_wrap::PageLength(target_paper.paper_height.0 + 8000);
        target_doc.set_section_page_setup(0, target_paper).unwrap();
        let source_path = scratch.path().join(format!("g061-source.{extension}"));
        let target_path = scratch.path().join(format!("g061-target.{extension}"));
        let source_bytes = fixture("앞붙일 문단뒤", &["앞".len(), "붙일 문단".len()]).encode(wire).unwrap();
        let target_bytes = target_doc.encode(wire).unwrap();
        std::fs::write(&source_path, &source_bytes).unwrap();
        std::fs::write(&target_path, &target_bytes).unwrap();
        let source = editor.open_file(source_path.clone()).unwrap();
        let target = editor.open_file(target_path.clone()).unwrap();
        let source_paper = editor.section_page_setup(source, 0);
        let destination_paper = editor.section_page_setup(target, 0);
        let source_size = editor.page_layout(source, 1..2).unwrap().pages[0].size;
        let target_size = editor.page_layout(target, 0..1).unwrap().pages[0].size;
        assert_ne!(source_size, target_size, "{format:?}: the papers differ");

        let approval = editor.preview_body_page_paper_paste(source, 1, target, 1).unwrap();
        assert!(approval.restores_target_paper(), "{format:?}");
        let applied = editor.apply_body_page_paper_paste(approval).unwrap();
        assert_eq!(applied.version.revision, target.revision + 1, "{format:?}");
        let output = scratch.path().join(format!("g061-pasted.{extension}"));
        editor.save_new_file(applied.version, output.clone()).unwrap();
        let reopened = editor.open_file(output).unwrap();
        let papers = |editor: &jueony_editor_native::Jueony, version, label: &str| {
            assert_eq!(editor.section_page_setup(version, 0), destination_paper, "{format:?} {label}");
            assert_eq!(editor.section_page_setup(version, 1), source_paper, "{format:?} {label}");
            assert_eq!(editor.section_page_setup(version, 2), destination_paper, "{format:?} {label}");
            assert!(editor.section_page_setup(version, 3).is_err(), "{format:?} {label}");
            let layout = editor.page_layout(version, 0..4).unwrap();
            assert_eq!(layout.total_pages, 4, "{format:?} {label}");
            for (index, size) in [target_size, target_size, source_size, target_size].into_iter().enumerate() {
                assert_eq!(layout.pages[index].size, size, "{format:?} {label} page {index}");
            }
        };
        papers(&editor, reopened, "reopened");
        for (section, index, text) in [(0, 0, "처음"), (0, 1, "가운데"), (1, 0, "붙일 문단"), (2, 0, "마지막")] {
            assert_eq!(editor.paragraph(reopened, Paragraph { section, index }), Ok(text), "{format:?}");
        }

        let at = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: "붙일 문단".len() };
        let edited = editor.paste_body(reopened, at, at, " 추가").unwrap().version;
        let output = scratch.path().join(format!("g061-edited.{extension}"));
        editor.save_new_file(edited, output.clone()).unwrap();
        let again = editor.open_file(output).unwrap();
        assert_eq!(editor.paragraph(again, at.paragraph), Ok("붙일 문단 추가"), "{format:?}");
        papers(&editor, again, "after paste");
        assert_eq!(std::fs::read(&source_path).unwrap(), source_bytes, "{format:?}: the source file is untouched");
        assert_eq!(std::fs::read(&target_path).unwrap(), target_bytes, "{format:?}: the target file is untouched");
    }
}

/// G062: bold and regular runs pasted from a page keep the source's weight definitions and the
/// destination paragraph style through a save, a reopen, and a second save and reopen, while
/// the source paragraph keeps its own bold run.
#[test]
fn g062_pasted_weights_and_paragraph_style_survive_two_file_reopens_in_both_formats() {
    use jueony_editor_native::{CharacterFormat, DocumentSourceLocation, FontSlant, FontWeight, FormatBodyText, TextRange};

    let source_text = "제외보통굵게끝";
    let page_fixture = fixture(&format!("이전{source_text}왼쪽오른쪽"), &["이전".len(), source_text.len()]);
    let source = Paragraph { section: 0, index: 1 };
    let target = Paragraph { section: 0, index: 2 };
    let at = TextPosition { paragraph: target, byte: "왼쪽".len() };
    let selection = "제외".len().."제외보통굵게".len();
    let source_bold = "제외보통".len().."제외보통굵게".len();
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    for (wire, format, extension) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
    ] {
        let plain = editor.open_document(&page_fixture.encode(wire).unwrap()).unwrap();
        let bold = editor.set_body_character_format(FormatBodyText {
            version: plain,
            range: TextRange { paragraph: source, bytes: source_bold.clone() },
            format: CharacterFormat { weight: Some(FontWeight::Bold), slant: None },
        }).unwrap();
        let input = scratch.path().join(format!("g062-input.{extension}"));
        editor.save_new_file(bold, input.clone()).unwrap();
        let input_bytes = std::fs::read(&input).unwrap();
        let version = editor.open_file(input.clone()).unwrap();
        let style = editor.paragraph_style(version, target).unwrap();
        let paper = editor.section_page_setup(version, 0).unwrap();

        let approved = editor.preview_body_page_weight_copy(version, 1, selection.clone(), at).unwrap();
        assert_eq!(approved.text(), "보통굵게", "{format:?}");
        let pasted = editor.paste_body_page_weight(approved).unwrap();
        assert_eq!(pasted.version.revision, version.revision + 1, "{format:?}");
        let output = scratch.path().join(format!("g062-pasted.{extension}"));
        editor.save_new_file(pasted.version, output.clone()).unwrap();
        let reopened = editor.open_file(output).unwrap();
        let output = scratch.path().join(format!("g062-resaved.{extension}"));
        editor.save_new_file(reopened, output.clone()).unwrap();
        let again = editor.open_file(output).unwrap();
        for (current, label) in [(reopened, "reopened"), (again, "saved again")] {
            assert_eq!(editor.paragraph(current, target), Ok("왼쪽보통굵게오른쪽"), "{format:?} {label}");
            assert_eq!(editor.paragraph(current, source), Ok(source_text), "{format:?} {label}");
            for (prefix, weight) in [
                ("", FontWeight::Regular), ("왼쪽", FontWeight::Regular),
                ("왼쪽보통", FontWeight::Bold), ("왼쪽보통굵게", FontWeight::Regular),
            ] {
                let format_at = editor.body_character_format_at(current, TextPosition { byte: prefix.len(), ..at }).unwrap();
                assert_eq!(format_at.weight, weight, "{format:?} {label} after {prefix:?}");
                assert_eq!(format_at.slant, FontSlant::Upright, "{format:?} {label} after {prefix:?}");
            }
            assert_eq!(
                editor.text_cut_bold_runs(current, DocumentSourceLocation::Body(target), 0.."왼쪽보통굵게오른쪽".len()).unwrap(),
                vec!["왼쪽보통".len().."왼쪽보통굵게".len()], "{format:?} {label}",
            );
            assert_eq!(
                editor.text_cut_bold_runs(current, DocumentSourceLocation::Body(source), 0..source_text.len()).unwrap(),
                vec![source_bold.clone()], "{format:?} {label}",
            );
            assert_eq!(editor.paragraph_style(current, target), Ok(style), "{format:?} {label}");
            assert_eq!(editor.section_page_setup(current, 0), Ok(paper), "{format:?} {label}");
            assert_eq!(editor.page_layout(current, 0..3).unwrap().total_pages, 3, "{format:?} {label}");
        }
        assert_eq!(std::fs::read(&input).unwrap(), input_bytes, "{format:?}: the input file is untouched");
    }
}

/// G063: a page whose body holds an embedded PNG, appended to another file of the same paper,
/// reads back from the saved file with the same picture bytes and size after its unchanged
/// pages, keeps them through a second save and reopen, and leaves both input files alone.
#[cfg(windows)]
#[test]
fn g063_png_page_keeps_its_picture_asset_through_two_file_reopens_in_both_formats() {
    use jueony_editor_native::PageLength;

    let mut png_bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png_bytes, 2, 1);
        encoder.set_color(png::ColorType::Rgb);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[8, 64, 255, 7, 12, 184]).unwrap();
        writer.finish().unwrap();
    }
    let mut input = fixture("앞쪽그림본문뒤쪽", &["앞쪽".len(), "그림본문".len()]);
    input.insert_inline_png(
        rhwp_wrap::TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 1 }, byte: "그림본문".len() },
        rhwp_wrap::PageLength(1800), rhwp_wrap::PageLength(1200), &png_bytes,
    ).unwrap();
    let target_fixture = fixture("별도앞별도중별도끝", &["별도앞".len(), "별도중".len()]);
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 2 }, byte: "별도끝".len() };
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    for (wire, format, extension) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
    ] {
        let source_path = scratch.path().join(format!("g063-source.{extension}"));
        let target_path = scratch.path().join(format!("g063-target.{extension}"));
        let source_bytes = input.encode(wire).unwrap();
        let target_bytes = target_fixture.encode(wire).unwrap();
        std::fs::write(&source_path, &source_bytes).unwrap();
        std::fs::write(&target_path, &target_bytes).unwrap();
        let source = editor.open_file(source_path.clone()).unwrap();
        let destination = editor.open_file(target_path.clone()).unwrap();
        let destination_before = editor.encode_document(destination, format).unwrap();
        let target_layout = editor.page_layout(destination, 0..3).unwrap();
        let owner = editor.page_layout(source, 1..2).unwrap().pages[0].pictures[0].owner.unwrap();

        let approval = editor.preview_png_body_page_transfer(source, 1, owner, destination, at).unwrap();
        let applied = editor.append_png_body_page_transfer(approval).unwrap();
        assert_eq!(applied.version.revision, destination.revision + 1, "{format:?}");
        let output = scratch.path().join(format!("g063-appended.{extension}"));
        editor.save_new_file(applied.version, output.clone()).unwrap();
        let reopened = editor.open_file(output).unwrap();
        let output = scratch.path().join(format!("g063-resaved.{extension}"));
        editor.save_new_file(reopened, output.clone()).unwrap();
        let again = editor.open_file(output).unwrap();
        for (current, label) in [(reopened, "reopened"), (again, "saved again")] {
            let pages = editor.page_layout(current, 0..4).unwrap();
            assert_eq!(pages.total_pages, 4, "{format:?} {label}");
            assert_eq!(pages.pages[..3], target_layout.pages, "{format:?} {label}: the destination pages are unchanged");
            assert_eq!(pages.pages[3].pictures.len(), 1, "{format:?} {label}");
            let picture = &pages.pages[3].pictures[0];
            assert_eq!(picture.png, png_bytes, "{format:?} {label}: the embedded PNG bytes");
            let copied = picture.owner.unwrap();
            assert_eq!(editor.inline_png_size(current, copied), Ok((PageLength(1800), PageLength(1200))), "{format:?} {label}");
            assert_eq!(editor.paragraph(current, Paragraph { section: 0, index: 3 }), Ok("그림본문"), "{format:?} {label}");
        }
        let restored = editor.undo(applied.version).unwrap();
        assert_eq!(editor.encode_document(restored, format).unwrap(), destination_before, "{format:?}");
        assert_eq!(std::fs::read(&source_path).unwrap(), source_bytes, "{format:?}: the source file is untouched");
        assert_eq!(std::fs::read(&target_path).unwrap(), target_bytes, "{format:?}: the target file is untouched");
    }
}
