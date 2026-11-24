#![cfg(windows)]

use jueony_editor_native::{DocumentError, DocumentVersion, FileError, Jueony, open};
use roxmltree::Document;
use sha2::{Digest, Sha256};
use std::{fs, io::{Cursor, Read, Write}, path::PathBuf, process::Command};

const TABLE: &[u8] = include_bytes!("fixtures/g073-asymmetric-outer.hwpx");

#[test]
fn n002_lock_latin_units_and_table_placement_survive_both_directions() {
    for (unit, locked, flow, overlap) in [
        ("KEEP_WORD", false, false, false),
        ("HYPHENATION", true, true, false),
        ("BREAK_WORD", true, false, true),
        ("KEEP_WORD", false, true, true),
    ] {
        let header = format!(r#"breakLatinWord="{unit}""#);
        let lock = format!(r#"lock="{}""#, u8::from(locked));
        let placement = format!(r#"flowWithText="{}" allowOverlap="{}""#, u8::from(flow), u8::from(overlap));
        let source = patch_fixture(|name, xml| match name {
            "Contents/header.xml" => xml.replace(r#"breakLatinWord="KEEP_WORD""#, &header),
            "Contents/section0.xml" => xml
                .replacen(r#"lock="0""#, &lock, 1)
                .replacen(r#"flowWithText="0" allowOverlap="0""#, &placement, 1)
                .replacen("업무 추진 일정", "Independent conversion validation", 1),
            _ => xml.to_owned(),
        });
        let expected = (unit, u8::from(locked), u8::from(flow), u8::from(overlap));
        let verify = |bytes: &[u8]| {
            let header = read_xml(bytes, "Contents/header.xml");
            let header = Document::parse(&header).unwrap();
            let paragraph = header.descendants()
                .find(|node| node.has_tag_name("paraPr") && node.attribute("id") == Some("0")).unwrap();
            let word_break = paragraph.descendants().find(|node| node.has_tag_name("breakSetting")).unwrap();
            let section = read_xml(bytes, "Contents/section0.xml");
            let section = Document::parse(&section).unwrap();
            let table = section.descendants().find(|node| node.has_tag_name("tbl")).unwrap();
            let position = table.children().find(|node| node.has_tag_name("pos")).unwrap();
            assert_eq!((
                word_break.attribute("breakLatinWord").unwrap(),
                table.attribute("lock").unwrap().parse::<u8>().unwrap(),
                position.attribute("flowWithText").unwrap().parse::<u8>().unwrap(),
                position.attribute("allowOverlap").unwrap().parse::<u8>().unwrap(),
            ), expected);
        };
        verify(&source);
        let converted = convert_and_reopen(&source, &format!("{unit}-{locked}-{flow}-{overlap}"));
        verify(&converted);
    }
}

#[test]
fn n002_cell_memo_owner_survives_and_unrepresentable_parameter_refuses_atomically() {
    // The historical fixture used Command and Number for a memo whose owner is
    // the first cell. Keep the owning paragraph distinct from its memo story.
    let marker = "<hp:t>구분</hp:t>";
    let memo = concat!(
        r#"<hp:ctrl><hp:fieldBegin id="102" type="MEMO" name="" editable="1" dirty="1" fieldid="202">"#,
        r#"<hp:parameters cnt="2" name=""><hp:stringParam name="Command">MEMO/65535/2/0/0/reviewer/\;;</hp:stringParam>"#,
        r#"<hp:integerParam name="Number">2</hp:integerParam></hp:parameters>"#,
        r#"<hp:subList id="" textDirection="HORIZONTAL" lineWrap="BREAK" vertAlign="TOP" linkListIDRef="0" linkListNextIDRef="0" textWidth="0" textHeight="0" hasTextRef="0" hasNumRef="0">"#,
        r#"<hp:p id="0" paraPrIDRef="0" styleIDRef="0"><hp:run charPrIDRef="0"><hp:t>Cell memo</hp:t></hp:run></hp:p>"#,
        r#"</hp:subList></hp:fieldBegin></hp:ctrl><hp:t>구분</hp:t><hp:ctrl><hp:fieldEnd beginIDRef="102" fieldid="202"/></hp:ctrl>"#,
    );
    let make = |extra| patch_fixture(|name, xml| {
        if name != "Contents/section0.xml" { return xml.to_owned(); }
        assert_eq!(xml.matches(marker).count(), 1);
        let result = xml.replace(marker, memo);
        if extra {
            result.replace(r#"<hp:parameters cnt="2" name="">"#, r#"<hp:parameters cnt="3" name=""><hp:stringParam name="Author">display reviewer</hp:stringParam>"#)
        } else {
            result
        }
    });
    let source = make(false);
    let back = convert_and_reopen(&source, "cell-memo");
    assert_cell_memo(&source, None);
    assert_cell_memo(&back, Some("reviewer"));

    let rejected = make(true);
    assert_cell_memo(&rejected, Some("display reviewer"));
    let scratch = tempfile::tempdir().unwrap();
    let original = scratch.path().join("cell-memo-extra.hwpx");
    let target = scratch.path().join("absent.hwp");
    let existing = scratch.path().join("existing.hwp");
    let copy = scratch.path().join("accepted.hwpx");
    fs::write(&original, &rejected).unwrap();
    fs::write(&existing, b"occupied target").unwrap();
    let mut editor = open();
    let version = editor.open_file(original.clone()).unwrap();
    let binding = editor.view_source(version).unwrap();
    let before = layout_digest(&editor, version);
    assert_eq!(editor.save_new_file(version, target.clone()), Err(FileError::Document(DocumentError::ContentLoss)));
    assert_eq!(editor.save_new_file(version, existing.clone()), Err(FileError::TargetExists));
    for (path, error) in [(&target, "ContentLoss"), (&existing, "TargetExists")] {
        let cli = Command::new(env!("CARGO_BIN_EXE_jueony-doc")).arg("convert")
            .args([&original, path]).output().unwrap();
        assert!(!cli.status.success());
        assert!(String::from_utf8_lossy(&cli.stderr).contains(error));
    }
    assert!(!target.exists());
    assert_eq!(fs::read(&existing).unwrap(), b"occupied target");
    assert!(fs::read(&original).unwrap() == rejected);
    assert_eq!(editor.view_source(version).unwrap(), binding);
    assert_eq!(layout_digest(&editor, version), before);
    editor.save_new_file(version, copy.clone()).unwrap();
    let mut reader = open();
    let saved = reader.open_file(copy.clone()).unwrap();
    assert_eq!(layout_digest(&reader, saved), before);
    let saved = fs::read(copy).unwrap();
    assert_cell_memo(&saved, Some("display reviewer"));
    eprintln!("N002 rejected cell memo input {:x}, same-format output {:x}, layout {before:?}",
        Sha256::digest(rejected), Sha256::digest(saved));
}

fn assert_cell_memo(bytes: &[u8], author_parameter: Option<&str>) {
    let xml = read_xml(bytes, "Contents/section0.xml");
    let doc = Document::parse(&xml).unwrap();
    let mut memos = doc.descendants().filter(|node| {
        node.has_tag_name("fieldBegin") && node.attribute("type") == Some("MEMO")
    });
    let field = memos.next().unwrap();
    assert!(memos.next().is_none());
    let cell = field.ancestors().find(|node| node.has_tag_name("tc")).unwrap();
    let address = cell.children().find(|node| node.has_tag_name("cellAddr")).unwrap();
    assert_eq!((address.attribute("rowAddr"), address.attribute("colAddr")), (Some("0"), Some("0")));
    assert!(field.descendants().any(|node| node.has_tag_name("t") && node.text() == Some("Cell memo")));
    assert!(field.descendants().any(|node| node.attribute("name") == Some("Command")
        && node.text().is_some_and(|text| text.contains("/reviewer/"))));
    assert!(field.descendants().any(|node| node.attribute("name") == Some("Number")
        && node.text() == Some("2")));
    assert_eq!(
        field.descendants().find(|node| node.attribute("name") == Some("Author")).and_then(|node| node.text()),
        author_parameter
    );
}

fn patch_fixture(patch: impl Fn(&str, &str) -> String) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(TABLE)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        let name = entry.name().to_owned();
        if matches!(name.as_str(), "Contents/section0.xml" | "Contents/header.xml") {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            output.start_file(&name, zip::write::SimpleFileOptions::default()).unwrap();
            output.write_all(patch(&name, &xml).as_bytes()).unwrap();
        } else {
            output.raw_copy_file(entry).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

fn read_xml(bytes: &[u8], name: &str) -> String {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    archive.by_name(name).unwrap().read_to_string(&mut xml).unwrap();
    xml
}

fn convert_and_reopen(source: &[u8], case: &str) -> Vec<u8> {
    let scratch = tempfile::tempdir().unwrap();
    let original = scratch.path().join("source.hwpx");
    let binary = scratch.path().join("converted.hwp");
    let roundtrip = scratch.path().join("reopened.hwpx");
    fs::write(&original, source).unwrap();
    let mut editor = open();
    let input = editor.open_file(original.clone()).unwrap();
    let layout = layout_digest(&editor, input);
    editor.save_new_file(input, binary.clone()).unwrap_or_else(|error| panic!("{case}: {error:?}"));
    let hwp_bytes = fs::read(&binary).unwrap();
    let mut reopened = open();
    let hwp = reopened.open_file(binary.clone()).unwrap();
    assert_eq!(layout_digest(&reopened, hwp), layout, "{case}: HWP layout");
    reopened.save_new_file(hwp, roundtrip.clone()).unwrap();
    assert!(fs::read(&binary).unwrap() == hwp_bytes);
    let hwpx_bytes = fs::read(&roundtrip).unwrap();
    let mut final_reader = open();
    let hwpx = final_reader.open_file(roundtrip).unwrap();
    assert_eq!(layout_digest(&final_reader, hwpx), layout, "{case}: HWPX layout");
    assert!(fs::read(original).unwrap() == source);
    eprintln!("N002 {case}: original {:x}, HWP {:x}, HWPX {:x}, layout {layout:?}",
        Sha256::digest(source), Sha256::digest(hwp_bytes), Sha256::digest(&hwpx_bytes));
    hwpx_bytes
}

#[test]
#[ignore = "requires the local N002 corpus in JUEONY_N002_CORPUS"]
fn edited_public_corpus_preserves_or_refuses_cross_format_saves() {
    let corpus = PathBuf::from(std::env::var_os("JUEONY_N002_CORPUS").unwrap());
    let cli = env!("CARGO_BIN_EXE_jueony-doc");
    for (name, extension, digest, rejected) in [
        ("mcst-bid-2026-edited.hwp", "hwpx", "a354c18d2bd6c8d24a2bd89c40282ae19b98726f439a9b115b1a7461a0bcb5a9", false),
        ("python-hwpx-0-edited.hwpx", "hwp", "101a17ae82d66ca75e6ac6a3b73ff8de08afb228499a25a97eeb78c965c5bfd3", false),
        ("python-hwpx-1-edited.hwpx", "hwp", "12512039d613f7455aef135a46ce48e0bd92d6ceb8af377439551461b605ba9a", true),
        ("python-hwpx-3-edited.hwpx", "hwp", "ca8e587d81a4685dd859188b6abfa312aeae8bc85271a2c0b3609c77d0b7010f", true),
    ] {
        let scratch = tempfile::tempdir().unwrap();
        let input = corpus.join(name);
        let source = scratch.path().join(name);
        let original = fs::read(&input).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(&original)), digest);
        fs::write(&source, &original).unwrap();
        let domain_target = scratch.path().join(format!("domain.{extension}"));
        let cli_target = scratch.path().join(format!("cli.{extension}"));
        let existing = scratch.path().join(format!("existing.{extension}"));
        fs::write(&existing, b"occupied target").unwrap();
        let mut editor = open();
        let version = editor.open_file(source.clone()).unwrap();
        let source_binding = editor.view_source(version).unwrap();
        assert_eq!(editor.save_new_file(version, existing.clone()), Err(FileError::TargetExists));
        let result = editor.save_new_file(version, domain_target.clone());
        let cli_result = Command::new(cli).arg("convert").args([&source, &cli_target]).output().unwrap();
        assert_eq!(cli_result.status.success(), !rejected, "{name}");
        if rejected {
            assert_eq!(result, Err(FileError::Document(DocumentError::ContentLoss)), "{name}");
            assert!(String::from_utf8_lossy(&cli_result.stderr).contains("ContentLoss"));
            assert!(!domain_target.exists() && !cli_target.exists());
            assert_eq!(editor.view_source(version).unwrap(), source_binding);
            let same_format = scratch.path().join("supported.hwpx");
            let layout = layout_digest(&editor, version);
            editor.save_new_file(version, same_format.clone()).unwrap();
            let mut reopened = open();
            let saved = reopened.open_file(same_format.clone()).unwrap();
            assert_eq!(layout_digest(&reopened, saved), layout, "{name}");
            let same_bytes = fs::read(same_format).unwrap();
            assert!(same_bytes == original, "{name}: same-format copy changed the source payload");
            eprintln!("{name}: {digest}, ContentLoss, same-format layout {layout:?}, HWPX {:x}",
                Sha256::digest(same_bytes));
        } else {
            assert_eq!(result.unwrap().path, domain_target);
            let mut reader = open();
            let domain_version = reader.open_file(domain_target.clone()).unwrap();
            let cli_version = reader.open_file(cli_target.clone()).unwrap();
            let input_layout = layout_digest(&editor, version);
            let output_layout = layout_digest(&reader, domain_version);
            assert_eq!(input_layout, output_layout, "{name}");
            assert_eq!(layout_digest(&reader, cli_version), output_layout, "{name}");
            eprintln!("{name}: {digest}, layout {input_layout:?} -> {output_layout:?}, domain {:x}, CLI {:x}",
                Sha256::digest(fs::read(domain_target).unwrap()), Sha256::digest(fs::read(cli_target).unwrap()));
        }
        let occupied = Command::new(cli).arg("convert").args([&source, &existing]).output().unwrap();
        assert!(!occupied.status.success());
        assert!(String::from_utf8_lossy(&occupied.stderr).contains("TargetExists"));
        assert_eq!(fs::read(existing).unwrap(), b"occupied target");
        assert_eq!(fs::read(source).unwrap(), original);
        assert_eq!(fs::read(input).unwrap(), original);
    }
}

fn layout_digest(editor: &Jueony, version: DocumentVersion) -> (u32, String) {
    let pages = editor.page_layout(version, 0..0).unwrap().total_pages;
    let mut hash = Sha256::new();
    for page in 0..pages {
        let layout = editor.page_layout(version, page..page + 1).unwrap();
        hash.update(format!("{layout:?}").as_bytes());
    }
    (pages, format!("{:x}", hash.finalize()))
}
