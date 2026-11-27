use rhwp::{DocumentCore, model::control::Control, serializer::{serialize_hwp, serialize_hwpx}};
use rhwp_wrap::{BodyNoteKind, BodyParagraph, DocumentFormat, NewDocument, PageLength, TextPosition, new_document, open_document};
use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};

const BODY: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const SAME_NOTE: &str = "같은미주";

fn collect_runs(node: &RenderNode, inside_cell: bool, output: &mut Vec<(usize, usize, f64, f64)>) {
    if !node.visible || node.editor_only { return; }
    let inside_cell = inside_cell || matches!(node.node_type, RenderNodeType::TableCell(_));
    if let RenderNodeType::TextRun(run) = &node.node_type {
        if run.text.contains(SAME_NOTE) {
            assert!(run.cell_context.is_none(), "a direct owner tag is now available");
            assert!(run.display_text.is_none());
            assert!(!inside_cell, "the run has a table-cell ancestor");
            output.push((run.section_index.unwrap(), run.para_index.unwrap(), node.bbox.x + node.bbox.width / 2.0, node.bbox.y + node.bbox.height / 2.0));
        }
    }
    for child in &node.children {
        collect_runs(child, inside_cell, output);
    }
}

fn collect_cell_markers(
    node: &RenderNode, cell: Option<(u16, u16)>,
    markers: &mut Vec<((u16, u16), usize, usize, f64, f64)>,
) {
    if !node.visible || node.editor_only { return; }
    let cell = match &node.node_type {
        RenderNodeType::TableCell(cell) => Some((cell.row, cell.col)),
        _ => cell,
    };
    if let (Some(cell), RenderNodeType::FootnoteMarker(marker)) = (cell, &node.node_type) {
        assert!(node.bbox.width > 0.0 && node.bbox.height > 0.0);
        markers.push((cell, marker.para_index, marker.control_index,
            node.bbox.x + node.bbox.width / 2.0, node.bbox.y + node.bbox.height / 2.0));
    }
    for child in &node.children {
        collect_cell_markers(child, cell, markers);
    }
}

#[test]
fn n016_direct_cell_endnote_roundtrip_lacks_public_render_owner() {
    check_cell_endnote_ownership(false, false);
}

#[test]
fn n016_page_items_bind_rendered_endnote_only_to_its_exact_cell() {
    check_cell_endnote_ownership(true, false);
}

#[test]
fn n016_protected_direct_cell_endnote_has_no_selection_source_after_reopen() {
    check_cell_endnote_ownership(true, true);
}

fn check_cell_endnote_ownership(check_page_source: bool, protect_first: bool) {
    let format_seed = new_document(NewDocument::default()).unwrap().encode(DocumentFormat::Hwp).unwrap();
    let position = TextPosition { paragraph: BODY, byte: 0 };
    let mut note_seed = DocumentCore::from_bytes(&format_seed).unwrap();
    note_seed.insert_text_native(0, 0, 0, "표식").unwrap();
    note_seed.split_paragraph_native(0, 0, 2, None).unwrap();
    note_seed.insert_text_native(0, 1, 0, SAME_NOTE).unwrap();
    let mut authored = open_document(&serialize_hwp(note_seed.document()).unwrap()).unwrap();
    let address = authored.add_body_note(position, BodyNoteKind::Endnote).unwrap();
    let note_bytes = authored.encode(DocumentFormat::Hwp).unwrap();
    let note_seed = DocumentCore::from_bytes(&note_bytes).unwrap();
    let seed = &note_seed.document().sections[0].paragraphs;
    let mut note = seed[0].controls[address.control].clone();
    let Control::Endnote(control) = &mut note else { panic!("endnote fixture") };
    control.paragraphs = vec![seed[1].clone()];

    for columns in [1, 2] {
        let mut document = open_document(&format_seed).unwrap();
        let table = document.insert_table_with_width(position, 1, columns, PageLength(20_000)).unwrap().table;
        let table_bytes = document.encode(DocumentFormat::Hwp).unwrap();
        let mut model = DocumentCore::from_bytes(&table_bytes).unwrap().document().clone();
        let Control::Table(table_control) = &mut model.sections[0].paragraphs[0].controls[table.control]
        else { panic!("table fixture") };
        if protect_first {
            table_control.cells[0].set_cell_protect(true);
        }
        for cell in &mut table_control.cells {
            let host = &mut cell.paragraphs[0];
            host.controls.push(note.clone());
            host.ctrl_data_records.push(None);
            host.char_count += 8;
            host.control_mask |= 1 << 0x11;
            host.has_para_text = true;
        }


        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let saved = match format {
                DocumentFormat::Hwp => serialize_hwp(&model).unwrap(),
                DocumentFormat::Hwpx => serialize_hwpx(&model).unwrap(),
            };
            let mut wrapped = open_document(&saved).unwrap();
            let roundtrip = wrapped.encode(format).unwrap();
            let core = DocumentCore::from_bytes(&roundtrip).unwrap();
            let section = &core.document().sections[0];
            let table_model = section.paragraphs[0].controls.iter().find_map(|control| {
                if let Control::Table(table) = control { Some(table) } else { None }
            }).unwrap();
            assert_eq!(table_model.cells.len(), usize::from(columns));
            for (column, cell) in table_model.cells.iter().enumerate() {
                assert_eq!(usize::from(cell.col), column);
                assert_eq!(cell.cell_protect(), protect_first && column == 0, "{format:?}");
                let [Control::Endnote(note)] = cell.paragraphs[0].controls.as_slice() else { panic!("cell note") };
                assert_eq!(note.paragraphs.len(), 1);
                assert_eq!(note.paragraphs[0].text, SAME_NOTE);
            }
            let mut runs = Vec::new();
            for page in 0..core.page_count() {
                let tree = core.build_page_render_tree(page).unwrap();
                collect_runs(&tree.root, false, &mut runs);
                let mut markers = Vec::new();
                collect_cell_markers(&tree.root, None, &mut markers);
                println!("{format:?} columns={columns}, page={page}, visible cell marker nodes={markers:?}");
            }
            assert_eq!(runs.len(), usize::from(columns), "{format:?}");
            assert!(runs.iter().all(|&(section_index, paragraph, _, _)| {
                section_index == 0 && paragraph >= section.paragraphs.len()
            }));
            let mut witnessed = Vec::new();
            let mut probes = Vec::new();
            let mut rejected = 0;
            for (_, paragraph, x, y) in runs {
                if check_page_source {
                    let matching: Vec<_> = (0..columns).filter(|&column| {
                        let cell = rhwp_wrap::CellParagraph { table, row: 0, column, paragraph: 0 };
                        wrapped.view_direct_cell_endnote(0, x, y, cell) == Some(SAME_NOTE)
                    }).collect();
                    if protect_first && matching.is_empty() {
                        let protected = rhwp_wrap::CellParagraph { table, row: 0, column: 0, paragraph: 0 };
                        assert!(wrapped.direct_cell_endnote_selection_source(0, x, y, protected).is_none());
                        rejected += 1;
                        continue;
                    }
                    let [owner] = matching.as_slice() else { panic!("expected one model cell: {matching:?}") };
                    witnessed.push(*owner);
                    probes.push((*owner, [x, y]));
                    let wrong = rhwp_wrap::CellParagraph { table, row: 0, column: columns, paragraph: 0 };
                    assert!(wrapped.view_direct_cell_endnote(0, x, y, wrong).is_none());
                    let source = rhwp_wrap::CellParagraph { table, row: 0, column: *owner, paragraph: 0 };
                    assert!(wrapped.view_direct_cell_endnote(0, -1.0, -1.0, source).is_none());
                    let typed = wrapped.direct_cell_endnote_selection_source(0, x, y, source).unwrap();
                    assert_eq!(typed.address.cell, source);
                    assert_eq!((typed.address.control, typed.address.paragraph), (0, 0));
                    assert!(typed.contains_selection(SAME_NOTE.len(), 0));
                    assert!(typed.contains_selection(0, 0));
                    assert!(!typed.contains_selection(1, 0));
                }
                let hit: serde_json::Value = serde_json::from_str(&core.hit_test_native(0, x, y).unwrap()).unwrap();
                assert!(hit.get("cellPath").is_none(), "{format:?}: {hit}");
                println!("{format:?} columns={columns}, virtual paragraph={paragraph}, generic hit={hit}");
            }
            if check_page_source {
                witnessed.sort_unstable();
                let first = if protect_first { 1 } else { 0 };
                assert_eq!(witnessed, (first..columns).collect::<Vec<_>>());
                assert_eq!(rejected, first, "{format:?}");
                if protect_first {
                    assert_eq!(wrapped.encode(format).unwrap(), roundtrip);
                    continue;
                }
                if let Some(folder) = std::env::var_os("JUEONY_N016_CELL_ENDNOTE_FIXTURES") {
                    let extension = match format { DocumentFormat::Hwp => "hwp", DocumentFormat::Hwpx => "hwpx" };
                    let folder = std::path::PathBuf::from(folder);
                    std::fs::write(folder.join(format!("cells-{columns}.{extension}")), &roundtrip).unwrap();
                    probes.sort_by_key(|probe| probe.0);
                    let points: Vec<_> = probes.into_iter().map(|(_, point)| point).collect();
                    std::fs::write(folder.join(format!("cells-{columns}-{extension}.json")),
                        serde_json::to_vec(&points).unwrap()).unwrap();
                }
            }
        }
    }
}
