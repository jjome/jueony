use rhwp::{DocumentCore, model::control::Control, renderer::render_tree::{RenderNode, RenderNodeType}};
use rhwp_wrap::{BodyParagraph, DocumentEdit, DocumentFormat, TextRange, open_document};

fn line(node: &RenderNode, root: bool, hits: &mut Vec<(f64,f64,String)>) {
    if let RenderNodeType::TextLine(value) = &node.node_type {
        if root && value.para_index == Some(3) {
            let text = node.children.iter().filter_map(|child| match &child.node_type {
                RenderNodeType::TextRun(run) => Some(run.text.as_str()), _ => None,
            }).collect();
            hits.push((node.bbox.x, node.bbox.y, text));
        }
    }
    let root = root && matches!(node.node_type, RenderNodeType::Page(_) | RenderNodeType::Body { .. } | RenderNodeType::Column(_));
    for child in &node.children { line(child, root, hits); }
}

#[test]
fn single_root_line_keeps_origin_and_distinct_cell_owner() {
    for (bytes, text, vpos, superscript, cell) in [
        (include_bytes!("fixtures/g096-superscript.hwp").as_slice(), "뒤 본문 간격 보존", 12677, true, false),
        (include_bytes!("fixtures/g096-unicode.hwp").as_slice(), "Latin 한글 😀 café", 12677, false, false),
        (include_bytes!("fixtures/g096-cell-address.hwp").as_slice(), "뒤 본문 간격 보존", 19077, false, true),
    ] {
        let check = |bytes: &[u8]| {
            let core = DocumentCore::from_bytes(bytes).unwrap();
            assert_eq!(core.page_count(), 1);
            let ps = &core.document().sections[0].paragraphs;
            let [Control::Table(table)] = ps[2].controls.as_slice() else { panic!("second table") };
            assert!(table.common.allow_overlap);
            assert_eq!(table.common.vertical_offset, 0);
            assert_eq!(ps[3].text, text);
            assert_eq!(ps[3].line_segs.len(), 1);
            assert_eq!(ps[3].line_segs[0].vertical_pos, vpos);
            if superscript {
                let id = ps[3].char_shapes[1].char_shape_id as usize;
                assert!(core.document().doc_info.char_shapes[id].superscript);
            }
            if cell { assert_eq!(table.cells[0].paragraphs[3].text, "cell para3 is not root para3"); }
            let mut roots = Vec::new();
            line(&core.build_page_render_tree(0).unwrap().root, true, &mut roots);
            assert_eq!(roots.len(), 1);
            assert_eq!(roots[0].2, text);
            roots
        };
        let expected = check(bytes);
        let mut doc = open_document(bytes).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        doc.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph:first, bytes:0..3 }, replacement:"가" }).unwrap();
        let saved = doc.encode(DocumentFormat::Hwp).unwrap();
        assert_eq!(check(&saved), expected);
        assert_eq!(open_document(&saved).unwrap().encode(DocumentFormat::Hwp).unwrap(), saved);
        println!("{text}: raw vpos={vpos}, rendered={expected:?}");
    }
}
