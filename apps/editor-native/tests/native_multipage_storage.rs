#![cfg(windows)]

use jueony_editor_native::{
    CellParagraph, CellTextRange, DocumentError, DocumentFormat, DocumentVersion, DraftRecovery,
    DraftSnapshot, FileError, Jueony, PageLength, PageRect, Paragraph, ReplaceCellText, ReplaceText, TextPosition,
    TextRange, open,
};
use sha2::{Digest, Sha256};
use jueony_editor_native::view_preferences::{
    CellCoordinate, CellTablePath, DocumentContentFingerprint, NestedTableOwner,
};
use std::{fs, io::{Cursor, Read}, os::windows::fs::OpenOptionsExt, path::Path};

const FIRST: Paragraph = Paragraph { section: 0, index: 0 };
const STRUCTURE_SHA256: &str = "964b2d65ab2d75f7336e7c091ccce8462acd8df7273acc09a3ffdc8d490ab55b";

#[derive(Debug, PartialEq, serde::Serialize)]
struct PageStructure {
    index: u32,
    size: [i64; 4],
    text: String,
    tables: Vec<[i64; 4]>,
    cells: Vec<([usize; 3], u16, u16, [i64; 4], String)>,
    pictures: Vec<([i64; 4], [u8; 32])>,
}

fn document_structure(editor: &Jueony, version: DocumentVersion) -> Vec<PageStructure> {
    fn bounds(rect: PageRect) -> [i64; 4] {
        // Normalize sub-layout-unit floating-point differences across serializers.
        [rect.x, rect.y, rect.width, rect.height].map(|dip| (dip * 16.0).round() as i64)
    }

    let count = editor.page_layout(version, 0..1).unwrap().total_pages;
    editor.page_layout(version, 0..count).unwrap().pages.into_iter().map(|page| PageStructure {
        index: page.index,
        size: bounds(page.size),
        text: page.text.iter().map(|run| run.text.as_str()).collect(),
        tables: page.tables.into_iter().map(bounds).collect(),
        cells: page.table_cells.into_iter().map(|cell| {
            let address = CellParagraph { table: cell.table, row: cell.row, column: cell.column, paragraph: 0 };
            let text = editor.cell_paragraph(version, address).unwrap().to_owned();
            let table = [cell.table.anchor.section, cell.table.anchor.index, cell.table.control];
            (table, cell.row, cell.column, bounds(cell.bounds), text)
        }).collect(),
        pictures: page.pictures.into_iter().map(|picture| {
            (bounds(picture.bounds), Sha256::digest(&picture.png).into())
        }).collect(),
    }).collect()
}

fn picture(color: [u8; 4]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 1, 1);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&color).unwrap();
    writer.finish().unwrap();
    bytes
}

fn author(editor: &mut Jueony) -> (DocumentVersion, [Vec<u8>; 2]) {
    let mut version = editor.create_document().unwrap();
    let mut at = TextPosition { paragraph: FIRST, byte: 0 };
    let mut second_table = FIRST;
    // Lay out real lines between two sets of anchored objects so they own different pages.
    for line in 0..58 {
        let text = format!("본문 구조 검사용 줄 {line:02}");
        if (2..56).contains(&line) {
            version = editor.replace_text(ReplaceText {
                version,
                range: TextRange { paragraph: at.paragraph, bytes: 0..0 },
                replacement: &text,
            }).unwrap();
            at.byte = text.len();
        }
        let split = editor.split_paragraph(version, at).unwrap();
        version = split.version;
        at = split.caret;
        if line == 55 {
            second_table = at.paragraph;
        }
    }

    let png = [picture([255, 0, 0, 255]), picture([0, 128, 255, 255])];
    for (table, label, image) in [(second_table, "둘째 표🙂", &png[1]), (FIRST, "첫째 표😀", &png[0])] {
        let picture_paragraph = Paragraph { index: table.index + 1, ..table };
        version = editor.insert_inline_png(
            version, TextPosition { paragraph: picture_paragraph, byte: 0 },
            PageLength(2400), PageLength(1200), image,
        ).unwrap();
        version = editor.insert_table(version, TextPosition { paragraph: table, byte: 0 }, 2, 2).unwrap();
        let address = editor.tables(version, table).unwrap()[0];
        version = editor.replace_cell_text(ReplaceCellText {
            version,
            range: CellTextRange {
                paragraph: CellParagraph { table: address, row: 0, column: 0, paragraph: 0 },
                bytes: 0..0,
            },
            replacement: label,
        }).unwrap().version;
    }
    (version, png)
}

#[test]
fn page_structure_survives_recovery_and_disk_save_for_both_formats() {
    let dir = tempfile::tempdir().unwrap();
    let store = DraftRecovery::open(dir.path()).unwrap();
    let mut authoring = open();
    let (authored, png) = author(&mut authoring);
    let expected = document_structure(&authoring, authored);
    let fingerprint = Sha256::digest(serde_json::to_vec(&expected).unwrap());
    assert_eq!(expected.len(), 2);
    assert_eq!(format!("{fingerprint:x}"), STRUCTURE_SHA256, "{}", serde_json::to_string(&expected).unwrap());
    eprintln!("Two pages, structure SHA-256 {fingerprint:x}");
    let object_pages: Vec<_> = expected.iter().filter(|page| !page.pictures.is_empty()).collect();
    assert_eq!(object_pages.len(), 2);
    for (index, page) in object_pages.into_iter().enumerate() {
        assert_eq!(page.tables.len(), 1);
        assert_eq!(page.cells.len(), 4);
        assert_eq!(page.pictures.len(), 1);
        assert_eq!(page.pictures[0].1, <[u8; 32]>::from(Sha256::digest(&png[index])));
    }
    assert_eq!(expected.iter().map(|page| page.tables.len()).sum::<usize>(), 2);

    for (format, ext, alternate_ext) in [
        (DocumentFormat::Hwp, "hwp", "hwpx"),
        (DocumentFormat::Hwpx, "hwpx", "hwp"),
    ] {
        let source = dir.path().join(format!("source.{ext}"));
        authoring.save_new_file(authored, source.clone()).unwrap();
        let source_bytes = fs::read(&source).unwrap();
        let mut editing = open();
        let opened = editing.open_file(source.clone()).unwrap();
        assert_eq!(document_structure(&editing, opened), expected, "{format:?} source");
        let snapshot = DraftSnapshot::capture(&editing, opened, format).unwrap();
        let id = store.publish(None, &snapshot).unwrap();
        let mut recovery = open();
        let restored = store.read(&id).unwrap().unwrap().restore(&mut recovery).unwrap();
        assert_eq!(document_structure(&recovery, restored), expected, "{format:?} recovery");
        for output in [format!("{ext}-native.{ext}"), format!("{ext}-converted.{alternate_ext}")] {
            let target = dir.path().join(output);
            recovery.save_new_file(restored, target.clone()).unwrap();
            assert_eq!(recovery.save_document(restored).unwrap().path, target);
            let mut verify = open();
            let reopened = verify.open_file(target.clone()).unwrap();
            assert_eq!(document_structure(&verify, reopened), expected, "{}", target.display());
        }
        assert_eq!(fs::read(source).unwrap(), source_bytes);
    }
}

const NESTED: &[u8] = include_bytes!("fixtures/nr17-multipage-nested.hwpx");
const NESTED_AUTO: &[u8] = include_bytes!("fixtures/nr17-multipage-nested-auto.hwpx");
const NESTED_TEXT: &str = "중첩 셀 🧩";
const OVERLAP: &[u8] = include_bytes!("fixtures/nr17-page-overlap.hwpx");
const OVERLAP_AUTO: &[u8] = include_bytes!("fixtures/nr17-page-overlap-auto.hwpx");
const OVERLAP_SHA256: &str = "03ea6061e0bc8f0c215c7f109e4e04bfb347c4ba8d3b700b9b450dd322951c61";
const SPLIT_TABLE: &[u8] = include_bytes!("fixtures/nr17-page-split-table.hwpx");
const SPLIT_SHA256: &str = "3c1ed9f08cfe412d5b968a4a7451dd0fb0ab00c6b106feee61555166abd41429";
const NESTED_SHA256: &str = "3286a72ab5a64a52be064c443adbdb77b5775e156d1ffa22a4a68512a453aa0b";

fn reopen_structure(path: &Path) -> Vec<PageStructure> {
    let mut editor = open();
    let version = editor.open_file(path.to_owned()).unwrap();
    document_structure(&editor, version)
}

#[test]
fn g070_terminal_paragraph_survives_native_save_reopen_and_undo() {
    let fixture = include_bytes!(
        "../../../engine/rhwp-wrap/tests/fixtures/g070-equal-long-owned.hwpx"
    );
    let scratch = tempfile::tempdir().unwrap();
    let mut app = open();
    let seed = app.open_document(fixture).unwrap();
    let tail = Paragraph { section: 0, index: 2 };
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let bytes = if format == DocumentFormat::Hwpx {
            fixture.to_vec()
        } else {
            app.encode_document(seed, format).unwrap()
        };
        let original = scratch.path().join(format!("original.{extension}"));
        let working = scratch.path().join(format!("working.{extension}"));
        fs::write(&original, &bytes).unwrap();
        let before = app.open_file(original.clone()).unwrap();
        let original_layout = document_structure(&app, before);
        assert_eq!(original_layout.len(), 2);
        // The 나누지 않음 table, taller than the body with 쪽 영역 안으로 제한 off, stands whole at its
        // anchor on page 1 as in Hangul 2024 (12-14); the empty end paragraph opens page 2.
        assert_eq!(original_layout[0].tables.len(), 1);
        assert!(original_layout[1].tables.is_empty());
        assert_eq!(app.paragraph(before, tail).unwrap(), "");

        let edited = app.replace_text(ReplaceText {
            version: before,
            range: TextRange { paragraph: FIRST, bytes: 0..0 },
            replacement: "검증 ",
        }).unwrap();
        let edited_layout = document_structure(&app, edited);
        assert_eq!(edited_layout.len(), original_layout.len());
        assert_ne!(edited_layout[0].text, original_layout[0].text);
        assert_eq!(edited_layout[1], original_layout[1]);
        app.save_new_file(edited, working.clone()).unwrap();
        assert_eq!(reopen_structure(&working), edited_layout);

        let undone = app.undo(edited).unwrap();
        assert_eq!(app.paragraph(undone, tail).unwrap(), "");
        assert_eq!(document_structure(&app, undone), original_layout);
        app.save_document(undone).unwrap();
        assert_eq!(reopen_structure(&working), original_layout);
        assert_eq!(fs::read(original).unwrap(), bytes);
    }
}

#[test]
fn g072_hwp_memo_carrier_is_not_searchable_or_editable_body() {
    use std::io::{Cursor, Read, Write};

    let legacy = include_bytes!("fixtures/win32-point-memo.hwp");
    let legacy_hash = format!("{:x}", Sha256::digest(legacy));
    assert_eq!(legacy_hash, "573b46fab89e45244043cdec2e927a41276a6ee4d085fe3a0ec687ee0e827ce3");
    let mut editor = open();
    let legacy_version = editor.open_document(legacy).unwrap();
    let expected_memos = editor.body_memos(legacy_version).unwrap();
    assert_eq!(expected_memos.len(), 2);
    assert_eq!(expected_memos[0].author, "작성자");
    assert_eq!(expected_memos[1].author, "다른 작성자");
    assert_eq!(editor.paragraph(legacy_version, Paragraph { section: 1, index: 0 }).unwrap(), "다른구역");
    // Jueony once made a blank paragraph for the memos. Hangul 2024 makes none and shows this one
    // as a last blank line, which cannot be told from one of the user's own, so it stays (12-20).
    assert_eq!(editor.paragraph(legacy_version, Paragraph { section: 1, index: 1 }).unwrap(), "");
    assert_eq!(editor.paragraph(legacy_version, Paragraph { section: 1, index: 2 }), Err(DocumentError::InvalidRange));

    // Give the last section an ordinary editable paragraph and a genuine empty tail.
    // The HWP translator has no slots for these XML-only parameters. The memo owner,
    // command, number, and text remain in the package that becomes the HWP test input.
    let xml = include_bytes!("fixtures/win32-point-memo.hwpx");
    let mut input = zip::ZipArchive::new(Cursor::new(xml)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        let name = entry.name().to_owned();
        if name.starts_with("Contents/section") && name.ends_with(".xml") {
            let mut text = String::new();
            entry.read_to_string(&mut text).unwrap();
            let parsed = roxmltree::Document::parse(&text).unwrap();
            let variants: Vec<_> = parsed
                .descendants()
                .filter(|node| {
                    node.is_element()
                        && node.parent().is_some_and(|parent| parent.has_tag_name("parameters"))
                        && !matches!(node.attribute("name"), Some("Command" | "Number"))
                })
                .map(|node| node.range())
                .collect();
            for range in variants.into_iter().rev() {
                text.replace_range(range, "");
            }
            if name == "Contents/section1.xml" {
                let end = text.rfind("</hs:sec>").unwrap();
                text.insert_str(end, concat!(
                    r#"<hp:p id="10" paraPrIDRef="0" styleIDRef="0"><hp:run charPrIDRef="0"><hp:t>별도 본문</hp:t></hp:run></hp:p>"#,
                    r#"<hp:p id="11" paraPrIDRef="0" styleIDRef="0"><hp:run charPrIDRef="0"><hp:t/></hp:run></hp:p>"#,
                ));
            }
            output.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            output.write_all(text.as_bytes()).unwrap();
        } else {
            output.raw_copy_file(entry).unwrap();
        }
    }
    let generated = output.finish().unwrap().into_inner();
    let source_version = editor.open_document(&generated).unwrap();
    let hwp = editor
        .encode_document(source_version, DocumentFormat::Hwp)
        .unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let original = scratch.path().join("original.hwp");
    let working = scratch.path().join("working.hwp");
    fs::write(&original, &hwp).unwrap();
    let version = editor.open_file(original.clone()).unwrap();
    editor.save_new_file(version, working.clone()).unwrap();
    let unedited = fs::read(&working).unwrap();
    let version = editor.open_file(working.clone()).unwrap();
    let memos = editor.body_memos(version).unwrap();
    assert_eq!(memos, expected_memos);
    let body = Paragraph { section: 1, index: 1 };
    let empty = Paragraph { section: 1, index: 2 };
    let carrier = Paragraph { section: 1, index: 3 };
    let verify = |editor: &Jueony, version, expected| {
        assert_eq!(editor.paragraph(version, body).unwrap(), expected);
        assert_eq!(editor.paragraph(version, empty).unwrap(), "");
        assert_eq!(editor.paragraph(version, carrier), Err(DocumentError::InvalidRange));
        let found = editor.find_body_text(version, expected).unwrap();
        assert_eq!(found.ranges.len(), 1);
        assert_eq!(found.ranges[0].paragraph, body);
        for memo in &memos {
            assert!(editor.find_body_text(version, &memo.text).unwrap().ranges.is_empty());
            assert!(editor.find_body_text(version, &memo.author).unwrap().ranges.is_empty());
        }
        assert_eq!(editor.body_memos(version).unwrap(), memos);
        found.ranges.into_iter().next().unwrap()
    };
    let body_match = verify(&editor, version, "별도 본문");
    assert_eq!(
        editor
            .replace_text(ReplaceText {
                version,
                range: TextRange { paragraph: carrier, bytes: 0..0 },
                replacement: "잘못된 편집",
            }),
        Err(DocumentError::InvalidRange)
    );
    let edited = editor
        .replace_text(ReplaceText {
            version,
            range: body_match,
            replacement: "수정 본문",
        })
        .unwrap();
    verify(&editor, edited, "수정 본문");
    let structure = document_structure(&editor, edited);
    for memo in &memos {
        assert!(structure.iter().all(|page| !page.text.contains(&memo.text)));
    }
    editor.save_document(edited).unwrap();
    let mut reopened = open();
    let read = reopened.open_file(working.clone()).unwrap();
    verify(&reopened, read, "수정 본문");
    assert_eq!(document_structure(&reopened, read), structure);
    assert_eq!(fs::read(original).unwrap(), hwp);
    let saved = fs::read(working).unwrap();
    assert!(saved != unedited);
    eprintln!("G072 legacy {legacy_hash}, original {:x}, edited {:x}, structure {:x}",
        Sha256::digest(hwp), Sha256::digest(saved),
        Sha256::digest(serde_json::to_vec(&structure).unwrap()));
}

#[test]
fn g073_outer_margins_survive_disk_round_trips_without_leaking_to_caption_or_cells() {
    let fixture = include_bytes!("fixtures/g073-asymmetric-outer.hwpx");
    let source_hash = format!("{:x}", Sha256::digest(fixture));
    assert_eq!(source_hash, "4cf35b948425b1fe704b8c8414fddc4ecc6261e905da9a0ce038bce4ac02a1ef");
    let mut seed = open();
    let seed_version = seed.open_document(fixture).unwrap();
    let source_structure = document_structure(&seed, seed_version);
    let source_properties = outer_margin_properties(fixture);
    assert_eq!(source_properties.0, [617, 823, 1029, 1237]);
    assert_eq!(source_properties.1, [510, 510, 141, 141]);
    assert_eq!(source_properties.2, vec![[510, 510, 141, 141]; 9]);
    assert_eq!(source_properties.3, ["RIGHT", "8504", "850"]);

    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let scratch = tempfile::tempdir().unwrap();
        let original = scratch.path().join("original.hwpx");
        let working = scratch.path().join(format!("working.{extension}"));
        fs::write(&original, fixture).unwrap();
        let bytes = if format == DocumentFormat::Hwp {
            seed.encode_document(seed_version, format).unwrap()
        } else {
            fixture.to_vec()
        };
        fs::write(&working, &bytes).unwrap();
        let mut editor = open();
        let mut version = editor.open_file(working.clone()).unwrap();
        let expected = document_structure(&editor, version);
        assert_eq!(expected, source_structure, "{format:?} input structure");
        assert_eq!(expected.len(), 1);
        assert_eq!(expected[0].tables.len(), 1);
        assert_eq!(expected[0].cells.len(), 9);
        assert!(expected[0].text.contains("업무 추진 일정"));
        assert!(expected[0].text.contains("표 "));
        for _ in 0..2 {
            editor.save_document(version).unwrap();
            let mut reopened = open();
            version = reopened.open_file(working.clone()).unwrap();
            assert_eq!(document_structure(&reopened, version), expected, "{format:?}");
            let xml = reopened.encode_document(version, DocumentFormat::Hwpx).unwrap();
            assert_eq!(outer_margin_properties(&xml), source_properties, "{format:?}");
            editor = reopened;
        }
        assert_eq!(fs::read(original).unwrap(), fixture);
        eprintln!("{format:?}: source {source_hash}, disk {:x}, structure {:x}, properties {:x}",
            Sha256::digest(fs::read(working).unwrap()),
            Sha256::digest(serde_json::to_vec(&expected).unwrap()),
            Sha256::digest(serde_json::to_vec(&source_properties).unwrap()));
    }
}

fn outer_margin_properties(bytes: &[u8]) -> ([u32; 4], [u32; 4], Vec<[u32; 4]>, [String; 3]) {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    zip.by_name("Contents/section0.xml").unwrap().read_to_string(&mut xml).unwrap();
    let section = roxmltree::Document::parse(&xml).unwrap();
    let table = section.descendants().find(|node| node.has_tag_name("tbl")).unwrap();
    let child = |tag| table.children().find(|node| node.has_tag_name(tag)).unwrap();
    let margins = |node: roxmltree::Node<'_, '_>| {
        ["left", "right", "top", "bottom"].map(|name| node.attribute(name).unwrap().parse().unwrap())
    };
    let caption = child("caption");
    let cells = table.descendants().filter(|node| node.has_tag_name("cellMargin")).map(margins).collect();
    (margins(child("outMargin")), margins(child("inMargin")), cells,
        ["side", "width", "gap"].map(|name| caption.attribute(name).unwrap().to_owned()))
}

#[test]
fn g071_hwp_following_table_keeps_occupied_flow_after_native_cell_edit() {
    for (name, bytes, expected_hash) in [
        ("two", include_bytes!("fixtures/g071-following-two.hwp").as_slice(),
            "24a67d97f6d0a05fda6530afcba781d5114b19c76d30726d2637ffd1f3b25eb6"),
        ("long", include_bytes!("fixtures/g071-following-long.hwp").as_slice(),
            "afac22c9e279e66dbb1b398563b155b7d70077d93cadcea5389eb44da33a2c79"),
    ] {
        assert_eq!(format!("{:x}", Sha256::digest(bytes)), expected_hash);
        let scratch = tempfile::tempdir().unwrap();
        let original = scratch.path().join("legacy.hwp");
        let working = scratch.path().join("work.hwp");
        fs::write(&original, bytes).unwrap();
        fs::write(&working, bytes).unwrap();
        let mut editor = open();
        let current = editor.open_file(working.clone()).unwrap();
        let first = editor.tables(current, Paragraph { section: 0, index: 1 }).unwrap()[0];
        let second = editor.tables(current, Paragraph { section: 0, index: 2 }).unwrap()[0];
        let left = CellParagraph { table: first, row: 0, column: 0, paragraph: 0 };
        let right = CellParagraph { table: second, row: 0, column: 0, paragraph: 0 };
        let prior_left = editor.cell_paragraph(current, left).unwrap().to_owned();
        let prior_right = editor.cell_paragraph(current, right).unwrap().to_owned();
        let before = document_structure(&editor, current);
        assert_eq!(before.len(), 1);
        assert_eq!(before[0].tables.len(), 2);
        let extra = "후속 흐름 확인 ".repeat(8);
        let edited = editor.replace_cell_text(ReplaceCellText {
            version: current,
            range: CellTextRange { paragraph: left, bytes: prior_left.len()..prior_left.len() },
            replacement: &extra,
        }).unwrap().version;
        assert_eq!(editor.cell_paragraph(edited, left).unwrap(), prior_left + &extra);
        assert_eq!(editor.cell_paragraph(edited, right).unwrap(), prior_right);
        let expected = document_structure(&editor, edited);
        assert_eq!(expected.len(), 1);
        assert_eq!(expected[0].tables.len(), 2);
        let lead = expected[0].tables[0];
        let follow = expected[0].tables[1];
        assert!(lead[3] > before[0].tables[0][3], "{name}: edit must expand occupied space");
        assert!(follow[1] > before[0].tables[1][1], "{name}: the following table must move");
        assert!(follow[1] >= lead[1] + lead[3], "{name}: following table overlaps occupied flow");
        assert_eq!(fs::read(&working).unwrap(), bytes);
        editor.save_document(edited).unwrap();
        assert_eq!(reopen_structure(&working), expected, "{name}: first disk readback");
        let mut reopened = open();
        let saved = reopened.open_file(working.clone()).unwrap();
        reopened.save_document(saved).unwrap();
        assert_eq!(reopen_structure(&working), expected, "{name}: repeated disk readback");
        assert_eq!(fs::read(original).unwrap(), bytes);
        eprintln!("{name}: fixture {expected_hash}, saved {:x}, structure {:x}, first {:?}, second {:?}",
            Sha256::digest(fs::read(working).unwrap()),
            Sha256::digest(serde_json::to_vec(&expected).unwrap()), lead, follow);
    }
}

fn assert_nested_page(structure: &[PageStructure]) {
    assert_eq!(structure.len(), 2);
    assert_eq!(structure[0].tables.len(), 2);
    assert_eq!(structure[1].tables.len(), 1);
    assert!(structure[0].text.contains(NESTED_TEXT));
    assert!(!structure[1].text.contains(NESTED_TEXT));
    assert_eq!(structure[0].pictures.len(), 1);
    assert_eq!(structure[1].pictures.len(), 1);
    let [outer_x, outer_y, outer_w, outer_h] = structure[0].cells.iter()
        .find(|(_, row, column, _, _)| (*row, *column) == (1, 0))
        .map(|(_, _, _, bounds, _)| *bounds).unwrap();
    let [inner_x, inner_y, inner_w, inner_h] = structure[0].tables[1];
    assert!(inner_w > 0 && inner_h > 0);
    assert!(inner_x > outer_x && inner_y > outer_y);
    assert!(inner_x + inner_w <= outer_x + outer_w && inner_y + inner_h <= outer_y + outer_h);
}

#[test]
fn nested_table_layout_survives_disk_and_recovery_in_both_formats() {
    let dir = tempfile::tempdir().unwrap();
    let store = DraftRecovery::open(dir.path()).unwrap();
    let mut seed = open();
    let seed_version = seed.open_document(NESTED).unwrap();
    let expected = document_structure(&seed, seed_version);
    assert_nested_page(&expected);
    let fingerprint = Sha256::digest(serde_json::to_vec(&expected).unwrap());
    assert_eq!(format!("{fingerprint:x}"), NESTED_SHA256);
    eprintln!("Nested table structure SHA-256 {fingerprint:x}");

    for (format, ext, other_format, other_ext) in [
        (DocumentFormat::Hwp, "hwp", DocumentFormat::Hwpx, "hwpx"),
        (DocumentFormat::Hwpx, "hwpx", DocumentFormat::Hwp, "hwp"),
    ] {
        let source = dir.path().join(format!("nested-source.{ext}"));
        let bytes = if format == DocumentFormat::Hwpx {
            NESTED.to_vec()
        } else {
            seed.encode_document(seed_version, format).unwrap()
        };
        fs::write(&source, &bytes).unwrap();
        let mut editor = open();
        let opened = editor.open_file(source.clone()).unwrap();
        assert_eq!(editor.view_source(opened).unwrap(), (
            source.canonicalize().unwrap(), DocumentContentFingerprint::of(&bytes),
        ));
        assert_eq!(document_structure(&editor, opened), expected, "{format:?} source");
        let snapshot = DraftSnapshot::capture(&editor, opened, format).unwrap();
        let id = store.publish(None, &snapshot).unwrap();
        let restarted = DraftRecovery::open(dir.path()).unwrap();
        let restored_version = restarted.read(&id).unwrap().unwrap().restore(&mut editor).unwrap();
        assert_eq!(document_structure(&editor, restored_version), expected, "{format:?} recovery");
        assert_eq!(editor.save_document(restored_version), Err(FileError::NoFileBinding));
        assert_eq!(editor.view_source(restored_version), Err(FileError::NoFileBinding));

        for (extension, output_format) in [(ext, format), (other_ext, other_format)] {
            let target = dir.path().join(format!("{ext}-copy.{extension}"));
            let receipt = editor.save_new_file(restored_version, target.clone()).unwrap();
            assert_eq!((receipt.path, receipt.format), (target.clone(), output_format));
            let written = fs::read(&target).unwrap();
            let lock = fs::OpenOptions::new().read(true).share_mode(3).open(&target).unwrap();
            assert!(matches!(editor.save_document(restored_version), Err(FileError::PermissionDenied | FileError::WriteFailed)));
            assert_eq!(fs::read(&target).unwrap(), written);
            drop(lock);
            assert_eq!(editor.save_document(restored_version).unwrap().path, target);
            assert_eq!(editor.view_source(restored_version).unwrap(), (
                target.canonicalize().unwrap(), DocumentContentFingerprint::of(&fs::read(&target).unwrap()),
            ));
            assert_eq!(reopen_structure(&target), expected, "{}", target.display());
        }
        assert_eq!(fs::read(source).unwrap(), bytes);
        assert!(restarted.discard(&id).unwrap());
    }
}

#[test]
fn nested_table_conversion_loss_keeps_source_binding_and_target_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("nested-auto.hwpx");
    fs::write(&source, NESTED_AUTO).unwrap();
    let mut editor = open();
    let version = editor.open_file(source.clone()).unwrap();
    let binding = (source.canonicalize().unwrap(), DocumentContentFingerprint::of(NESTED_AUTO));
    assert_eq!(editor.view_source(version).unwrap(), binding);
    let expected = document_structure(&editor, version);
    assert_nested_page(&expected);
    let anchor = CellCoordinate { row: 0, column: 0 };
    let root = editor.tables(version, FIRST).unwrap()[0];
    let path = CellTablePath::new(root, &[NestedTableOwner {
        cell: CellCoordinate { row: 1, column: 0 },
        paragraph: 1,
        control: 0,
    }]).unwrap();
    let view = editor.cell_view_resolver(version).unwrap().block(&path, anchor, anchor)
        .expect("nested selection resolves in the bound document");
    assert_eq!(view.0, 0);
    assert_eq!(view.1.len(), 1);
    let find = |editor: &Jueony, version| {
        let found = editor.find_nested_cell_text(version, NESTED_TEXT).unwrap();
        assert!(!found.has_more);
        assert_eq!(found.matches.len(), 1);
        let hit = &found.matches[0];
        assert_eq!(hit.address().path.len(), 2);
        assert_eq!(editor.nested_cell_text(version, hit.address()).unwrap(), NESTED_TEXT);
        (hit.address().clone(), hit.bytes())
    };
    let match_before = find(&editor, version);

    let absent = dir.path().join("nested-auto.hwp");
    assert_eq!(editor.save_new_file(version, absent.clone()), Err(FileError::Document(DocumentError::ContentLoss)));
    assert!(!absent.exists());
    assert!(matches!(DraftSnapshot::capture(&editor, version, DocumentFormat::Hwp), Err(DocumentError::ContentLoss)));

    let occupied = dir.path().join("occupied.hwp");
    let existing = b"existing target";
    let target_hash = Sha256::digest(existing);
    fs::write(&occupied, existing).unwrap();
    assert_eq!(editor.save_new_file(version, occupied.clone()), Err(FileError::TargetExists));
    assert_eq!(Sha256::digest(fs::read(occupied).unwrap()), target_hash);
    assert_eq!(fs::read(&source).unwrap(), NESTED_AUTO);
    assert_eq!(editor.view_source(version).unwrap(), binding);
    assert_eq!(find(&editor, version), match_before);
    assert_eq!(editor.cell_view_resolver(version).unwrap().block(&path, anchor, anchor), Some(view.clone()));

    let store = DraftRecovery::open(dir.path()).unwrap();
    let snapshot = DraftSnapshot::capture(&editor, version, DocumentFormat::Hwpx).unwrap();
    let id = store.publish(None, &snapshot).unwrap();
    let mut recovery = open();
    let restored = store.read(&id).unwrap().unwrap().restore(&mut recovery).unwrap();
    assert_eq!(document_structure(&recovery, restored), expected);
    assert_eq!(find(&recovery, restored), match_before);
    assert_eq!(recovery.cell_view_resolver(restored).unwrap().block(&path, anchor, anchor), Some(view));
    assert_eq!(recovery.encode_document(restored, DocumentFormat::Hwp), Err(DocumentError::ContentLoss));

    let original_binding = editor.save_document(version).unwrap();
    assert_eq!((original_binding.path, original_binding.format), (source.clone(), DocumentFormat::Hwpx));
    assert_eq!(reopen_structure(&source), expected);
    let saved_source = fs::read(&source).unwrap();
    let copy = dir.path().join("nested-auto-copy.hwpx");
    assert_eq!(editor.save_new_file(version, copy.clone()).unwrap().path, copy);
    assert_eq!(editor.view_source(version).unwrap(), (
        copy.canonicalize().unwrap(), DocumentContentFingerprint::of(&fs::read(&copy).unwrap()),
    ));
    assert_eq!(reopen_structure(&copy), expected);
    assert_eq!(fs::read(source).unwrap(), saved_source);
}

fn assert_page_overlap(structure: &[PageStructure]) {
    assert_eq!(structure.len(), 2);
    let page = &structure[0];
    assert!(page.text.contains("경계 표 A") && page.text.contains("경계 표 B"));
    let [left, right] = page.tables.as_slice() else {
        panic!("expected two overlapping table frames on the first page: {:?}", page.tables);
    };
    let overlaps = |axis: usize| {
        left[axis].max(right[axis]) < (left[axis] + left[axis + 2]).min(right[axis] + right[axis + 2])
    };
    assert!(overlaps(0) && overlaps(1), "{left:?}, {right:?}");
    let bottom = page.size[1] + page.size[3];
    assert!(left[1] < bottom && left[1] + left[3] > bottom);
    assert!(right[1] < bottom && right[1] + right[3] > bottom);
    assert!(left[0] + left[2] <= page.size[2] && right[0] + right[2] <= page.size[2]);
    assert!(!structure[1].text.contains("경계 표"));
    assert_eq!(structure[1].tables.len(), 1);
}

#[test]
fn page_crossing_overlaps_preserve_frame_ownership_in_both_formats() {
    let mut author = open();
    let authored = author.open_document(OVERLAP).unwrap();
    let expected = document_structure(&author, authored);
    assert_page_overlap(&expected);
    let fingerprint = Sha256::digest(serde_json::to_vec(&expected).unwrap());
    assert_eq!(format!("{fingerprint:x}"), OVERLAP_SHA256);
    eprintln!("Page-crossing overlap SHA-256 {fingerprint:x}");
    assert_multipage_copy_roundtrips(OVERLAP, &expected);
}

#[test]
fn row_split_preserves_fragment_origin_and_following_body_in_both_formats() {
    let mut author = open();
    let authored = author.open_document(SPLIT_TABLE).unwrap();
    let expected = document_structure(&author, authored);
    assert_eq!(expected.len(), 2);
    assert_eq!(expected[0].text, "분할 첫 행");
    assert_eq!(expected[1].text, "분할 다음 행분할 표 뒤 본문");
    assert_eq!(expected[0].tables.len(), 1);
    assert_eq!(expected[1].tables, expected[0].tables);
    let [_, top, _, height] = expected[0].tables[0];
    assert!(top > 0 && height > 0 && top + height < expected[0].size[3]);
    let fingerprint = Sha256::digest(serde_json::to_vec(&expected).unwrap());
    assert_eq!(format!("{fingerprint:x}"), SPLIT_SHA256);
    eprintln!("Row-split structure SHA-256 {fingerprint:x}");
    assert_multipage_copy_roundtrips(SPLIT_TABLE, &expected);
}

fn assert_multipage_copy_roundtrips(hwpx: &[u8], expected: &[PageStructure]) {
    let scratch = tempfile::tempdir().unwrap();
    let store = DraftRecovery::open(scratch.path()).unwrap();
    let mut author = open();
    let authored = author.open_document(hwpx).unwrap();
    for (format, extension, other, other_extension) in [
        (DocumentFormat::Hwp, "hwp", DocumentFormat::Hwpx, "hwpx"),
        (DocumentFormat::Hwpx, "hwpx", DocumentFormat::Hwp, "hwp"),
    ] {
        let input = if format == DocumentFormat::Hwpx {
            hwpx.to_vec()
        } else {
            author.encode_document(authored, format).unwrap()
        };
        let source = scratch.path().join(format!("source.{extension}"));
        fs::write(&source, &input).unwrap();
        let mut editor = open();
        let opened = editor.open_file(source.clone()).unwrap();
        assert_eq!(document_structure(&editor, opened).as_slice(), expected, "{format:?} input");
        let snapshot = DraftSnapshot::capture(&editor, opened, format).unwrap();
        let id = store.publish(None, &snapshot).unwrap();
        let restored = DraftRecovery::open(scratch.path()).unwrap().read(&id).unwrap().unwrap()
            .restore(&mut editor).unwrap();
        assert_eq!(document_structure(&editor, restored).as_slice(), expected, "{format:?} recovery");
        assert_eq!(editor.save_document(restored), Err(FileError::NoFileBinding));

        let occupied = scratch.path().join(format!("occupied.{extension}"));
        fs::write(&occupied, &input).unwrap();
        assert_eq!(editor.save_new_file(restored, occupied.clone()), Err(FileError::TargetExists));
        for (output_format, ext) in [(format, extension), (other, other_extension)] {
            let target = scratch.path().join(format!("copy-{extension}.{ext}"));
            assert_eq!(editor.save_new_file(restored, target.clone()).unwrap().format, output_format);
            assert_eq!(editor.save_document(restored).unwrap().path, target);
            assert_eq!(reopen_structure(&target).as_slice(), expected, "{format:?} to {output_format:?}");
        }
        assert_eq!(fs::read(source).unwrap(), input);
        assert_eq!(fs::read(occupied).unwrap(), input);
    }
}

#[test]
fn page_crossing_overlap_with_metadata_loss_keeps_the_source_and_existing_target() {
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join("overlap-auto.hwpx");
    let target = scratch.path().join("overlap-auto.hwp");
    fs::write(&source, OVERLAP_AUTO).unwrap();
    let source_hash = Sha256::digest(OVERLAP_AUTO);
    let mut editor = open();
    let opened = editor.open_file(source.clone()).unwrap();
    let expected = document_structure(&editor, opened);
    assert_page_overlap(&expected);
    assert_eq!(editor.save_new_file(opened, target.clone()), Err(FileError::Document(DocumentError::ContentLoss)));
    assert!(!target.exists());
    assert!(matches!(DraftSnapshot::capture(&editor, opened, DocumentFormat::Hwp), Err(DocumentError::ContentLoss)));

    let existing = b"existing target bytes";
    fs::write(&target, existing).unwrap();
    assert_eq!(editor.save_new_file(opened, target.clone()), Err(FileError::TargetExists));
    assert_eq!(editor.view_source(opened).unwrap(), (
        source.canonicalize().unwrap(), DocumentContentFingerprint::of(OVERLAP_AUTO),
    ));
    let snapshot = DraftSnapshot::capture(&editor, opened, DocumentFormat::Hwpx).unwrap();
    let store = DraftRecovery::open(scratch.path()).unwrap();
    let id = store.publish(None, &snapshot).unwrap();
    let restored = store.read(&id).unwrap().unwrap().restore(&mut editor).unwrap();
    assert_eq!(document_structure(&editor, restored), expected);
    let copy = scratch.path().join("overlap-retry.hwpx");
    editor.save_new_file(restored, copy.clone()).unwrap();
    assert_eq!(editor.save_document(restored).unwrap().path, copy);
    assert_eq!(reopen_structure(&copy), expected);
    assert_eq!(Sha256::digest(fs::read(source).unwrap()), source_hash);
    assert_eq!(Sha256::digest(fs::read(target).unwrap()), Sha256::digest(existing));
}

#[test]
fn intersecting_hwp_bound_save_and_save_as_keep_page_owners() {
    let scratch = tempfile::tempdir().unwrap();
    let mut author = open();
    let seed = author.open_document(OVERLAP).unwrap();
    let bytes = author.encode_document(seed, DocumentFormat::Hwp).unwrap();
    let source = scratch.path().join("intersecting.hwp");
    let copy = scratch.path().join("intersecting-copy.hwp");
    fs::write(&source, &bytes).unwrap();
    let mut editor = open();
    let version = editor.open_file(source.clone()).unwrap();
    let expected = document_structure(&editor, version);
    assert_page_overlap(&expected);
    assert_eq!(editor.save_document(version).unwrap().path, source);
    let saved = fs::read(&source).unwrap();
    assert_eq!(reopen_structure(&source), expected);
    assert_eq!(editor.save_new_file(version, copy.clone()).unwrap().path, copy);
    assert_eq!(fs::read(&source).unwrap(), saved);
    assert_eq!(fs::read(&copy).unwrap(), saved);
    assert_eq!(reopen_structure(&copy), expected);
    println!("intersecting HWP frames (hundredths of DIP): {:?}; saved SHA-256 {:x}",
        expected[0].tables, Sha256::digest(&saved));
}
