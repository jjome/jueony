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
