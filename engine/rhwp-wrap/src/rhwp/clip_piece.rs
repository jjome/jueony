//! What a copy takes and a paste puts in: text with its tables, pictures, shapes, equations,
//! charts and notes, a block of cells, chosen objects, or a page. A piece leaves as a small file
//! of its own with HTML, RTF and plain text beside it, and any such file or HTML comes back in the
//! body or in a table cell. Deleting the same selections and 모양 복사 work on the same places.
use ::rhwp::document_core::{ClipCell, ClipPieceData, ClipPoint, ClipShapeParts};

use super::EngineDocument;
use crate::{BodyObjectAddress, BodyParagraph, CellPathStep, DocumentFormat, EditDocumentError};

/// A place in a body paragraph or, with `path` steps, in a table cell's paragraph.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClipSpot {
    pub anchor: BodyParagraph,
    pub path: Vec<CellPathStep>,
    pub byte: usize,
}

/// A table: the paragraph `path` leads to (the body paragraph `anchor` when empty) holds it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClipTable {
    pub anchor: BodyParagraph,
    pub path: Vec<CellPathStep>,
    pub control: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClipSource {
    /// From `start` to `end`, in the body (any sections) or in one cell.
    Text { start: ClipSpot, end: ClipSpot },
    /// The cells of rows and columns first to last, both included.
    Cells { table: ClipTable, rows: (u16, u16), columns: (u16, u16) },
    Objects(Vec<BodyObjectAddress>),
    /// What one page shows.
    Page(u32),
}

/// A copied piece in every form another program may want.
#[derive(Clone, Debug, Default)]
pub struct ClipPiece {
    /// A file Jueony reads back; its first paragraph only holds the section's settings.
    pub document: Vec<u8>,
    pub html: String,
    pub rtf: Vec<u8>,
    pub text: String,
    /// The stored picture when the piece is exactly one picture.
    pub picture: Option<Vec<u8>>,
}

#[derive(Clone, Copy, Debug)]
pub enum ClipContent<'a> {
    /// [`ClipPiece::document`].
    Piece(&'a [u8]),
    /// Another program's HWP or HWPX file.
    Document(&'a [u8]),
    Html(&'a str),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClipPlace {
    /// At a caret, or over a selection.
    Text { start: ClipSpot, end: ClipSpot },
    /// The copied cells over the cells from `row` and `column` on (셀 붙이기: 덮어쓰기, 내용만 덮어쓰기).
    Cells { table: ClipTable, row: u16, column: u16, content_only: bool },
    /// A page of its own after this one.
    Page(u32),
}

/// Which shapes 모양 복사 puts on its target.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ShapeCopyParts {
    pub characters: bool,
    pub paragraphs: bool,
    pub character_style: bool,
    pub paragraph_style: bool,
    pub cell_properties: bool,
    pub cell_borders: bool,
    pub cell_fill: bool,
}

/// Changes to a body selection that may hold objects; `None` leaves a property alone.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpanFormat {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub strike: Option<bool>,
    /// (superscript, subscript).
    pub script: Option<(bool, bool)>,
    /// 1/100 pt.
    pub size: Option<i32>,
    pub fonts: Option<[u16; 7]>,
    pub color: Option<[u8; 3]>,
    /// White takes the shade away.
    pub shade: Option<[u8; 3]>,
    pub ratios: Option<[u8; 7]>,
    pub spacings: Option<[i8; 7]>,
    pub relative_sizes: Option<[u8; 7]>,
    pub offsets: Option<[i8; 7]>,
    pub alignment: Option<crate::ParagraphAlignment>,
    pub margin_left: Option<i32>,
    pub margin_right: Option<i32>,
    pub indent: Option<i32>,
    pub spacing_before: Option<i32>,
    pub spacing_after: Option<i32>,
    pub percent_line_spacing: Option<u16>,
}

use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};

impl EngineDocument {
    fn clip_path(&self, anchor: BodyParagraph, path: &[CellPathStep]) -> Result<Vec<(usize, usize, usize)>, EditDocumentError> {
        let mut steps = Vec::with_capacity(path.len());
        for step in path {
            let cell = self.core.clip_cell_index_native(anchor.section, anchor.paragraph, &steps, step.control, step.row, step.column)
                .ok_or(InvalidRange)?;
            steps.push((step.control, cell, step.paragraph));
        }
        Ok(steps)
    }

    fn clip_point(&self, spot: &ClipSpot) -> Result<ClipPoint, EditDocumentError> {
        let path = self.clip_path(spot.anchor, &spot.path)?;
        let mut point = ClipPoint { section: spot.anchor.section, para: spot.anchor.paragraph, path, offset: 0 };
        let text = self.core.clip_point_text_native(&point).ok_or(InvalidRange)?;
        point.offset = text.get(..spot.byte).ok_or(InvalidRange)?.chars().count();
        Ok(point)
    }

    /// The same place after an edit in its paragraph list: the steps before the last still hold.
    fn clip_spot(&self, at: &ClipPoint, near: &ClipSpot) -> Result<ClipSpot, EditDocumentError> {
        let text = self.core.clip_point_text_native(at).ok_or(EditFailed)?;
        let byte = text.char_indices().nth(at.offset).map_or(text.len(), |(index, _)| index);
        let mut path = near.path.clone();
        if let (Some(step), Some(last)) = (path.last_mut(), at.path.last()) {
            step.paragraph = last.2;
        }
        Ok(ClipSpot { anchor: BodyParagraph { section: at.section, paragraph: at.para }, path, byte })
    }

    /// The piece of this document `source` names; the document stays as it is.
    pub(crate) fn clip_piece(&self, source: &ClipSource) -> Result<ClipPiece, EditDocumentError> {
        let paragraphs = match source {
            ClipSource::Text { start, end } => self.core.clip_text_paragraphs_native(&self.clip_point(start)?, &self.clip_point(end)?),
            ClipSource::Cells { table, rows, columns } => {
                let path = self.clip_path(table.anchor, &table.path)?;
                self.core.clip_cell_paragraphs_native(table.anchor.section, table.anchor.paragraph, &path, table.control, *rows, *columns)
            }
            ClipSource::Objects(objects) => match objects.iter().any(|object| object.is_inner()) {
                false => self.core.clip_object_paragraphs_native(&clip_objects(objects)),
                true => self.core.clip_inner_object_paragraphs_native(&objects.iter().map(|object| {
                    let path = object.path();
                    (path.section, path.paragraph, super::inner_address::steps_of(&path), path.control)
                }).collect::<Vec<_>>()),
            },
            ClipSource::Page(page) => self.core.clip_page_paragraphs_native(*page),
        }.map_err(|_| InvalidRange)?;
        let ClipPieceData { document, html, rtf, text, picture } = self.core.clip_piece_native(&paragraphs).map_err(|_| UnsupportedContent)?;
        Ok(ClipPiece { document, html, rtf, text, picture })
    }

    /// Runs one clipboard edit; the document still saves in its own format afterwards, or it is
    /// left as it was.
    fn clip_edit<Outcome>(
        &mut self, edit: impl FnOnce(&mut Self) -> Result<Outcome, EditDocumentError>,
    ) -> Result<Outcome, EditDocumentError> {
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = edit(self).and_then(|outcome| {
            self.core.clip_renumber_notes_native();
            // Column ids read from a HWPX table name the columns as they were opened.
            self.bound_hwpx_column_ids = None;
            let saves = |format| self.encode(format).is_ok();
            let saved = match self.opened_format {
                Some(format) => saves(format),
                None => saves(DocumentFormat::Hwpx) || saves(DocumentFormat::Hwp),
            };
            if saved { Ok(outcome) } else { Err(EditFailed) }
        });
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result
    }

    /// Puts `content` at `place`; returns the caret after it.
    pub(crate) fn clip_paste(&mut self, content: ClipContent<'_>, place: &ClipPlace) -> Result<ClipSpot, EditDocumentError> {
        let spot = match place {
            ClipPlace::Text { start, end } => {
                self.clip_point(start)?;
                self.clip_point(end)?;
                start.clone()
            }
            ClipPlace::Cells { table, row, column, .. } => {
                let mut path = table.path.clone();
                path.push(CellPathStep { control: table.control, row: *row, column: *column, paragraph: 0 });
                ClipSpot { anchor: table.anchor, path, byte: 0 }
            }
            ClipPlace::Page(_) => ClipSpot { anchor: BodyParagraph { section: 0, paragraph: 0 }, path: Vec::new(), byte: 0 },
        };
        self.clip_edit(|this| {
            if let ClipPlace::Text { start, end } = place {
                if start != end {
                    let (from, to) = (this.clip_point(start)?, this.clip_point(end)?);
                    this.core.clip_delete_text_native(&from, &to).map_err(|_| EditFailed)?;
                }
            }
            let at = this.clip_point(&spot)?;
            let paragraphs = match content {
                ClipContent::Piece(bytes) => this.core.clip_load_document_native(bytes, true),
                ClipContent::Document(bytes) => this.core.clip_load_document_native(bytes, false),
                ClipContent::Html(html) => this.core.clip_load_html_native(html, &at),
            }.map_err(|_| UnsupportedContent)?;
            match place {
                ClipPlace::Text { .. } => {
                    let after = this.core.clip_insert_native(paragraphs, &at).map_err(|_| EditFailed)?;
                    this.clip_spot(&after, &spot)
                }
                ClipPlace::Cells { table, row, column, content_only } => {
                    let path = this.clip_path(table.anchor, &table.path)?;
                    this.core.clip_overwrite_cells_native(
                        &paragraphs, table.anchor.section, table.anchor.paragraph, &path, table.control, *row, *column, *content_only,
                    ).map_err(|_| EditFailed)?;
                    Ok(spot.clone())
                }
                ClipPlace::Page(page) => {
                    let after = this.core.clip_insert_page_native(paragraphs, *page).map_err(|_| EditFailed)?;
                    this.clip_spot(&after, &spot)
                }
            }
        })
    }

    /// Takes `source` out of the document, with every object and note in it; returns the caret
    /// left in its place. Cells are emptied, not removed.
    pub(crate) fn clip_delete(&mut self, source: &ClipSource) -> Result<ClipSpot, EditDocumentError> {
        let body = |section, paragraph| ClipSpot { anchor: BodyParagraph { section, paragraph }, path: Vec::new(), byte: 0 };
        match source {
            ClipSource::Text { start, end } => {
                let (from, to) = (self.clip_point(start)?, self.clip_point(end)?);
                self.clip_edit(|this| {
                    this.core.clip_delete_text_native(&from, &to).map_err(|_| EditFailed)?;
                    this.clip_spot(&from, start)
                })
            }
            ClipSource::Cells { table, rows, columns } => {
                let mut cells = Vec::new();
                for row in rows.0.min(rows.1)..=rows.0.max(rows.1) {
                    for column in columns.0.min(columns.1)..=columns.0.max(columns.1) {
                        let mut path = self.clip_path(table.anchor, &table.path)?;
                        let Some(cell) = self.core.clip_cell_index_native(
                            table.anchor.section, table.anchor.paragraph, &path, table.control, row, column,
                        ) else { continue };
                        path.push((table.control, cell, 0));
                        if !cells.contains(&path) {
                            cells.push(path);
                        }
                    }
                }
                let mut path = table.path.clone();
                path.push(CellPathStep { control: table.control, row: rows.0.min(rows.1), column: columns.0.min(columns.1), paragraph: 0 });
                let spot = ClipSpot { anchor: table.anchor, path, byte: 0 };
                self.clip_edit(|this| {
                    for path in cells {
                        let start = ClipPoint { section: table.anchor.section, para: table.anchor.paragraph, path, offset: 0 };
                        let mut end = start.clone();
                        while let Some(text) = this.core.clip_point_text_native(&end) {
                            end.offset = text.chars().count();
                            let mut next = end.clone();
                            if let Some(last) = next.path.last_mut() {
                                last.2 += 1;
                            }
                            if this.core.clip_point_text_native(&next).is_none() {
                                break;
                            }
                            end = next;
                        }
                        this.core.clip_delete_text_native(&start, &end).map_err(|_| EditFailed)?;
                    }
                    Ok(spot)
                })
            }
            ClipSource::Objects(objects) => {
                let first = objects.iter().map(|object| (object.anchor.section, object.anchor.paragraph)).min().ok_or(InvalidRange)?;
                self.clip_edit(|this| {
                    if objects.iter().any(|object| object.is_inner()) {
                        super::inner_address::remove_inner(&mut this.core, objects)?;
                    } else {
                        this.core.clip_delete_objects_native(&clip_objects(objects)).map_err(|_| EditFailed)?;
                    }
                    Ok(body(first.0, first.1))
                })
            }
            ClipSource::Page(page) => self.clip_edit(|this| {
                let at = this.core.clip_delete_page_native(*page).map_err(|_| EditFailed)?;
                Ok(body(at.section, at.para))
            }),
        }
    }

    /// Formats a body selection, whatever objects it holds.
    pub(crate) fn clip_format(&mut self, start: &ClipSpot, end: &ClipSpot, format: &SpanFormat) -> Result<(), EditDocumentError> {
        use ::rhwp::model::style::{Alignment, CharShapeMods, LineSpacingType, ParaShapeMods, UnderlineType};
        let (from, to) = (self.clip_point(start)?, self.clip_point(end)?);
        let rgb = |[red, green, blue]: [u8; 3]| u32::from(red) | u32::from(green) << 8 | u32::from(blue) << 16;
        let characters = CharShapeMods {
            bold: format.bold,
            italic: format.italic,
            underline_type: format.underline.map(|on| if on { UnderlineType::Bottom } else { UnderlineType::None }),
            strikethrough: format.strike,
            superscript: format.script.map(|script| script.0),
            subscript: format.script.map(|script| script.1),
            base_size: format.size,
            font_ids: format.fonts,
            text_color: format.color.map(rgb),
            shade_color: format.shade.map(|color| if color == [255; 3] { u32::MAX } else { rgb(color) }),
            ratios: format.ratios,
            spacings: format.spacings,
            relative_sizes: format.relative_sizes,
            char_offsets: format.offsets,
            ..Default::default()
        };
        let paragraphs = ParaShapeMods {
            alignment: format.alignment.map(|alignment| match alignment {
                crate::ParagraphAlignment::Justify => Alignment::Justify,
                crate::ParagraphAlignment::Left => Alignment::Left,
                crate::ParagraphAlignment::Right => Alignment::Right,
                crate::ParagraphAlignment::Center => Alignment::Center,
                crate::ParagraphAlignment::Distribute => Alignment::Distribute,
                crate::ParagraphAlignment::Split => Alignment::Split,
            }),
            margin_left: format.margin_left,
            margin_right: format.margin_right,
            indent: format.indent,
            spacing_before: format.spacing_before,
            spacing_after: format.spacing_after,
            line_spacing: format.percent_line_spacing.map(i32::from),
            line_spacing_type: format.percent_line_spacing.map(|_| LineSpacingType::Percent),
            ..Default::default()
        };
        let letters = SpanFormat {
            alignment: None, margin_left: None, margin_right: None, indent: None, spacing_before: None, spacing_after: None,
            percent_line_spacing: None, ..*format
        };
        let has_characters = letters != SpanFormat::default();
        let has_paragraphs = SpanFormat { alignment: None, ..letters } != *format;
        self.clip_edit(|this| {
            this.core.clip_format_native(
                &from, &to, has_characters.then_some(&characters), has_paragraphs.then_some(&paragraphs),
            ).map_err(|_| EditFailed)
        })
    }

    /// 모양 복사: a sample of the letter at `at`, with `cell` also of its cell.
    pub(crate) fn clip_shape_sample(&self, at: &ClipSpot, cell: bool) -> Result<Vec<u8>, EditDocumentError> {
        let point = self.clip_point(at)?;
        let sample = self.core.clip_shape_sample_native(&point, cell).map_err(|_| InvalidRange)?;
        Ok(self.core.clip_piece_native(&sample).map_err(|_| UnsupportedContent)?.document)
    }

    /// 모양 붙이기: puts the shapes of `sample` on `target`.
    pub(crate) fn clip_apply_shapes(&mut self, sample: &[u8], parts: ShapeCopyParts, target: &ClipSource) -> Result<bool, EditDocumentError> {
        let parts = ClipShapeParts {
            characters: parts.characters, paragraphs: parts.paragraphs, character_style: parts.character_style,
            paragraph_style: parts.paragraph_style, cell_properties: parts.cell_properties, cell_borders: parts.cell_borders,
            cell_fill: parts.cell_fill,
        };
        let mut texts = Vec::new();
        let mut cells: Vec<ClipCell> = Vec::new();
        match target {
            ClipSource::Text { start, end } => texts.push((self.clip_point(start)?, self.clip_point(end)?)),
            ClipSource::Cells { table, rows, columns } => {
                let path = self.clip_path(table.anchor, &table.path)?;
                for row in rows.0.min(rows.1)..=rows.0.max(rows.1) {
                    for column in columns.0.min(columns.1)..=columns.0.max(columns.1) {
                        let (section, para) = (table.anchor.section, table.anchor.paragraph);
                        let Some(cell) = self.core.clip_cell_index_native(section, para, &path, table.control, row, column) else { continue };
                        let at = ClipCell { section, para, path: path.clone(), control: table.control, cell };
                        if cells.contains(&at) {
                            continue;
                        }
                        cells.push(at);
                        for paragraph in 0.. {
                            let mut inner = path.clone();
                            inner.push((table.control, cell, paragraph));
                            let start = ClipPoint { section, para, path: inner, offset: 0 };
                            let Some(text) = self.core.clip_point_text_native(&start) else { break };
                            let end = ClipPoint { offset: text.chars().count(), ..start.clone() };
                            texts.push((start, end));
                        }
                    }
                }
            }
            ClipSource::Objects(_) | ClipSource::Page(_) => return Err(UnsupportedContent),
        }
        self.clip_edit(|this| this.core.clip_apply_shapes_native(sample, parts, &texts, &cells).map_err(|_| EditFailed))
    }
}

fn clip_objects(objects: &[BodyObjectAddress]) -> Vec<(usize, usize, usize)> {
    objects.iter().map(|object| (object.anchor.section, object.anchor.paragraph, object.control)).collect()
}
