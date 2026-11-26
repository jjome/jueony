use std::{fs, path::PathBuf};

use rhwp::{
    DocumentCore,
    renderer::render_tree::{CaptionControlKind, CaptionOwner, RenderNode, RenderNodeType},
};
use rhwp_wrap::{DocumentFormat, open_document};
use sha2::{Digest, Sha256};

#[derive(Debug, PartialEq, Eq)]
struct Line {
    paragraph: Option<usize>,
    index: Option<u32>,
    vpos: Option<i32>,
    caption: Option<CaptionOwner>,
    origin: [i64; 2],
    runs: Vec<(Option<usize>, String)>,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Layout {
    root: Vec<Line>,
    captions: Vec<Line>,
    tables: Vec<(usize, usize, [i64; 4])>,
}

// Hundredths of a page DIP, with raw HWPUNIT origins compared separately.
fn position(value: f64) -> i64 {
    assert!(value.is_finite());
    (value * 100.0).round() as i64
}

fn collect(node: &RenderNode, layout: &mut Layout, direct: bool) {
    match &node.node_type {
        RenderNodeType::Table(table) if table.cell_context.is_none() => {
            layout.tables.push((table.para_index.unwrap(), table.control_index.unwrap(), [
                position(node.bbox.x), position(node.bbox.y),
                position(node.bbox.width), position(node.bbox.height),
            ]));
        }
        RenderNodeType::TextLine(line) if line.caption_owner.is_some()
            || (direct && line.para_index == Some(3)) =>
        {
            let sample = Line {
                paragraph: line.para_index,
                index: line.line_index,
                vpos: line.vpos,
                caption: line.caption_owner,
                origin: [position(node.bbox.x), position(node.bbox.y)],
                runs: node.children.iter().filter_map(|child| match &child.node_type {
                    RenderNodeType::TextRun(run) => Some((run.char_start, run.text.clone())),
                    _ => None,
                }).collect(),
            };
            if sample.caption.is_some() {
                layout.captions.push(sample);
            } else {
                layout.root.push(sample);
            }
        }
        _ => {}
    }
    let direct = direct && matches!(node.node_type,
        RenderNodeType::Page(_) | RenderNodeType::Body { .. } | RenderNodeType::Column(_));
    for child in &node.children {
        collect(child, layout, direct);
    }
}

fn snapshot(bytes: &[u8], line_count: usize, first_vpos: i32) -> Layout {
    let document = DocumentCore::from_bytes(bytes).unwrap();
    assert_eq!(document.page_count(), 1);
    let paragraphs = &document.document().sections[0].paragraphs;
    let paragraph = &paragraphs[3];
    let mut layout = Layout::default();
    collect(&document.build_page_render_tree(0).unwrap().root, &mut layout, true);
    assert_eq!(layout.tables.len(), 2);
    assert_eq!(layout.tables.iter().map(|table| table.0).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(layout.root.len(), line_count);
    assert_eq!(paragraph.line_segs.len(), line_count);
    let mut text = String::new();
    let mut scalar = 0;
    for (index, (line, segment)) in layout.root.iter().zip(&paragraph.line_segs).enumerate() {
        let vpos = first_vpos + 1600 * index as i32;
        assert_eq!(segment.vertical_pos, vpos);
        assert_eq!((line.index, line.vpos), (Some(index as u32), Some(vpos)));
        assert_eq!(paragraph.line_seg_text_start(index), text.encode_utf16().count() as u32);
        for (start, run) in &line.runs {
            assert_eq!(*start, Some(scalar));
            text.push_str(run);
            scalar += run.chars().count();
        }
    }
    assert_eq!(text, paragraph.text);
    assert_eq!(layout.captions.is_empty(), line_count == 15);
    for line in &layout.captions {
        let owner = line.caption.unwrap();
        assert_eq!((owner.sec_idx, owner.para_idx, owner.control_idx), (0, 2, 0));
        assert_eq!(owner.control_kind, CaptionControlKind::Table);
        assert_ne!(line.origin, layout.root[0].origin);
    }
    layout
}

#[test]
#[ignore = "requires G105_SYNTHETIC_CORPUS, the verified overlap-body-native review corpus"]
fn prepared_overlap_body_and_caption_keep_origins_after_repeated_hwp_save() {
    let corpus = PathBuf::from(std::env::var_os("G105_SYNTHETIC_CORPUS").unwrap());
    let output = PathBuf::from(std::env::var_os("G105_OUTPUT").unwrap());
    for (name, count, vpos, digest) in [
        ("multiline", 15, 12677, "7efc35816157338223ac3a7e2a0df61a572e56a55affbf47f3010f845e6ab524"),
        ("caption-multiline", 7, 14527, "8fa62ef0ff3711ff814773d8d361dffd947d34fa62cbc3b2cdfd12afc304ee61"),
    ] {
        let input = corpus.join(format!("{name}.hwp"));
        let original = fs::read(&input).unwrap();
        let hash: String = Sha256::digest(&original).iter().map(|byte| format!("{byte:02x}")).collect();
        assert_eq!(hash, digest);
        let before = snapshot(&original, count, vpos);
        let mut bytes = original.clone();
        for pass in 1..=2 {
            let document = open_document(&bytes).unwrap();
            bytes = document.encode(DocumentFormat::Hwp).unwrap();
            fs::write(output.join(format!("{name}-{pass}.hwp")), &bytes).unwrap();
            assert_eq!(snapshot(&bytes, count, vpos), before, "{name} save {pass}");
            assert!(bytes == original, "{name} save {pass} changed the prepared HWP payload");
        }
        assert_eq!(fs::read(input).unwrap(), original);
        println!("{name}: {} lines, root origin {:?}, tables {:?}, caption origins {:?}",
            before.root.len(), before.root[0].origin, before.tables,
            before.captions.iter().map(|line| line.origin).collect::<Vec<_>>());
    }
}

#[test]
fn captioned_multiline_tail_and_signed_second_table_offset_survive_hwp_encoding() {
    use rhwp::model::control::Control;
    use rhwp_wrap::{BodyParagraph, DocumentEdit, TextRange};

    let mut second_origins = Vec::new();
    for (bytes, offset) in [
        (include_bytes!("fixtures/g105-g106-caption-positive.hwp").as_slice(), 1000_i32),
        (include_bytes!("fixtures/g105-g106-caption-negative.hwp").as_slice(), -1000_i32),
    ] {
        let check = |bytes: &[u8]| {
            let core = DocumentCore::from_bytes(bytes).unwrap();
            let host = &core.document().sections[0].paragraphs[2];
            let [Control::Table(table)] = host.controls.as_slice() else { panic!("second whole-table owner") };
            assert_eq!(table.common.vertical_offset as i32, offset);
            assert!(table.common.allow_overlap);
            assert_eq!(host.line_segs[0].vertical_pos, 7947);
            assert_eq!(table.caption.as_ref().unwrap().paragraphs[0].text, "표  ");
            snapshot(bytes, 7, 14527)
        };
        let before = check(bytes);
        second_origins.push(before.tables[1].2[1]);
        let mut document = open_document(bytes).unwrap();
        assert_eq!(document.encode(DocumentFormat::Hwp).unwrap(), bytes);
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph, bytes: 0.."앞".len() },
            replacement: "가",
        }).unwrap();
        let edited = document.encode(DocumentFormat::Hwp).unwrap();
        assert_ne!(&edited, bytes);
        assert_eq!(check(&edited), before);
        let reopened = open_document(&edited).unwrap();
        assert_eq!(reopened.paragraph_text(paragraph).unwrap(), "가 본문");
        assert_eq!(reopened.encode(DocumentFormat::Hwp).unwrap(), edited);
        println!("offset {offset:+}: second frame Y {}, caption {:?}, seven original body lines",
            before.tables[1].2[1], before.captions[0].origin);
    }
    assert!(second_origins[0] > second_origins[1]);
}

#[test]
fn n001_caption_direction_matrix_preserves_same_format_ownership() {
    use rhwp::model::{control::Control, shape::CaptionDirection};
    use rhwp::{
        model::document::Document,
        serializer::{SerializeError, serialize_hwp, serialize_hwpx},
    };
    use rhwp_wrap::{BodyParagraph, DocumentEdit, TextRange};

    type SerializeFixture = fn(&Document) -> Result<Vec<u8>, SerializeError>;
    let source = DocumentCore::from_bytes(include_bytes!("fixtures/g105-g106-caption-positive.hwp"))
        .unwrap();
    let matrix = std::env::var_os("N001_MATRIX_DIR").map(PathBuf::from);
    for (name, direction) in [
        ("above", CaptionDirection::Top),
        ("below", CaptionDirection::Bottom),
        ("right", CaptionDirection::Right),
    ] {
        let mut authored = source.document().clone();
        let Control::Table(table) = &mut authored.sections[0].paragraphs[2].controls[0] else {
            panic!("captioned table owner");
        };
        let caption = table.caption.as_mut().unwrap();
        caption.direction = direction;
        // Side captions need an explicit nonzero width.
        if direction == CaptionDirection::Right {
            caption.width = 6000;
        }
        for (extension, format, serialize) in [
            ("hwp", DocumentFormat::Hwp, serialize_hwp as SerializeFixture),
            ("hwpx", DocumentFormat::Hwpx, serialize_hwpx as SerializeFixture),
        ] {
            let observe = |bytes: &[u8]| {
                let core = DocumentCore::from_bytes(bytes).unwrap();
                assert_eq!(core.page_count(), 1, "{name}.{extension}");
                let paragraphs = &core.document().sections[0].paragraphs;
                let Control::Table(table) = &paragraphs[2].controls[0] else {
                    panic!("{name}.{extension}: caption lost its table");
                };
                assert!(table.common.allow_overlap);
                assert_eq!(table.caption.as_ref().unwrap().direction, direction, "{name}.{extension}");
                let mut layout = Layout::default();
                collect(&core.build_page_render_tree(0).unwrap().root, &mut layout, true);
                let table_owners: Vec<_> = layout.tables.iter().map(|table| (table.0, table.1)).collect();
                assert_eq!(table_owners, [(1, 0), (2, 0)], "{name}.{extension}");
                assert_eq!(layout.captions.len(), 1);
                let owner = layout.captions[0].caption.unwrap();
                assert_eq!(
                    (owner.sec_idx, owner.para_idx, owner.control_idx, owner.control_kind),
                    (0, 2, 0, CaptionControlKind::Table),
                );
                assert!(layout.root.len() >= 2);
                let mut text = String::new();
                let mut starts = Vec::new();
                let mut scalar = 0;
                for (index, line) in layout.root.iter().enumerate() {
                    let utf16_start = text.encode_utf16().count() as u32;
                    if format == DocumentFormat::Hwp {
                        assert_eq!(paragraphs[3].line_seg_text_start(index), utf16_start);
                    }
                    starts.push(utf16_start);
                    for (start, run) in &line.runs {
                        assert_eq!(*start, Some(scalar));
                        text.push_str(run);
                        scalar += run.chars().count();
                    }
                }
                assert_eq!(text, paragraphs[3].text);
                (layout, starts, text)
            };

            let input = serialize(&authored).unwrap();
            let before = observe(&input);
            let mut open = open_document(&input).unwrap();
            let paragraph = BodyParagraph { section: 0, paragraph: 0 };
            open.apply(DocumentEdit::ReplaceText {
                range: TextRange { paragraph, bytes: 0.."앞".len() },
                replacement: "가",
            }).unwrap();
            let edited = open.encode(format).unwrap();
            assert_eq!(observe(&edited), before, "{name}.{extension}");
            assert_eq!(open_document(&edited).unwrap().paragraph_text(paragraph), Ok("가 본문"));
            if let Some(matrix) = &matrix {
                fs::write(matrix.join(format!("{name}.{extension}")), &input).unwrap();
                fs::write(matrix.join(format!("{name}-edited.{extension}")), &edited).unwrap();
            }
            let hex_digest = |bytes: &[u8]| -> String {
                Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
            };
            eprintln!(
                "{name}.{extension}: UTF-16 starts {:?}, last table {:?}, caption {:?}, input {}, edited {}",
                before.1, before.0.tables[1].2, before.0.captions[0].origin,
                hex_digest(&input), hex_digest(&edited),
            );
        }
    }
}

#[test]
fn g106_left_caption_positive_offset_round_trips_with_its_owner() {
    use rhwp::{
        model::{control::Control, document::Document, shape::CaptionDirection},
        serializer::{serialize_hwp, serialize_hwpx, SerializeError},
    };
    use rhwp_wrap::{BodyParagraph, DocumentEdit, TextRange};

    let original = include_bytes!("fixtures/g105-g106-caption-positive.hwp");
    let source = DocumentCore::from_bytes(original).unwrap();
    let mut authored = source.document().clone();
    let Control::Table(table) = &mut authored.sections[0].paragraphs[2].controls[0] else {
        panic!("following table");
    };
    let caption = table.caption.as_mut().unwrap();
    caption.direction = CaptionDirection::Left;
    caption.width = 6000;

    let observe = |bytes: &[u8], expected_offset: u32| {
        let core = DocumentCore::from_bytes(bytes).unwrap();
        assert_eq!(core.page_count(), 1);
        let paragraphs = &core.document().sections[0].paragraphs;
        let Control::Table(table) = &paragraphs[2].controls[0] else {
            panic!("following table");
        };
        if table.common.vertical_offset != expected_offset {
            return Err(table.common.vertical_offset);
        }
        assert!(table.common.allow_overlap);
        assert_eq!(table.caption.as_ref().unwrap().direction, CaptionDirection::Left);
        let mut layout = Layout::default();
        collect(&core.build_page_render_tree(0).unwrap().root, &mut layout, true);
        assert_eq!(layout.tables.iter().map(|t| (t.0, t.1)).collect::<Vec<_>>(), [(1, 0), (2, 0)]);
        let [caption] = layout.captions.as_slice() else { panic!("one caption") };
        let owner = caption.caption.unwrap();
        assert_eq!((owner.sec_idx, owner.para_idx, owner.control_idx), (0, 2, 0));
        assert_eq!(owner.control_kind, CaptionControlKind::Table);
        assert!(caption.origin[0] < layout.tables[1].2[0]);
        assert!(layout.root.len() >= 2);
        let mut tail = String::new();
        for line in &layout.root {
            for (start, run) in &line.runs {
                assert_eq!(*start, Some(tail.chars().count()));
                tail.push_str(run);
            }
        }
        assert_eq!(tail, paragraphs[3].text);
        let cell_text: Vec<_> = paragraphs[1..=2].iter().map(|host| {
            let [Control::Table(table)] = host.controls.as_slice() else { panic!("single table host") };
            table.cells.iter().map(|cell| {
                let text: Vec<_> = cell.paragraphs.iter().map(|p| p.text.clone()).collect();
                (cell.row, cell.col, text)
            }).collect::<Vec<_>>()
        }).collect();
        Ok((layout, cell_text))
    };

    type SerializeFixture = fn(&Document) -> Result<Vec<u8>, SerializeError>;
    for (format, serialize) in [
        (DocumentFormat::Hwp, serialize_hwp as SerializeFixture),
        (DocumentFormat::Hwpx, serialize_hwpx as SerializeFixture),
    ] {
        let input = serialize(&authored).unwrap();
        let untouched = input.clone();
        let before = observe(&input, 1000).unwrap();
        let mut zero = authored.clone();
        let Control::Table(table) = &mut zero.sections[0].paragraphs[2].controls[0] else { unreachable!() };
        table.common.vertical_offset = 0;
        let wrong = serialize(&zero).unwrap();
        assert_eq!(observe(&wrong, 1000), Err(0));
        let zero = observe(&wrong, 0).unwrap();
        assert_eq!(before.0.tables[0], zero.0.tables[0]);
        assert_eq!(before.1, zero.1);
        assert!(before.0.tables[1].2[1] > zero.0.tables[1].2[1]);
        let target = BodyParagraph { section: 0, paragraph: 0 };
        let mut opened = open_document(&input).unwrap();
        opened.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: target, bytes: 0.."앞".len() },
            replacement: "가",
        }).unwrap();
        let saved = opened.encode(format).unwrap();
        let reopened = open_document(&saved).unwrap();
        assert_eq!(reopened.paragraph_text(target), Ok("가 본문"));
        assert_eq!(observe(&saved, 1000).unwrap(), before);
        assert_eq!(observe(&reopened.encode(format).unwrap(), 1000).unwrap(), before);
        assert_eq!(input, untouched);
        println!("{format:?}: following table Y {} -> {} hundredths of a DIP, caption owner (0, 2, 0)",
            zero.0.tables[1].2[1], before.0.tables[1].2[1]);
    }
}
