use super::*;
use crate::{CellPathStep, NestedCellAddress, NestedCellRange};

impl EngineDocument {
    pub(crate) fn delete_cell_word(
        &mut self, address: &NestedCellAddress, bytes: Option<Range<usize>>, join_next: bool,
    ) -> Result<Option<usize>, EditDocumentError> {
        let (text, path) = resolve_leaf(&self.core, address)?;
        let BodyParagraph { section, paragraph } = address.anchor;
        if let Some(bytes) = bytes {
            let (before, selected) = replacement_source(text, &bytes, "")?;
            if selected.is_empty() {
                return Ok(None);
            }
            let offset = before.chars().count();
            let count = selected.chars().count();
            let mut expected = text.to_owned();
            expected.replace_range(bytes.clone(), "");
            return self.atomic_edit(|core| {
                core.delete_text_in_cell_by_path(section, paragraph, &path, offset, count)
                    .map_err(|_| EditDocumentError::EditFailed)?;
                if resolve_leaf(core, address)?.0 != expected {
                    return Err(EditDocumentError::EditFailed);
                }
                Ok(Some(bytes.start))
            });
        }
        if !join_next {
            return Ok(None);
        }
        let mut next = address.clone();
        let leaf = next.path.last_mut().ok_or(EditDocumentError::InvalidRange)?;
        leaf.paragraph = leaf.paragraph.checked_add(1).ok_or(EditDocumentError::InvalidRange)?;
        let (following, next_path) = match resolve_leaf(&self.core, &next) {
            Err(EditDocumentError::ParagraphNotFound) => return Ok(None),
            result => result?,
        };
        let byte = text.len();
        let expected = format!("{text}{following}");
        self.atomic_edit(|core| {
            core.merge_paragraph_in_cell_by_path(section, paragraph, &next_path)
                .map_err(|_| EditDocumentError::EditFailed)?;
            if resolve_leaf(core, address)?.0 != expected {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(Some(byte))
        })
    }

    pub(crate) fn nested_cell_sources(&self) -> impl Iterator<Item = (NestedCellAddress, &str)> + '_ {
        self.core.document().sections.iter().enumerate().flat_map(|(section, source)| {
            source.paragraphs.iter().enumerate().flat_map(move |(paragraph, host)| {
                nested_sources(BodyParagraph { section, paragraph }, host)
            })
        })
    }

    pub(crate) fn nested_cell_text(&self, address: &NestedCellAddress) -> Result<&str, EditDocumentError> {
        resolve(&self.core, address).map(|(text, _)| text)
    }

    pub(crate) fn replace_nested_cell_ranges(
        &mut self, ranges: &[NestedCellRange], replacement: &str,
    ) -> Result<usize, EditDocumentError> {
        let mut ordered: Vec<_> = ranges.iter().collect();
        ordered.sort_unstable_by_key(|&range| {
            let anchor = range.address.anchor;
            (anchor.section, anchor.paragraph, range.address.path.as_slice(), Reverse(range.bytes.start))
        });
        if ordered.iter().any(|range| range.bytes.is_empty())
            || ordered.windows(2).any(|pair| {
                pair[0].address == pair[1].address && pair[1].bytes.end > pair[0].bytes.start
            })
        {
            return Err(EditDocumentError::InvalidRange);
        }
        if ordered.is_empty() {
            return Ok(0);
        }
        self.atomic_edit(|core| {
            let mut changed = 0;
            for range in ordered {
                let (original, path) = resolve(core, &range.address)?;
                let (before, selected) = replacement_source(original, &range.bytes, replacement)?;
                if selected == replacement {
                    continue;
                }
                let offset = before.chars().count();
                let count = selected.chars().count();
                let mut expected = original.to_owned();
                expected.replace_range(range.bytes.clone(), replacement);
                let BodyParagraph { section, paragraph } = range.address.anchor;
                core.delete_text_in_cell_by_path(section, paragraph, &path, offset, count)
                    .map_err(|_| EditDocumentError::EditFailed)?;
                if !replacement.is_empty() {
                    core.insert_text_in_cell_by_path(section, paragraph, &path, offset, replacement)
                        .map_err(|_| EditDocumentError::EditFailed)?;
                }
                if resolve(core, &range.address)?.0 != expected {
                    return Err(EditDocumentError::EditFailed);
                }
                changed += 1;
            }
            Ok(changed)
        })
    }
}

fn nested_sources(anchor: BodyParagraph, host: &Paragraph) -> Vec<(NestedCellAddress, &str)> {
    let mut found = Vec::new();
    let mut pending = vec![(host, Vec::new())];
    while let Some((host, path)) = pending.pop() {
        if !sources::supports_table_sources(host) {
            continue;
        }
        for (control, node) in host.controls.iter().enumerate() {
            let Control::Table(table) = node else { continue };
            if table.common.locked {
                continue;
            }
            for (index, cell) in table.cells.iter().enumerate() {
                if !sources::supports_cell_source(cell)
                    || !unmerged_cell(table, cell.row, cell.col).is_ok_and(|(owner, _)| owner == index)
                {
                    continue;
                }
                for (paragraph, source) in cell.paragraphs.iter().enumerate() {
                    let mut path = path.clone();
                    path.push(CellPathStep { control, row: cell.row, column: cell.col, paragraph });
                    if path.len() > 1 && sources::supports_cell_paragraph_source(source) {
                        found.push((NestedCellAddress { anchor, path }, source.text.as_str()));
                    } else if !source.controls.is_empty() {
                        pending.push((source, path));
                    }
                }
            }
        }
    }
    found.sort_unstable_by(|a, b| a.0.path.cmp(&b.0.path));
    found
}

pub(super) type NativePath = Vec<(usize, usize, usize)>;

pub(super) fn resolve<'a>(
    core: &'a DocumentCore, address: &NestedCellAddress,
) -> Result<(&'a str, NativePath), EditDocumentError> {
    if address.path.len() < 2 {
        return Err(EditDocumentError::InvalidRange);
    }
    resolve_leaf(core, address)
}

fn resolve_leaf<'a>(
    core: &'a DocumentCore, address: &NestedCellAddress,
) -> Result<(&'a str, NativePath), EditDocumentError> {
    resolve_leaf_model(core, address).map(|(paragraph, path)| (paragraph.text.as_str(), path))
}

pub(super) fn resolve_leaf_model<'a>(
    core: &'a DocumentCore, address: &NestedCellAddress,
) -> Result<(&'a Paragraph, NativePath), EditDocumentError> {
    if address.path.is_empty() {
        return Err(EditDocumentError::InvalidRange);
    }
    let missing = EditDocumentError::ParagraphNotFound;
    let unsupported = EditDocumentError::UnsupportedContent;
    let mut host = body_paragraph(core, address.anchor).ok_or(missing)?;
    let mut path = Vec::with_capacity(address.path.len());
    for &CellPathStep { control, row, column, paragraph } in &address.path {
        if !sources::supports_table_sources(host) {
            return Err(unsupported);
        }
        let Some(Control::Table(table)) = host.controls.get(control) else { return Err(missing) };
        let (index, cell) = unmerged_cell(table, row, column)?;
        if table.common.locked || !sources::supports_cell_source(cell) {
            return Err(unsupported);
        }
        host = cell.paragraphs.get(paragraph).ok_or(missing)?;
        path.push((control, index, paragraph));
    }
    if !sources::supports_cell_paragraph_source(host) {
        return Err(unsupported);
    }
    Ok((host, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> EngineDocument {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let core = &mut document.core;
        core.create_table_native(0, 0, 0, 1, 3).unwrap();
        let control = body_paragraph(core, anchor).unwrap().controls.iter()
            .position(|node| matches!(node, Control::Table(_))).unwrap();
        let host = &mut core.document_mut().sections[0].paragraphs[0];
        let Control::Table(table) = &mut host.controls[control] else { panic!("missing table") };
        let inner = table.clone();
        for column in [0, 1] {
            let index = table.cell_index_at(0, column).unwrap();
            let cell = &mut table.cells[index];
            let paragraph = &mut cell.paragraphs[0];
            paragraph.controls.push(Control::Table(inner.clone()));
            paragraph.align_ctrl_data_records();
            paragraph.char_count += 8;
        }
        for (parent, column, text) in [(0, 0, "한📝한"), (0, 1, "한📝"), (0, 2, "그대로"), (1, 0, "보호 한")] {
            core.insert_text_in_cell_by_path(0, 0, &[(control, parent, 0), (0, column, 0)], 0, text).unwrap();
        }
        core.set_cell_properties_native(0, 0, control, 1, r#"{"cellProtect":true}"#).unwrap();
        document
    }

    #[test]
    fn g039_nested_cell_follows_its_paragraph_style_definition_in_both_formats() {
        use ::rhwp::{model::{paragraph::CharShapeRef, raw_provenance::record_digest, style::Alignment}, wasm_api::HwpDocument};
        use super::super::body_fonts::effective_shape_ids;

        fn leaf<'a>(
            document: &'a mut ::rhwp::model::document::Document, target: &NestedCellAddress, parent: usize, column: usize,
        ) -> &'a mut Paragraph {
            let host = &mut document.sections[target.anchor.section].paragraphs[target.anchor.paragraph];
            let Control::Table(outer) = &mut host.controls[target.path[0].control] else { unreachable!() };
            let Control::Table(inner) = &mut outer.cells[parent].paragraphs[0].controls[target.path[1].control] else {
                unreachable!()
            };
            &mut inner.cells[column].paragraphs[0]
        }

        let mut fixture = sample();
        let target = fixture.nested_cell_sources().find(|(_, text)| *text == "한📝한").unwrap().0;
        assert_eq!(target.path.len(), 2);
        let mut adjacent = target.clone();
        adjacent.path[1].column = 1;
        let mut protected = target.clone();
        protected.path[0].column = 1;
        let mut invalid = target.clone();
        invalid.path[1].column = 99;
        let source_style = resolve_leaf_model(&fixture.core, &target).unwrap().0.style_id;
        let style = fixture.create_paragraph_style(source_style, "G039 중첩 상속").unwrap();
        let neighbor = fixture.create_paragraph_style(style, "G039 중첩 이웃").unwrap();
        let (old_para, old_char) = fixture.paragraph_style_shape_ids(style).unwrap();
        let model = fixture.core.document_mut();
        let direct = (0..model.doc_info.char_shapes.len() as u32).find(|&id| id != u32::from(old_char)).unwrap();
        for (parent, column, id) in [(0, 0, style), (0, 1, neighbor), (1, 0, neighbor)] {
            let paragraph = leaf(model, &target, parent, column);
            paragraph.style_id = id;
            paragraph.para_shape_id = old_para;
            paragraph.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: u32::from(old_char) }];
            if id == style {
                paragraph.char_shapes.push(CharShapeRef { start_pos: paragraph.char_offsets[2], char_shape_id: direct });
            }
        }
        model.sections[0].raw_stream = None;

        let identity = |paragraph: &Paragraph| {
            (paragraph.style_id, paragraph.para_shape_id, effective_shape_ids(paragraph).collect::<Vec<_>>(), paragraph.text.clone())
        };
        let read = |doc: &EngineDocument, address| identity(resolve_leaf_model(&doc.core, address).unwrap().0);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let original = fixture.encode(format).unwrap();
            let mut source = EngineDocument::open(&original).unwrap();
            assert_eq!(read(&source, &target), (style, old_para, vec![u32::from(old_char), u32::from(old_char), direct], "한📝한".into()));
            let unchanged = read(&source, &adjacent);
            let protected_identity = identity(leaf(source.core.document_mut(), &target, 1, 0));
            let resources = &source.core.document().doc_info;
            let size = resources.char_shapes[usize::from(old_char)].base_size + 100;
            let direct_shape = record_digest(&resources.char_shapes[direct as usize]);
            let neighbor_definition = record_digest(&resources.styles[usize::from(neighbor)]);
            let source_bytes = source.encode(format).unwrap();
            let mut engine = HwpDocument::new(&original).unwrap();
            let export = |engine: &HwpDocument| match format {
                DocumentFormat::Hwp => engine.export_hwp().unwrap(),
                DocumentFormat::Hwpx => engine.export_hwpx().unwrap(),
            };
            let baseline = export(&engine);
            let undo = engine.save_snapshot();
            assert!(engine.update_style_shapes(u32::from(style), &format!(r#"{{"fontSize":{size}}}"#), r#"{"alignment":"center"}"#));
            let changed = export(&engine);
            engine.restore_snapshot(undo).unwrap();
            assert_eq!(export(&engine), baseline);
            let copy = EngineDocument::open(&changed).unwrap().encode(format).unwrap();
            let mut reopened = EngineDocument::open(&copy).unwrap();
            let (para, chars) = reopened.paragraph_style_shape_ids(style).unwrap();
            let runs = vec![u32::from(chars), u32::from(chars), direct];
            assert_eq!(read(&reopened, &target), (style, para, runs.clone(), "한📝한".into()), "{format:?}");
            assert_eq!(read(&reopened, &adjacent), unchanged);
            assert_eq!(identity(leaf(reopened.core.document_mut(), &target, 1, 0)), protected_identity);
            let info = &reopened.core.document().doc_info;
            assert_eq!(info.char_shapes[usize::from(chars)].base_size, size);
            assert_eq!(info.para_shapes[usize::from(para)].alignment, Alignment::Center);
            assert_eq!(record_digest(&info.char_shapes[direct as usize]), direct_shape);
            assert_eq!(record_digest(&info.styles[usize::from(neighbor)]), neighbor_definition);

            let before_edit = reopened.encode(format).unwrap();
            let checkpoint = reopened.checkpoint().unwrap();
            let range = |address: &NestedCellAddress| NestedCellRange { address: address.clone(), bytes: 3..7 };
            assert_eq!(reopened.replace_nested_cell_ranges(&[range(&protected)], "😀"), Err(EditDocumentError::UnsupportedContent));
            assert!(reopened.replace_nested_cell_ranges(&[range(&invalid)], "😀").is_err());
            assert_eq!(reopened.encode(format).unwrap(), before_edit);
            assert_eq!(reopened.replace_nested_cell_ranges(&[range(&target)], "😀"), Ok(1));
            let edited = EngineDocument::open(&reopened.encode(format).unwrap()).unwrap();
            assert_eq!(read(&edited, &target), (style, para, runs, "한😀한".into()));
            assert_eq!(read(&edited, &adjacent), unchanged);
            reopened.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(reopened.encode(format).unwrap(), before_edit);
            assert_eq!(source.encode(format).unwrap(), source_bytes);
        }
    }

    #[test]
    fn nested_clipboard_preflight_rejects_protected_parent_and_complex_weight_in_both_formats() {
        let mut document = sample();
        let address = document.nested_cell_sources().find(|(_, text)| *text == "한📝한").unwrap().0;
        let mut protected = address.clone();
        protected.path[0].column = 1;
        let (_, path) = resolve_leaf(&document.core, &address).unwrap();
        let anchor = address.anchor;
        document.core.apply_char_format_in_cell_by_path(anchor.section, anchor.paragraph, &path, 1, 2,
            r#"{"italic":true}"#).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = document.encode(format).unwrap();
            let reopened = crate::open_document(&bytes).unwrap();
            let preflight = |address, bytes| reopened.text_cut_bold_runs(crate::ClipboardTextRange::Nested(
                NestedCellRange { address, bytes },
            ));
            assert_eq!(preflight(address.clone(), 0..3), Ok(vec![]));
            assert!(preflight(address.clone(), 3..7).is_err());
            assert!(preflight(protected.clone(), 0..3).is_err());
            assert_eq!(reopened.nested_cell_text(&address), Ok("한📝한"));
        }
    }

    #[test]
    fn nested_character_style_copies_only_the_selected_shape_in_both_formats() {
        use crate::CharacterStyleRange;
        use super::super::body_fonts::effective_shape_ids;

        let mut document = sample();
        let info = &mut document.core.document_mut().doc_info;
        let style = info.styles.iter().position(|style| style.style_type == 1).unwrap();
        let id = info.char_shapes.len() as u16;
        let mut shape = info.char_shapes[0].clone();
        shape.bold = true;
        shape.italic = true;
        shape.raw_data = None;
        info.char_shapes.push(shape);
        info.styles[style].char_shape_id = id;
        info.styles[style].raw_data = None;
        info.raw_stream_dirty = true;

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut doc = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            let listed: Vec<_> = doc.nested_cell_sources().map(|(address, _)| address).collect();
            let target = &listed[0];
            let adjacent = &listed[1];
            let shape_ids = |doc: &EngineDocument, address: &NestedCellAddress| {
                let paragraph = resolve_leaf_model(&doc.core, address).unwrap().0;
                effective_shape_ids(paragraph).collect::<Vec<_>>()
            };
            let initial = shape_ids(&doc, target);
            let neighbor = shape_ids(&doc, adjacent);
            let resource_state = super::super::preservation::document_resource_state(doc.core.document());
            let range = |address: &NestedCellAddress, bytes| CharacterStyleRange::NestedCell(NestedCellRange {
                address: address.clone(), bytes,
            });
            let mut protected = target.clone();
            protected.path[0].column = 1;
            assert_eq!(doc.apply_character_style(range(&protected, 0..3), style as u8), Err(EditDocumentError::UnsupportedContent));
            assert_eq!(doc.apply_character_style(range(target, 4..7), style as u8), Err(EditDocumentError::InvalidRange));
            assert_eq!(doc.apply_character_style(range(target, 3..7), 0), Err(EditDocumentError::InvalidRange));
            assert_eq!(shape_ids(&doc, target), initial);
            assert_eq!(doc.apply_character_style(range(target, 3..7), style as u8), Ok(true), "{format:?}");
            assert_eq!(doc.apply_character_style(range(target, 3..7), style as u8), Ok(false));
            assert!(resource_state == super::super::preservation::document_resource_state(doc.core.document()));
            let reopened = EngineDocument::open(&doc.encode(format).unwrap()).unwrap();
            let actual = shape_ids(&reopened, target);
            assert_eq!(actual, [initial[0], u32::from(id), initial[2]]);
            assert_eq!(shape_ids(&reopened, adjacent), neighbor);
            assert_eq!(reopened.nested_cell_text(target), Ok("한📝한"));
        }
    }

    #[test]
    fn nested_cell_validates_full_paths_and_rolls_back_both_formats() {
        let document = sample();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut opened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            let before = opened.encode(format).unwrap();
            let listed: Vec<_> = opened.nested_cell_sources().map(|(address, text)| (address, text.to_owned())).collect();
            assert_eq!(listed.iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>(), ["한📝한", "한📝", "그대로"]);
            let left = &listed[0].0;
            let right = &listed[1].0;
            let sibling = &listed[2].0;
            assert_eq!(left.path.len(), 2);
            let range = |address: &NestedCellAddress, bytes| NestedCellRange { address: address.clone(), bytes };
            let mut protected = left.clone();
            protected.path[0].column = 1;
            assert_eq!(opened.nested_cell_text(&protected), Err(EditDocumentError::UnsupportedContent));
            let mut alias = left.clone();
            alias.path[1].column = 99;
            assert!(opened.nested_cell_text(&alias).is_err());
            let mut container = left.clone();
            container.path.pop();
            assert!(opened.nested_cell_text(&container).is_err());
            assert_eq!(
                opened.replace_nested_cell_ranges(&[range(left, 0..3), range(right, 4..7)], "가"),
                Err(EditDocumentError::InvalidRange),
            );
            assert_eq!(
                opened.replace_nested_cell_ranges(&[range(left, 0..3), range(&protected, 0..3)], "가"),
                Err(EditDocumentError::UnsupportedContent),
            );
            assert_eq!(opened.encode(format).unwrap(), before);
            assert_eq!(opened.nested_cell_text(left), Ok("한📝한"));
            assert_eq!(opened.nested_cell_text(right), Ok("한📝"));
            assert_eq!(opened.nested_cell_text(sibling), Ok("그대로"));
            assert_eq!(opened.replace_nested_cell_ranges(
                &[range(left, 0..3), range(left, 7..10), range(right, 0..3)], "나라",
            ), Ok(3));
            let edited = EngineDocument::open(&opened.encode(format).unwrap()).unwrap();
            assert_eq!(edited.nested_cell_text(left), Ok("나라📝나라"));
            assert_eq!(edited.nested_cell_text(right), Ok("나라📝"));
            assert_eq!(edited.nested_cell_text(sibling), Ok("그대로"));
            assert_eq!(edited.nested_cell_text(&protected), Err(EditDocumentError::UnsupportedContent));
        }
    }
}
