use super::*;
use crate::{CellPathStep, NestedCellAddress, NestedCellRange};

pub(super) type StyleOrderLeaf = (NestedCellAddress, NativePath, u8);

impl EngineDocument {
    pub(super) fn style_order_nested_leaves(&self) -> Result<Vec<StyleOrderLeaf>, EditDocumentError> {
        let model = self.core.document();
        let [section] = model.sections.as_slice() else { return Err(STYLE_UNSUPPORTED); };
        let plain_section = |def: &::rhwp::model::document::SectionDef| {
            def.master_pages.is_empty() && def.extra_child_records.is_empty()
                && def.raw_ctrl_extra.iter().all(|&byte| byte == 0)
        };
        if model.header.encrypted || model.header.distribution || self.core.page_count() != 1
            || !plain_section(&section.section_def)
        {
            return Err(STYLE_UNSUPPORTED);
        }
        let clean = |paragraph: &Paragraph| {
            !has_unmapped_annotations(paragraph) && !paragraph.text.chars().any(char::is_control)
                && !paragraph.ctrl_data_records.iter().any(Option::is_some)
                && usize::from(paragraph.style_id) < model.doc_info.styles.len()
        };
        let mut outer = None;
        for (paragraph, host) in section.paragraphs.iter().enumerate() {
            if !clean(host) { return Err(STYLE_UNSUPPORTED); }
            for (control, value) in host.controls.iter().enumerate() {
                match value {
                    Control::SectionDef(def) if plain_section(def) => {}
                    Control::ColumnDef(def) if def.column_count == 1 => {}
                    Control::Table(table) if outer.is_none() => {
                        outer = Some((BodyParagraph { section: 0, paragraph }, control, table));
                    }
                    _ => return Err(STYLE_UNSUPPORTED),
                }
            }
        }
        let (anchor, control, outer) = outer.ok_or(STYLE_UNSUPPORTED)?;
        let mut inner = None;
        let mut sibling = None;
        for index in 0..2 {
            let cell = g038_grid_cell(outer, 1, 2, index)?;
            for (paragraph, host) in cell.paragraphs.iter().enumerate() {
                if !clean(host) { return Err(STYLE_UNSUPPORTED); }
                match host.controls.as_slice() {
                    [] if host.style_id == 0 => {}
                    [] if sibling.is_none() && cell.paragraphs.len() == 1 && !host.text.is_empty()
                        && sources::supports_cell_paragraph_source(host)
                        && model.doc_info.styles[usize::from(host.style_id)].style_type == 0 =>
                    {
                        let address = NestedCellAddress { anchor, path: vec![
                            CellPathStep { control, row: 0, column: index as u16, paragraph },
                        ] };
                        let (_, path) = resolve_leaf_model(&self.core, &address)?;
                        sibling = Some((address, path, host.style_id));
                    }
                    [Control::Table(table)] if inner.is_none() && host.style_id == 0 => {
                        inner = Some((index, paragraph, table));
                    }
                    _ => return Err(STYLE_UNSUPPORTED),
                }
            }
        }
        let (parent_cell, parent_paragraph, inner) = inner.ok_or(STYLE_UNSUPPORTED)?;
        let mut targets: Vec<StyleOrderLeaf> = Vec::new();
        for index in 0..4 {
            let cell = g038_grid_cell(inner, 2, 2, index)?;
            let [leaf] = cell.paragraphs.as_slice() else { return Err(STYLE_UNSUPPORTED); };
            if !clean(leaf) || !sources::supports_cell_paragraph_source(leaf) {
                return Err(STYLE_UNSUPPORTED);
            }
            if leaf.style_id != 0 {
                if targets.len() == 2
                    || (sibling.is_some() && targets.iter().any(|(_, _, id)| *id == leaf.style_id))
                    || leaf.text.is_empty()
                    || model.doc_info.styles[usize::from(leaf.style_id)].style_type != 0
                {
                    return Err(STYLE_UNSUPPORTED);
                }
                let address = NestedCellAddress { anchor, path: vec![
                    CellPathStep { control, row: 0, column: parent_cell as u16, paragraph: parent_paragraph },
                    CellPathStep { control: 0, row: (index / 2) as u16, column: (index % 2) as u16, paragraph: 0 },
                ] };
                let (_, path) = resolve_leaf_model(&self.core, &address)?;
                targets.push((address, path, leaf.style_id));
            }
        }
        if sibling.is_some() && targets.len() != 2 { return Err(STYLE_UNSUPPORTED); }
        let (_, path, _) = targets.first().ok_or(STYLE_UNSUPPORTED)?;
        let projection = self.project_table_cells(PageRange(0..1)).map_err(|_| EditDocumentError::EditFailed)?;
        let [page] = projection.as_slice() else { return Err(STYLE_UNSUPPORTED); };
        if page.index != 0 || page.cells.len() != 6 { return Err(STYLE_UNSUPPORTED); }
        for (depth, (count, columns)) in [(2, 2), (4, 2)].into_iter().enumerate() {
            for index in 0..count {
                let mut matches = page.cells.iter().filter(|cell| {
                    cell.owner.anchor == anchor && cell.owner.ancestors.len() == depth
                        && cell.owner.control == path[depth].0 && cell.model_cell == index
                        && (depth == 0 || cell.owner.ancestors.first().is_some_and(|step| {
                            (step.control, step.cell, step.paragraph) == path[0]
                        }))
                });
                let cell = matches.next().ok_or(STYLE_UNSUPPORTED)?;
                let (row, column) = ((index / columns) as u32, (index % columns) as u32);
                let styled = if depth == 0 {
                    sibling.as_ref().is_some_and(|(_, sibling_path, _)| sibling_path[0].1 == index)
                } else {
                    targets.iter().any(|(_, leaf_path, _)| leaf_path[1].1 == index)
                };
                if matches.next().is_some() || cell.page_fragment || cell.rows != (row..row + 1)
                    || cell.columns != (column..column + 1)
                    || (styled && !cell.text.iter().any(|run| run.paragraph == 0))
                {
                    return Err(STYLE_UNSUPPORTED);
                }
            }
        }
        targets.extend(sibling);
        Ok(targets)
    }

    pub(crate) fn nested_leaf_style_alignment(
        &self, address: &NestedCellAddress, id: u8,
    ) -> Result<(u16, crate::ParagraphAlignment), EditDocumentError> {
        self.check_style_reference_resources()?;
        let model = self.core.document();
        let [section] = model.sections.as_slice() else { return Err(STYLE_UNSUPPORTED); };
        let (target, _) = resolve_leaf_model(&self.core, address)?;
        let style = model.doc_info.styles.get(usize::from(id)).ok_or(STYLE_UNSUPPORTED)?;
        let shape = model.doc_info.para_shapes.get(usize::from(style.para_shape_id)).ok_or(STYLE_UNSUPPORTED)?;
        if address.anchor.section != 0 || address.path.len() != 2 || id == 0
            || model.header.encrypted || model.header.distribution || self.opened_format.is_none()
            || self.core.page_count() != 1
            || !section.section_def.master_pages.is_empty() || !section.section_def.extra_child_records.is_empty()
            || style.style_type != 0 || target.style_id != id || target.para_shape_id != style.para_shape_id
            || target.text.is_empty() || target.line_segs.len() != 1 || target.line_segs[0].line_height <= 0
            || !super::paragraph_alignment::raw_shape_can_rebuild(shape)
        {
            return Err(STYLE_UNSUPPORTED);
        }
        let mut counts = (0, 0);
        for host in &section.paragraphs {
            count_style_owners(host, 0, id, &target.text, &mut counts)?;
        }
        if counts != (1, 1) { return Err(STYLE_UNSUPPORTED); }
        Ok((style.para_shape_id, super::paragraph_alignment::public_alignment(shape.alignment)))
    }

    pub(crate) fn set_nested_leaf_style_alignment(
        &mut self, address: &NestedCellAddress, id: u8, expected_shape: u16,
        alignment: crate::ParagraphAlignment,
    ) -> Result<bool, EditDocumentError> {
        use ::rhwp::model::{raw_provenance::section_model_digest, style::{Alignment, ParaShapeMods}};
        use super::preservation::{copy_section_model, document_resource_state, raw_section_can_rebuild};
        let failed = EditDocumentError::EditFailed;
        let (shape, current) = self.nested_leaf_style_alignment(address, id)?;
        if shape != expected_shape { return Err(STYLE_UNSUPPORTED); }
        let requested = match alignment {
            crate::ParagraphAlignment::Left => Alignment::Left,
            crate::ParagraphAlignment::Center => Alignment::Center,
            crate::ParagraphAlignment::Right => Alignment::Right,
            _ => return Err(STYLE_UNSUPPORTED),
        };
        if alignment == current { return Ok(false); }
        let format = self.opened_format.ok_or(STYLE_UNSUPPORTED)?;
        let (target, native_path) = resolve_leaf_model(&self.core, address)?;
        let original = self.core.document();
        let section = &original.sections[0];
        if !raw_section_can_rebuild(section, &copy_section_model(section)) { return Err(STYLE_UNSUPPORTED); }
        let before = self.layout(crate::PageRange(0..1)).map_err(|_| failed)?;
        let desired = ParaShapeMods { alignment: Some(requested), ..Default::default() }
            .apply_to(&original.doc_info.para_shapes[usize::from(shape)]);
        let mut plan = original.clone();
        let replacement = super::paragraph_alignment::stage_alignment_shape(&mut plan.doc_info, id, format, desired)?;
        let section = &mut plan.sections[0];
        style_leaf_mut(&mut section.paragraphs[address.anchor.paragraph], &native_path)
            .ok_or(STYLE_UNSUPPORTED)?.para_shape_id = replacement;
        section.raw_stream = None;
        let expected_section = section_model_digest(section);
        let expected_resources = document_resource_state(&plan);
        let preserved = |core: &DocumentCore| {
            let model = core.document();
            document_resource_state(model) == expected_resources
                && model.sections.first().is_some_and(|section| section_model_digest(section) == expected_section)
        };
        let mut staged = crate::new_document(crate::NewDocument::default()).map_err(|_| failed)?;
        staged.inner.core.set_document(plan);
        let bytes = staged.encode(format).map_err(|_| failed)?;
        let reopened = crate::open_document(&bytes).map_err(|_| failed)?;
        for candidate in [&staged.inner, &reopened.inner] {
            if !preserved(&candidate.core) || !same_layout_except_target_x(
                &before, candidate.layout(crate::PageRange(0..1)).map_err(|_| failed)?, &target.text,
            ) {
                return Err(failed);
            }
        }
        self.atomic_edit(|core| {
            core.set_document(staged.inner.core.document().clone());
            if !preserved(core) { return Err(failed); }
            Ok(true)
        })
    }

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

    /// The text of a nested cell paragraph; one that holds 글자 겹치기 is read too (their letters
    /// are inside the controls, so the text is what is typed around them).
    pub(crate) fn nested_cell_text(&self, address: &NestedCellAddress) -> Result<&str, EditDocumentError> {
        resolve_typing(&self.core, address).map(|(paragraph, _)| paragraph.text.as_str())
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

    /// Typing in a nested table's cell: `bytes` of the cell paragraph at `address` (empty to
    /// insert) becomes `replacement`. Returns the caret byte after the new text.
    pub(crate) fn type_nested_cell_text(
        &mut self, address: &NestedCellAddress, bytes: Range<usize>, replacement: &str,
    ) -> Result<usize, EditDocumentError> {
        self.type_nested_cell_text_with(address, bytes, replacement, true)
    }

    /// [`Self::type_nested_cell_text`]; a 각주/미주 mark at the start of `bytes` goes with them when
    /// `take_mark_at_start` (a block chosen from in front of it) and stays when not (the character
    /// after it erased, or a block from its back side). Marks inside the range always go with it,
    /// as Hangul 2024 takes them with a block in a table cell (12-18).
    pub(crate) fn type_nested_cell_text_with(
        &mut self, address: &NestedCellAddress, bytes: Range<usize>, replacement: &str, take_mark_at_start: bool,
    ) -> Result<usize, EditDocumentError> {
        self.atomic_edit(|core| type_nested_in(core, address, bytes, replacement, take_mark_at_start))
    }
}

/// [`EngineDocument::type_nested_cell_text_with`] inside an edit already under way.
pub(super) fn type_nested_in(
    core: &mut DocumentCore, address: &NestedCellAddress, bytes: Range<usize>, replacement: &str, take_mark_at_start: bool,
) -> Result<usize, EditDocumentError> {
    let caret = bytes.start + replacement.len();
    let (leaf, path) = resolve_typing(core, address)?;
    if !bytes.is_empty() && !super::cell_fields::is_field_paragraph(leaf) {
        let first = leaf.text.get(..bytes.start).ok_or(EditDocumentError::InvalidRange)?.chars().count();
        let last = first + leaf.text.get(bytes.clone()).ok_or(EditDocumentError::InvalidRange)?.chars().count();
        let held: Vec<usize> = super::cell_notes::note_controls(leaf).into_iter()
            .filter(|&(position, _)| (position > first || (take_mark_at_start && position == first)) && position < last)
            .map(|(_, index)| index)
            .collect();
        let BodyParagraph { section, paragraph } = address.anchor;
        for index in held.into_iter().rev() {
            core.delete_note_in_cell_by_path_native(section, paragraph, &path, index)
                .map_err(|_| EditDocumentError::EditFailed)?;
        }
    }
    let (leaf, path) = resolve_typing(core, address)?;
    if super::cell_fields::is_field_paragraph(leaf) {
        // Fields in a nested cell (12-17): typed around as in a direct cell.
        return super::cell_fields::type_nested_field_text(core, address, &path, bytes.clone(), replacement, None).map(|_| caret);
    }
    let original = leaf.text.as_str();
    let (before, selected) = replacement_source(original, &bytes, replacement)?;
    if selected == replacement {
        return Ok(caret);
    }
    let offset = before.chars().count();
    let count = selected.chars().count();
    // 글자 겹치기 in a nested cell (12-17): typing goes around them as in a direct cell; a
    // selection that holds one is refused, as it would take the control with it.
    let settle = super::char_overlap_story::path_overlaps_around(leaf, offset, count)?;
    // Typed over a block from a 각주/미주 mark's back side, the text goes after the mark.
    let after_mark = !take_mark_at_start
        && super::cell_notes::note_controls(leaf).iter().any(|&(position, _)| position == offset);
    let mut expected = original.to_owned();
    expected.replace_range(bytes.clone(), replacement);
    let BodyParagraph { section, paragraph } = address.anchor;
    if count != 0 {
        core.delete_text_in_cell_by_path(section, paragraph, &path, offset, count)
            .map_err(|_| EditDocumentError::EditFailed)?;
    }
    if !replacement.is_empty() && after_mark {
        core.insert_text_after_control_in_cell_by_path(section, paragraph, &path, offset, replacement)
            .map_err(|_| EditDocumentError::EditFailed)?;
    } else if !replacement.is_empty() {
        core.insert_text_in_cell_by_path(section, paragraph, &path, offset, replacement)
            .map_err(|_| EditDocumentError::EditFailed)?;
    }
    if let Some(held) = settle {
        super::char_overlap_story::settle_path_overlaps(core, address, offset, held, replacement.chars().count())?;
    }
    if resolve_with(core, address, true)?.0.text != expected {
        return Err(EditDocumentError::EditFailed);
    }
    Ok(caret)
}

const STYLE_UNSUPPORTED: EditDocumentError = EditDocumentError::UnsupportedContent;

fn count_style_owners(
    host: &Paragraph, depth: u8, style: u8, text: &str, counts: &mut (usize, usize),
) -> Result<(), EditDocumentError> {
    if super::has_unmapped_paragraph_metadata(host) || !sources::supports_table_sources(host)
        || host.ctrl_data_records.iter().any(Option::is_some)
    {
        return Err(STYLE_UNSUPPORTED);
    }
    counts.0 += usize::from(host.style_id == style);
    counts.1 += usize::from(host.text == text);
    for control in &host.controls {
        match control {
            Control::SectionDef(def) if depth == 0 && def.master_pages.is_empty()
                && def.extra_child_records.is_empty() && def.raw_ctrl_extra.iter().all(|&byte| byte == 0) => {}
            Control::ColumnDef(def) if depth == 0 && def.column_count == 1 => {}
            Control::Table(table) if depth < 2 && table.caption.is_none() => {
                // Count every cell, including those the editor cannot select.
                for child in table.cells.iter().flat_map(|cell| &cell.paragraphs) {
                    count_style_owners(child, depth + 1, style, text, counts)?;
                }
            }
            _ => return Err(STYLE_UNSUPPORTED),
        }
    }
    Ok(())
}

pub(super) fn style_leaf_mut<'a>(
    host: &'a mut Paragraph, path: &[(usize, usize, usize)],
) -> Option<&'a mut Paragraph> {
    let Some((&(control, cell, paragraph), tail)) = path.split_first() else { return Some(host); };
    let Control::Table(table) = host.controls.get_mut(control)? else { return None; };
    style_leaf_mut(table.cells.get_mut(cell)?.paragraphs.get_mut(paragraph)?, tail)
}

fn g038_grid_cell(table: &Table, rows: u16, columns: u16, index: usize) -> Result<&Cell, EditDocumentError> {
    if table.common.locked || table.caption.is_some() || (table.row_count, table.col_count) != (rows, columns)
        || table.cells.len() != usize::from(rows) * usize::from(columns)
    {
        return Err(STYLE_UNSUPPORTED);
    }
    let columns = usize::from(columns);
    let (actual, cell) = unmerged_cell(table, (index / columns) as u16, (index % columns) as u16)
        .map_err(|_| STYLE_UNSUPPORTED)?;
    if actual != index || !sources::supports_cell_source(cell) { return Err(STYLE_UNSUPPORTED); }
    Ok(cell)
}

fn same_layout_except_target_x(before: &crate::PageLayout, mut after: crate::PageLayout, text: &str) -> bool {
    let ([old], [new]) = (before.pages.as_slice(), after.pages.as_mut_slice()) else { return false; };
    if old.text.len() != new.text.len() { return false; }
    let mut moved = String::new();
    let mut offset: Option<f64> = None;
    for (before, after) in old.text.iter().zip(&mut new.text) {
        let delta = after.bounds.x - before.bounds.x;
        if !delta.is_finite() { return false; }
        if delta.abs() > 0.05 {
            if (delta - *offset.get_or_insert(delta)).abs() > 0.05 { return false; }
            moved.push_str(&before.text);
            after.bounds.x = before.bounds.x;
        }
    }
    moved == text && *before == after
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
    resolve_leaf_model_with(core, address, false, false)
}

/// [`resolve_with`] with overlaps, also taking a leaf paragraph whose only controls are fields
/// apart from one another (`cell_fields`), for reading and typing around them (12-17).
pub(super) fn resolve_typing<'a>(
    core: &'a DocumentCore, address: &NestedCellAddress,
) -> Result<(&'a Paragraph, NativePath), EditDocumentError> {
    if address.path.len() < 2 {
        return Err(EditDocumentError::InvalidRange);
    }
    resolve_leaf_model_with(core, address, true, true)
}

/// [`resolve`], also taking a leaf paragraph whose only controls are 글자 겹치기 when
/// `overlaps` is set.
pub(super) fn resolve_with<'a>(
    core: &'a DocumentCore, address: &NestedCellAddress, overlaps: bool,
) -> Result<(&'a Paragraph, NativePath), EditDocumentError> {
    if address.path.len() < 2 {
        return Err(EditDocumentError::InvalidRange);
    }
    resolve_leaf_model_with(core, address, overlaps, false)
}

fn resolve_leaf_model_with<'a>(
    core: &'a DocumentCore, address: &NestedCellAddress, overlaps: bool, fields: bool,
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
        // Typing and its 글자 겹치기 and fields reach a merged cell too, named by its first row and
        // column, as in Hangul 2024 (12-17).
        let (index, cell) = if overlaps || fields { caret_cell(table, row, column)? } else { unmerged_cell(table, row, column)? };
        if table.common.locked || !sources::supports_cell_source(cell) {
            return Err(unsupported);
        }
        host = cell.paragraphs.get(paragraph).ok_or(missing)?;
        path.push((control, index, paragraph));
    }
    // 각주/미주 marks in a nested cell (12-18) are typed and walked around as in a table cell.
    if !sources::supports_cell_paragraph_source(host) && !(overlaps && super::char_overlap_story::marks_only(host))
        && !(fields && super::cell_fields::is_field_paragraph(host))
        && !(overlaps && super::cell_notes::notes_and_marks(host))
        // Pictures, shapes and equations are passed and typed beside as in a body table's cell.
        && !(overlaps && host.field_ranges.is_empty() && sources::supports_ruby_cell_paragraph(host))
    {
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
    fn g038_nested_leaf_order_preservation_probe_hwp() {
        probe_g038_nested_leaf_order(DocumentFormat::Hwp, G038CellFixture::OneNested);
    }

    #[test]
    fn g038_nested_leaf_order_preservation_probe_hwpx() {
        probe_g038_nested_leaf_order(DocumentFormat::Hwpx, G038CellFixture::OneNested);
    }

    #[test]
    fn g038_two_nested_leaves_style_order_hwp() {
        probe_g038_nested_leaf_order(DocumentFormat::Hwp, G038CellFixture::TwoNested);
    }

    #[test]
    fn g038_two_nested_leaves_style_order_hwpx() {
        probe_g038_nested_leaf_order(DocumentFormat::Hwpx, G038CellFixture::TwoNested);
    }

    #[test]
    fn g038_shared_nested_leaf_style_order_hwp() {
        probe_g038_nested_leaf_order(DocumentFormat::Hwp, G038CellFixture::SharedNested);
    }

    #[test]
    fn g038_shared_nested_leaf_style_order_hwpx() {
        probe_g038_nested_leaf_order(DocumentFormat::Hwpx, G038CellFixture::SharedNested);
    }

    #[test]
    fn g038_mixed_direct_and_nested_style_order_hwp() {
        probe_g038_nested_leaf_order(DocumentFormat::Hwp, G038CellFixture::Mixed);
    }

    #[test]
    fn g038_mixed_direct_and_nested_style_order_hwpx() {
        probe_g038_nested_leaf_order(DocumentFormat::Hwpx, G038CellFixture::Mixed);
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum G038CellFixture { OneNested, TwoNested, SharedNested, Mixed }

    fn g038_nested_order_fixture(fixture_kind: G038CellFixture) -> (EngineDocument, NestedCellAddress, u8, u8) {
        use ::rhwp::model::paragraph::CharShapeRef;
        // Reuse the saved geometry that already projects parent and child on
        // page zero in nested_caption_uses_its_parent_cell_in_both_formats.
        let fixture = include_bytes!("../../../../apps/editor-native/tests/fixtures/g132-nested-span.hwpx");
        let mut seed = EngineDocument::open(fixture).unwrap();
        let leaf_style = seed.create_paragraph_style(0, "G038 중첩 셀").unwrap();
        let body_style = seed.create_paragraph_style(0, "G038 이웃 본문").unwrap();
        seed.set_next_paragraph_style(leaf_style, body_style).unwrap();
        seed.set_next_paragraph_style(body_style, leaf_style).unwrap();
        let (_, inherited) = seed.paragraph_style_shape_ids(leaf_style).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let body = BodyParagraph { paragraph: 1, ..anchor };
        let core = &mut seed.core;
        let control = body_paragraph(core, anchor).unwrap().controls.iter()
            .position(|node| matches!(node, Control::Table(_))).unwrap();
        let outer = body_table(core, crate::TableAddress { anchor, control }).unwrap();
        let (parent_paragraph, nested_control) = outer.cells[0].paragraphs.iter().enumerate()
            .find_map(|(paragraph, model)| model.controls.iter()
                .position(|node| matches!(node, Control::Table(_))).map(|control| (paragraph, control)))
            .unwrap();
        let address = NestedCellAddress {
            anchor,
            path: vec![
                CellPathStep { control, row: 0, column: 0, paragraph: parent_paragraph },
                CellPathStep { control: nested_control, row: 0, column: 0, paragraph: 0 },
            ],
        };
        let (leaf, native_path) = resolve_leaf_model(core, &address).unwrap();
        assert_eq!(leaf.text, "왼쪽");
        let model = core.document_mut();
        let direct = (0..model.doc_info.char_shapes.len() as u32).find(|&id| id != u32::from(inherited)).unwrap();
        let section = &mut model.sections[0];
        assert_eq!(section.paragraphs.len(), 3);
        // Drop only the separate, later control host. Keep the proven parent,
        // nested grid, neighboring cells and all their stored line inputs.
        section.paragraphs.truncate(2);
        let leaf = style_leaf_mut(&mut section.paragraphs[0], &native_path).unwrap();
        leaf.style_id = leaf_style;
        leaf.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: direct }];
        if fixture_kind != G038CellFixture::OneNested {
            let mut right_path = native_path.clone();
            right_path[1].1 = 1;
            let right = style_leaf_mut(&mut section.paragraphs[0], &right_path).unwrap();
            assert_eq!(right.text, "오른쪽");
            right.style_id = if fixture_kind == G038CellFixture::SharedNested { leaf_style } else { body_style };
            right.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: u32::from(inherited) }];
        }
        if fixture_kind == G038CellFixture::Mixed {
            let sibling = style_leaf_mut(&mut section.paragraphs[0], &[(control, 1, 0)]).unwrap();
            assert_eq!(sibling.text, "이웃셀");
            sibling.style_id = leaf_style;
            sibling.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: direct }];
        }
        section.paragraphs[1].style_id = body_style;
        section.raw_stream = None;
        section.raw_provenance = None;

        let canonical = EngineDocument::open(&seed.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        (canonical, address, leaf_style, body_style)
    }

    #[test]
    #[ignore = "exports separate G038 depth-one inputs for the isolated HWND checks"]
    fn g038_export_nested_order_fixtures() {
        export_g038_nested_order_fixtures(G038CellFixture::OneNested, "JUEONY_G038_NESTED_FIXTURES", "nested-order");
    }

    #[test]
    #[ignore = "exports separate G038 two-leaf inputs"]
    fn g038_export_two_nested_leaves_order_fixtures() {
        export_g038_nested_order_fixtures(G038CellFixture::TwoNested, "JUEONY_G038_TWO_NESTED_LEAVES_FIXTURES", "two-nested-leaves-order");
    }

    #[test]
    #[ignore = "exports separate G038 shared-style two-leaf inputs"]
    fn g038_export_shared_nested_leaf_style_order_fixtures() {
        export_g038_nested_order_fixtures(G038CellFixture::SharedNested, "JUEONY_G038_SHARED_NESTED_STYLE_FIXTURES", "shared-nested-style-order");
    }

    #[test]
    #[ignore = "exports separate G038 mixed-owner inputs"]
    fn g038_export_mixed_direct_and_nested_order_fixtures() {
        export_g038_nested_order_fixtures(G038CellFixture::Mixed, "JUEONY_G038_MIXED_CELL_FIXTURES", "mixed-cell-order");
    }

    fn export_g038_nested_order_fixtures(fixture_kind: G038CellFixture, fixture_env: &str, name: &str) {
        use std::io::Write;
        let folder = std::path::PathBuf::from(std::env::var_os(fixture_env).unwrap());
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let (mut seed, address, leaf, body) = g038_nested_order_fixture(fixture_kind);
            let input = seed.encode(format).unwrap();
            let mut reopened = crate::open_document(&input).unwrap();
            assert_eq!(reopened.move_paragraph_style(leaf, body), Ok(true));
            let section = &mut seed.core.document_mut().sections[0];
            let Control::Table(outer) = &mut section.paragraphs[address.anchor.paragraph].controls[address.path[0].control]
            else { unreachable!() };
            let protected_index = usize::from(fixture_kind == G038CellFixture::Mixed);
            outer.cells[protected_index].set_cell_protect(true);
            section.raw_stream = None;
            section.raw_provenance = None;
            let protected = seed.encode(format).unwrap();
            let mut reopened = crate::open_document(&protected).unwrap();
            assert_eq!(reopened.move_paragraph_style(leaf, body), Err(EditDocumentError::UnsupportedContent));
            for (suffix, bytes) in [("", input), ("-protected", protected)] {
                let mut file = std::fs::File::create_new(folder.join(format!("{name}{suffix}.{ext}"))).unwrap();
                file.write_all(&bytes).unwrap();
                let mut permissions = file.metadata().unwrap().permissions();
                permissions.set_readonly(true);
                file.set_permissions(permissions).unwrap();
            }
        }
    }

    fn probe_g038_nested_leaf_order(format: DocumentFormat, fixture_kind: G038CellFixture) {
        use super::super::preservation::{
            character_shapes, copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild,
        };
        use ::rhwp::{
            model::raw_provenance::{bytes_digest, record_digest, SectionSeal},
            serializer::{body_text::serialize_section, doc_info::serialize_style},
        };
        let (canonical, address, leaf_style, body_style) = g038_nested_order_fixture(fixture_kind);
        let anchor = address.anchor;
        let body = BodyParagraph { paragraph: 1, ..anchor };
        let bytes = canonical.encode(format).unwrap();
        let original = EngineDocument::open(&bytes).unwrap();
        original.check_style_reference_resources().unwrap();
        let before = original.encode(format).unwrap();
        let (leaf, native_path) = resolve_leaf_model(&original.core, &address).unwrap();
        assert_eq!((leaf.text.as_str(), leaf.style_id), ("왼쪽", leaf_style));
        let mut expected_leaf = leaf.clone();
        expected_leaf.style_id = body_style;
        let expected_second = (fixture_kind != G038CellFixture::OneNested).then(|| {
            let mut right = address.clone();
            right.path[1].column = 1;
            let (leaf, path) = resolve_leaf_model(&original.core, &right).unwrap();
            let shared = fixture_kind == G038CellFixture::SharedNested;
            let before = if shared { leaf_style } else { body_style };
            assert_eq!((leaf.text.as_str(), leaf.style_id), ("오른쪽", before));
            assert_ne!(character_shapes(leaf), character_shapes(&expected_leaf));
            let mut expected = leaf.clone();
            expected.style_id = if shared { body_style } else { leaf_style };
            (right, path, expected)
        });
        let expected_sibling = (fixture_kind == G038CellFixture::Mixed).then(|| {
            let mut sibling = address.clone();
            sibling.path.truncate(1);
            sibling.path[0].column = 1;
            sibling.path[0].paragraph = 0;
            let (leaf, path) = resolve_leaf_model(&original.core, &sibling).unwrap();
            assert_eq!((leaf.text.as_str(), leaf.style_id), ("이웃셀", leaf_style));
            let mut expected = leaf.clone();
            expected.style_id = body_style;
            (sibling, path, expected)
        });
        assert_eq!(original.body_paragraph_style(body), Ok(body_style));
        assert_eq!(body_paragraph(&original.core, body).unwrap().text, "다음본문");

        let layout = original.layout(PageRange(0..1)).unwrap();
        let projection = original.project_table_cells(PageRange(0..1)).unwrap();
        let [page] = projection.as_slice() else { panic!("expected one projected page") };
        assert_eq!(layout.total_pages, 1);
        assert_eq!(page.index, 0);
        assert_eq!(page.cells.len(), 6, "two parent-grid cells and four nested-grid cells");
        let mut matching_leaf = page.cells.iter().filter(|cell| {
            cell.owner.anchor == anchor && cell.owner.ancestors.len() == 1
                && cell.owner.control == native_path[1].0 && cell.model_cell == native_path[1].1
        });
        let nested = matching_leaf.next().expect("visible depth-one leaf");
        assert!(matching_leaf.next().is_none());
        let [parent] = nested.owner.ancestors.as_slice() else { panic!("expected depth one") };
        assert_eq!((parent.control, parent.cell, parent.paragraph), native_path[0]);
        let mut matching_parent = page.cells.iter().filter(|cell| {
            cell.owner.anchor == anchor && cell.owner.ancestors.is_empty()
                && cell.owner.control == parent.control && cell.model_cell == parent.cell
        });
        let outer = matching_parent.next().expect("visible direct parent");
        assert!(matching_parent.next().is_none());
        assert_eq!((&outer.rows, &outer.columns), (&(0..1), &(0..1)));
        assert!(!outer.page_fragment);
        assert_eq!((nested.owner.anchor, nested.owner.control, nested.model_cell), (anchor, native_path[1].0, native_path[1].1));
        assert_eq!((&nested.rows, &nested.columns), (&(0..1), &(0..1)));
        assert!(!nested.page_fragment && nested.text.iter().any(|run| run.paragraph == 0));
        if let Some((_, path, _)) = &expected_second {
            let mut visible = page.cells.iter().filter(|cell| {
                cell.owner == nested.owner && cell.model_cell == path[1].1
                    && cell.rows == (0..1) && cell.columns == (1..2)
                    && !cell.page_fragment && cell.text.iter().any(|run| run.paragraph == 0)
            });
            assert!(visible.next().is_some());
            assert!(visible.next().is_none());
        }
        if let Some((_, path, _)) = &expected_sibling {
            let mut visible = page.cells.iter().filter(|cell| {
                cell.owner == outer.owner && cell.model_cell == path[0].1
                    && cell.rows == (0..1) && cell.columns == (1..2)
                    && !cell.page_fragment && cell.text.iter().any(|run| run.paragraph == 0)
            });
            assert!(visible.next().is_some());
            assert!(visible.next().is_none());
        }

        let mut plan = original.core.document().clone();
        assert!(raw_section_can_rebuild(&plan.sections[0], &copy_section_model(&plan.sections[0])));
        let swap = |id| if id == leaf_style { body_style } else if id == body_style { leaf_style } else { id };
        plan.doc_info.styles.swap(usize::from(leaf_style), usize::from(body_style));
        for style in &mut plan.doc_info.styles {
            let next = swap(style.next_style_id);
            if style.next_style_id != next {
                style.next_style_id = next;
                style.raw_data = (format == DocumentFormat::Hwp).then(|| serialize_style(style));
            }
        }
        plan.doc_info.raw_stream_dirty = true;
        let section = &mut plan.sections[0];
        style_leaf_mut(&mut section.paragraphs[0], &native_path).unwrap().style_id = body_style;
        if let Some((_, path, expected)) = &expected_second {
            style_leaf_mut(&mut section.paragraphs[0], path).unwrap().style_id = expected.style_id;
        }
        if let Some((_, path, _)) = &expected_sibling {
            style_leaf_mut(&mut section.paragraphs[0], path).unwrap().style_id = body_style;
        }
        section.paragraphs[1].style_id = leaf_style;
        section.raw_stream = None;
        section.raw_provenance = None;
        let mut expected_sections = other_section_state(&plan, usize::MAX);
        if format == DocumentFormat::Hwp {
            let raw_digest = bytes_digest(&serialize_section(&plan.sections[0]));
            let model_digest = expected_sections[0].0;
            expected_sections[0] = (model_digest, Some(raw_digest), Some(SectionSeal { model_digest, raw_digest }));
        }
        let resources = document_resource_state(&plan);
        let mut edited = crate::open_document(&bytes).unwrap();
        let undo = edited.checkpoint().unwrap();
        assert_eq!(edited.move_paragraph_style(leaf_style, body_style), Ok(true));
        let after = edited.encode(format).unwrap();
        let redo = edited.checkpoint().unwrap();
        let reopened = EngineDocument::open(&after).unwrap();
        let definitions = reopened.paragraph_style_declarations();
        assert!(definitions.contains(&(body_style, "G038 중첩 셀".into())));
        assert!(definitions.contains(&(leaf_style, "G038 이웃 본문".into())));
        let (leaf, reopened_path) = resolve_leaf_model(&reopened.core, &address).unwrap();
        assert_eq!(reopened_path, native_path);
        assert_eq!(record_digest(leaf), record_digest(&expected_leaf));
        if let Some((right, path, expected)) = &expected_second {
            let (leaf, reopened_path) = resolve_leaf_model(&reopened.core, right).unwrap();
            assert_eq!(&reopened_path, path);
            assert_eq!(record_digest(leaf), record_digest(expected));
        }
        if let Some((sibling, path, expected)) = &expected_sibling {
            let (leaf, reopened_path) = resolve_leaf_model(&reopened.core, sibling).unwrap();
            assert_eq!(&reopened_path, path);
            assert_eq!(record_digest(leaf), record_digest(expected));
        }
        assert_eq!(reopened.body_paragraph_style(body), Ok(leaf_style));
        assert_eq!(reopened.next_paragraph_style(leaf_style), Ok(Some(body_style)));
        assert_eq!(reopened.next_paragraph_style(body_style), Ok(Some(leaf_style)));
        assert_eq!(other_section_state(reopened.core.document(), usize::MAX), expected_sections);
        assert!(document_resource_state(reopened.core.document()) == resources);
        assert_eq!(reopened.layout(PageRange(0..1)).unwrap(), layout);
        assert_eq!(reopened.project_table_cells(PageRange(0..1)).unwrap(), projection);
        edited.restore_checkpoint(&undo).unwrap();
        assert_eq!(edited.encode(format).unwrap(), before);
        edited.restore_checkpoint(&redo).unwrap();
        assert_eq!(edited.encode(format).unwrap(), after);
        assert_eq!(edited.move_paragraph_style(body_style, leaf_style), Ok(true));
        let restored = edited.inner.style_order_nested_leaves().unwrap();
        assert_eq!(restored, original.style_order_nested_leaves().unwrap());
        assert_eq!(original.encode(format).unwrap(), before);
    }

    #[test]
    fn g039_nested_style_staged_hwp() {
        exercise_g039_nested_style_stage(DocumentFormat::Hwp);
    }

    #[test]
    fn g039_nested_style_staged_hwpx() {
        exercise_g039_nested_style_stage(DocumentFormat::Hwpx);
    }

    #[test]
    #[ignore = "requires an isolated empty fixture directory"]
    fn g039_export_nested_style_fixtures() {
        use std::io::Write;
        let directory = std::path::PathBuf::from(std::env::var_os("JUEONY_G039_SYNTHETIC_FIXTURES").unwrap());
        let (fixture, _, _, _) = nested_style_fixture();
        for (format, name) in [(DocumentFormat::Hwp, "nested.hwp"), (DocumentFormat::Hwpx, "nested.hwpx")] {
            std::fs::File::create_new(directory.join(name)).unwrap()
                .write_all(&fixture.encode(format).unwrap()).unwrap();
        }
    }

    fn nested_style_fixture() -> (EngineDocument, NestedCellAddress, u8, u16) {
        use ::rhwp::model::paragraph::{CharShapeRef, LineSeg};

        let mut fixture = sample();
        let target = fixture.nested_cell_sources().find(|(_, text)| *text == "한📝한").unwrap().0;
        let (paragraph, path) = resolve_leaf_model(&fixture.core, &target).unwrap();
        let base = paragraph.style_id;
        let id = fixture.create_paragraph_style(base, "G039 중첩 상속").unwrap();
        let (shape, inherited) = fixture.paragraph_style_shape_ids(id).unwrap();
        let model = fixture.core.document_mut();
        let direct = (0..model.doc_info.char_shapes.len() as u32).find(|&id| id != u32::from(inherited)).unwrap();
        let section = &mut model.sections[target.anchor.section];
        let paragraph = style_leaf_mut(&mut section.paragraphs[target.anchor.paragraph], &path).unwrap();
        paragraph.style_id = id;
        paragraph.para_shape_id = shape;
        paragraph.char_shapes = vec![
            CharShapeRef { start_pos: 0, char_shape_id: u32::from(inherited) },
            CharShapeRef { start_pos: paragraph.char_offsets[2], char_shape_id: direct },
        ];
        paragraph.line_segs = vec![LineSeg {
            line_height: 1000, text_height: 1000, baseline_distance: 850,
            line_spacing: 600, segment_width: 9000, tag: 393216, ..LineSeg::default()
        }];
        section.raw_stream = None;

        let fixture = EngineDocument::open(&fixture.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        (fixture, target, id, shape)
    }

    fn exercise_g039_nested_style_stage(format: DocumentFormat) {
        use ::rhwp::model::{raw_provenance::{record_digest, section_model_digest}, style::{Alignment, ParaShapeMods}};
        use super::super::preservation::{document_resource_state, raw_section_can_rebuild};
        let (fixture, target, id, shape) = nested_style_fixture();
        let mut source = EngineDocument::open(&fixture.encode(format).unwrap()).unwrap();
        let before = source.encode(format).unwrap();
        let original = source.core.document();
        let (owner, native_path) = resolve_leaf_model(&source.core, &target).unwrap();
        assert_eq!((owner.style_id, owner.para_shape_id), (id, shape));
        assert!(!owner.line_segs.is_empty());
        assert!(source.plain_body_style_alignment(id).is_err());
        let mut protected = target.clone();
        protected.path[0].column = 1;
        assert!(matches!(resolve_leaf_model(&source.core, &protected), Err(EditDocumentError::UnsupportedContent)));

        let mut plan = original.clone();
        let section = &original.sections[target.anchor.section];
        assert!(raw_section_can_rebuild(section, &super::super::preservation::copy_section_model(section)),
            "{format:?}: nested source body stream cannot be rebuilt exactly");
        let shape_before = &original.doc_info.para_shapes[usize::from(shape)];
        let alignment = if shape_before.alignment == Alignment::Center { Alignment::Left } else { Alignment::Center };
        let desired = ParaShapeMods { alignment: Some(alignment), ..Default::default() }.apply_to(shape_before);
        let replacement = super::super::paragraph_alignment::stage_alignment_shape(&mut plan.doc_info, id, format, desired).unwrap();
        let section = &mut plan.sections[target.anchor.section];
        style_leaf_mut(&mut section.paragraphs[target.anchor.paragraph], &native_path).unwrap().para_shape_id = replacement;
        section.raw_stream = None;
        let expected_section = section_model_digest(section);
        let expected_resources = document_resource_state(&plan);
        let mut staged = EngineDocument::create(NewDocument::default()).unwrap();
        staged.core.set_document(plan);
        let reopened = EngineDocument::open(&staged.encode(format).unwrap()).unwrap();
        let actual = reopened.core.document();
        let actual_owner = resolve_leaf_model(&reopened.core, &target).unwrap().0;
        let mut expected_owner = owner.clone();
        expected_owner.para_shape_id = replacement;
        assert_eq!(record_digest(actual_owner), record_digest(&expected_owner), "{format:?}: target owner");
        assert_eq!(section_model_digest(&actual.sections[target.anchor.section]), expected_section, "{format:?}: section");
        assert!(document_resource_state(actual) == expected_resources, "{format:?}: resources");
        let mut old_layout = source.layout(crate::PageRange(0..1)).unwrap();
        let mut new_layout = reopened.layout(crate::PageRange(0..1)).unwrap();
        assert_eq!(old_layout.total_pages, 1);
        assert_eq!(new_layout.total_pages, 1);
        let old_runs = &mut old_layout.pages[0].text;
        let new_runs = &mut new_layout.pages[0].text;
        assert_eq!(old_runs.len(), new_runs.len());
        let mut moved = String::new();
        for (old, new) in old_runs.iter().zip(new_runs.iter_mut()) {
            if (new.bounds.x - old.bounds.x).abs() > 0.05 {
                moved.push_str(&old.text);
                new.bounds.x = old.bounds.x;
            }
        }
        assert_eq!(moved, "한📝한", "{format:?}: exactly the target text must move");
        assert_eq!(old_layout, new_layout, "{format:?}: other layout");
        assert_eq!(source.encode(format).unwrap(), before, "{format:?}: origin");
        let (_, old_alignment) = source.nested_leaf_style_alignment(&target, id).unwrap();
        let requested = super::super::paragraph_alignment::public_alignment(alignment);
        assert_ne!(requested, old_alignment);
        assert_eq!(source.set_nested_leaf_style_alignment(&protected, id, shape, requested), Err(STYLE_UNSUPPORTED));
        assert_eq!(source.set_nested_leaf_style_alignment(&target, id, u16::MAX, requested), Err(STYLE_UNSUPPORTED));
        assert_eq!(source.encode(format).unwrap(), before);
        let undo = source.checkpoint().unwrap();
        assert_eq!(source.set_nested_leaf_style_alignment(&target, id, shape, requested), Ok(true));
        let saved = EngineDocument::open(&source.encode(format).unwrap()).unwrap();
        assert_eq!(saved.nested_leaf_style_alignment(&target, id), Ok((replacement, requested)));
        assert_eq!(section_model_digest(&saved.core.document().sections[0]), expected_section);
        assert!(document_resource_state(saved.core.document()) == expected_resources);
        source.restore_checkpoint(&undo).unwrap();
        assert_eq!(source.encode(format).unwrap(), before);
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
