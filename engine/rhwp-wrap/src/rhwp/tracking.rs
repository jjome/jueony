//! 변경 내용 추적, 문서 비교 and 문서 이력 over the engine's model.
//!
//! A view that hides a part of the document (원본, 최종본, or either with the 안내문 on) shows a
//! document without it; the whole one stays in [`TrackState`], is what gets saved, and takes in
//! every edit made in the view.

use std::sync::Arc;

use ::rhwp::document_core::document_compare::{compare_documents, DifferenceKind, DifferenceSide};
use ::rhwp::document_core::track_changes::{track_items, track_record_list, TrackChoice, TrackSession, TrackView, OBJECT};
use ::rhwp::model::doc_history::HistoryVersion;
use ::rhwp::model::document::Document;
use ::rhwp::model::track_change::{
    TrackPassword, CHAR_SHAPE, FLAG_FINAL, FLAG_ON, FLAG_ORIGINAL, FLAG_SHOW, HEADER_TRACKS, PARA_SHAPE,
};
use ::rhwp::DocumentCore;

use super::{EngineCheckpoint, EngineDocument};
use crate::{DocumentFormat, EditDocumentError, EncodeDocumentError};

/// What the chosen view leaves out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TrackingView {
    pub hide_inserted: bool,
    pub hide_deleted: bool,
    /// 원본: formatting as it was.
    pub old_shapes: bool,
    /// Neither insertions nor deletions are pointed out (원본, 최종본).
    pub plain: bool,
}

/// Who edits, when, and what is recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackingSession {
    pub author: String,
    /// Local year, month, day, hour, minute.
    pub now: [u16; 5],
    /// Formatting changes are recorded too.
    pub formats: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackingChoice {
    All,
    /// Every change but those of these kinds.
    Except(Vec<u8>),
    Ids(Vec<u32>),
}

/// One stretch of a tracked change.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackedChange {
    pub id: u32,
    /// 16 insertion, 17 deletion, 18 character shape, 19 paragraph shape, 20 a table or another object.
    pub kind: u8,
    /// The view leaves it out; its box has no width and stands where it would be.
    pub hidden: bool,
    pub author: String,
    pub time: [u16; 5],
    pub text: String,
    /// What a shape or object change changed.
    pub note: String,
    /// Section, paragraph, then (control, list, paragraph) for each level inside.
    pub place: Vec<usize>,
    pub start: usize,
    pub end: usize,
    /// Page, left, top, right, height of each line, in page pixels.
    pub boxes: Vec<(u32, f64, f64, f64, f64)>,
    /// Whether its lines run down the page.
    pub turned: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DocumentDifference {
    /// 0 insertion, 1 deletion, 2 change, 3 character shape, 4 paragraph shape, 5 object.
    pub kind: u8,
    pub part: &'static str,
    pub note: String,
    pub old_text: String,
    pub new_text: String,
    pub old_place: Vec<usize>,
    pub old_range: (usize, usize),
    pub new_place: Vec<usize>,
    pub new_range: (usize, usize),
    pub old_boxes: Vec<(u32, f64, f64, f64, f64)>,
    pub new_boxes: Vec<(u32, f64, f64, f64, f64)>,
}

/// A version the document keeps inside itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeptVersion {
    pub number: u32,
    /// Local year, month, day of week, day, hour, minute, second, millisecond.
    pub time: [u16; 8],
    pub author: String,
    pub description: String,
    pub locked: bool,
    pub auto_save: bool,
}

#[derive(Default)]
pub(super) struct TrackState {
    /// The whole document, while the view hides a part of it.
    pub(super) full: Option<Arc<Document>>,
    view: TrackingView,
    fresh: u32,
}

impl TrackState {
    fn view(&self) -> TrackView {
        TrackView {
            hide_inserted: self.view.hide_inserted,
            hide_deleted: self.view.hide_deleted,
            old_shapes: self.view.old_shapes,
            fresh: self.fresh,
        }
    }
}

const FAILED: EditDocumentError = EditDocumentError::EditFailed;

impl EngineDocument {
    /// The document as it is saved.
    pub(crate) fn whole(&self) -> &Document {
        self.track.full.as_deref().unwrap_or_else(|| self.core.document())
    }

    fn show(&mut self, full: Document) -> Result<(), EditDocumentError> {
        let fresh = full.doc_info.track_records().len() as u32 + 1;
        self.show_from(full, fresh)
    }

    /// Shows `full`; insertions with number `fresh` or above stay visible in any view.
    fn show_from(&mut self, full: Document, fresh: u32) -> Result<(), EditDocumentError> {
        self.track.fresh = fresh;
        let view = self.track.view();
        match self.core.show_tracked(full, &view) {
            Ok(kept) => {
                self.track.full = kept.map(Arc::new);
                Ok(())
            }
            Err(full) => {
                // A view that cannot be made shows everything instead.
                self.track.view = TrackingView::default();
                let view = self.track.view();
                let _ = self.core.show_tracked(*full, &view);
                self.track.full = None;
                Err(EditDocumentError::UnsupportedContent)
            }
        }
    }

    pub(crate) fn tracking_on(&self) -> bool {
        self.whole().doc_info.track_flags() & FLAG_ON != 0
    }

    pub(crate) fn has_tracked_changes(&self) -> bool {
        self.whole().doc_info.has_track_records()
    }

    /// Carries the marks over the edit made since `checkpoint`, and records it when tracking is on.
    /// On an error the document is as it was at the checkpoint.
    pub(crate) fn record_tracked_edit(
        &mut self, checkpoint: &EngineCheckpoint, session: &TrackingSession,
    ) -> Result<(), EditDocumentError> {
        let recording = self.tracking_on();
        if !recording && !self.has_tracked_changes() {
            return Ok(());
        }
        let index = self.checkpoint_index(checkpoint).map_err(|_| FAILED)?;
        let snapshot = self.checkpoints[index].snapshot;
        let full = self.track.full.clone();
        let fresh = self.whole().doc_info.track_records().len() as u32 + 1;
        let session = TrackSession {
            author: session.author.clone(),
            now: session.now,
            recording,
            shapes: session.formats,
            view: if full.is_some() { self.track.view() } else { TrackView::default() },
        };
        match self.core.record_tracked_edit(snapshot, full.as_deref(), session) {
            Ok(whole) => {
                self.track.full = whole.map(Arc::new);
                // The first change made in a view that hides a part of the document.
                if self.track.full.is_none() && self.track.view().hides() && self.has_tracked_changes() {
                    let whole = self.core.document().clone();
                    self.show_from(whole, fresh)?;
                }
                Ok(())
            }
            Err(()) => {
                self.restore_checkpoint(checkpoint).map_err(|_| EditDocumentError::RecoveryFailed)?;
                Err(EditDocumentError::UnsupportedContent)
            }
        }
    }

    /// After a checkpoint came back, shows its whole document in the present view.
    pub(crate) fn restore_tracked(&mut self, full: Option<Arc<Document>>) {
        let hides = self.track.view().hides();
        if full.is_none() && !hides {
            self.track.full = None;
            return;
        }
        let whole = full.map_or_else(|| self.core.document().clone(), |full| (*full).clone());
        if hides && !whole.doc_info.has_track_records() && self.track.full.is_none() {
            return;
        }
        let _ = self.show(whole);
    }

    pub(crate) fn tracking_view(&self) -> TrackingView {
        self.track.view
    }

    /// Shows the document in `view`. Not an edit.
    pub(crate) fn set_tracking_view(&mut self, view: TrackingView) -> Result<(), EditDocumentError> {
        let before = self.track.view();
        self.track.view = view;
        let whole = self.whole();
        let flags = whole.doc_info.track_flags() & !(FLAG_ORIGINAL | FLAG_FINAL) | FLAG_SHOW;
        let flags = match (view.plain, view.old_shapes) {
            (true, true) => flags & !FLAG_SHOW | FLAG_ORIGINAL,
            (true, false) => flags | FLAG_FINAL,
            _ => flags,
        };
        let tracked = whole.doc_info.has_track_records();
        if tracked || whole.doc_info.track_flags() & FLAG_ON != 0 {
            self.set_flags(flags);
        }
        if !tracked || (before == self.track.view() && !before.hides()) {
            return Ok(());
        }
        let whole = self.whole().clone();
        self.show(whole)
    }

    fn set_flags(&mut self, flags: u32) {
        if self.core.document().doc_info.track_flags() != flags {
            self.core.document_mut().doc_info.set_track_flags(flags);
        }
        if let Some(full) = self.track.full.as_mut() {
            if full.doc_info.track_flags() != flags {
                Arc::make_mut(full).doc_info.set_track_flags(flags);
            }
        }
    }

    /// Turns recording on or off.
    pub(crate) fn set_tracking(&mut self, on: bool) {
        let flags = self.whole().doc_info.track_flags();
        self.set_flags(if on { flags | FLAG_ON } else { flags & !FLAG_ON });
        let tracked = on || self.has_tracked_changes();
        self.core.document_mut().header.set_property(HEADER_TRACKS, tracked);
        if let Some(full) = self.track.full.as_mut() {
            Arc::make_mut(full).header.set_property(HEADER_TRACKS, tracked);
        }
    }

    pub(crate) fn tracking_protected(&self) -> bool {
        self.whole().doc_info.track_password().is_some()
    }

    pub(crate) fn tracking_password_matches(&self, password: &str) -> bool {
        self.whole().doc_info.track_password().is_none_or(|stored| stored.matches(password))
    }

    pub(crate) fn set_tracking_password(&mut self, password: Option<&str>) -> Result<(), EditDocumentError> {
        let stored = match password {
            Some(password) => Some(TrackPassword::new(password).ok_or(FAILED)?),
            None => None,
        };
        let flags = self.whole().doc_info.track_flags();
        self.core.document_mut().doc_info.set_track_setting(flags, stored.as_ref());
        if let Some(full) = self.track.full.as_mut() {
            Arc::make_mut(full).doc_info.set_track_setting(flags, stored.as_ref());
        }
        Ok(())
    }

    /// 적용 (`apply`) or 적용 안 함 for the chosen changes. Whether anything changed.
    pub(crate) fn resolve_tracked(&mut self, choice: &TrackingChoice, apply: bool) -> Result<bool, EditDocumentError> {
        let choice = match choice {
            TrackingChoice::All => TrackChoice::All,
            TrackingChoice::Except(kinds) => TrackChoice::Except(kinds.clone()),
            TrackingChoice::Ids(ids) => TrackChoice::Ids(ids.clone()),
        };
        let Some(full) = self.track.full.take() else {
            return self.core.resolve_tracked(None, &choice, apply).map_err(|()| FAILED);
        };
        let mut whole = (*full).clone();
        let result = self.core.resolve_tracked(Some(&mut whole), &choice, apply);
        match result {
            Ok(true) => {
                self.show(whole)?;
                Ok(true)
            }
            Ok(false) => {
                self.track.full = Some(full);
                Ok(false)
            }
            Err(()) => {
                self.track.full = Some(full);
                Err(FAILED)
            }
        }
    }

    pub(crate) fn tracked_changes(&self) -> Vec<TrackedChange> {
        let whole = self.whole();
        let records = track_record_list(whole);
        let shapes = &whole.doc_info.char_shapes;
        track_items(whole, &self.track.view()).into_iter().filter_map(|item| {
            let (record, author) = records.get((item.id as usize).checked_sub(1)?)?;
            let note = match item.kind {
                CHAR_SHAPE => {
                    let pair = (shapes.get(record.old_shape as usize), shapes.get(record.shape as usize));
                    let mut notes = Vec::new();
                    if let (Some(old), Some(new)) = pair {
                        if old.font_ids != new.font_ids {
                            notes.push("글꼴".to_owned());
                        }
                        if old.base_size != new.base_size {
                            notes.push(format!("크기 {}pt", f64::from(new.base_size) / 100.0));
                        }
                        for (name, differs) in [
                            ("진하게", old.bold != new.bold), ("기울임", old.italic != new.italic),
                            ("밑줄", old.underline_type != new.underline_type), ("취소선", old.strikethrough != new.strikethrough),
                            ("글자 색", old.text_color != new.text_color), ("장평", old.ratios != new.ratios),
                            ("자간", old.spacings != new.spacings),
                        ] {
                            if differs {
                                notes.push(name.to_owned());
                            }
                        }
                    }
                    if notes.is_empty() { "글자 모양".to_owned() } else { notes.join(", ") }
                }
                PARA_SHAPE => "문단 모양".to_owned(),
                _ => item.note,
            };
            let boxes = if item.kind == OBJECT {
                self.object_change_boxes(&item.place, item.start, item.end)
            } else {
                self.core.place_boxes(&item.place, item.start, if item.hidden { item.start } else { item.end })
            };
            let turned = self.core.place_is_turned(&item.place);
            Some(TrackedChange {
                turned, id: item.id, kind: item.kind, hidden: item.hidden, author: author.clone(), time: record.time,
                text: item.text, note, place: item.place, start: item.start, end: item.end, boxes,
            })
        }).collect()
    }

    /// Where a changed cell's text starts and ends. A change can name many cells, so the lines
    /// between are not looked up.
    fn object_change_boxes(&self, place: &[usize], start: usize, end: usize) -> Vec<(u32, f64, f64, f64, f64)> {
        let Some((page, x, y, height)) = self.core.place_rect(place, start) else { return Vec::new() };
        if self.core.place_is_turned(place) {
            return vec![(page, x, y, x + height, 0.0)];
        }
        let right = (end > start).then(|| self.core.place_rect(place, end)).flatten()
            .filter(|(last, right, top, _)| *last == page && (top - y).abs() < 0.5 && *right > x)
            .map_or(x, |(_, right, ..)| right);
        vec![(page, x, y, right, height)]
    }

    /// Every difference from this document to `newer`.
    pub(crate) fn differences_to(&self, newer: &Self) -> Vec<DocumentDifference> {
        let boxes = |core: &DocumentCore, side: &DifferenceSide| core.place_boxes(&side.place, side.start, side.end);
        compare_documents(self.core.document(), newer.core.document()).into_iter().map(|found| DocumentDifference {
            kind: match found.kind {
                DifferenceKind::Inserted => 0,
                DifferenceKind::Deleted => 1,
                DifferenceKind::Changed => 2,
                DifferenceKind::CharacterFormat => 3,
                DifferenceKind::ParagraphFormat => 4,
                DifferenceKind::Object => 5,
            },
            part: found.part,
            note: found.note,
            old_boxes: boxes(&self.core, &found.old),
            new_boxes: boxes(&newer.core, &found.new),
            old_text: found.old.text,
            new_text: found.new.text,
            old_place: found.old.place,
            old_range: (found.old.start, found.old.end),
            new_place: found.new.place,
            new_range: (found.new.start, found.new.end),
        }).collect()
    }

    /// The boxes of characters `start..end` of the paragraph at `place`.
    pub(crate) fn place_boxes(&self, place: &[usize], start: usize, end: usize) -> Vec<(u32, f64, f64, f64, f64)> {
        self.core.place_boxes(place, start, end)
    }

    /// Where the caret goes to leave the shown deletion right behind (`back`) or in front of it:
    /// the byte past it in a body paragraph or, with `cell`, a cell paragraph of the body.
    pub(crate) fn past_tracked_deletion(
        &self, body: Option<crate::BodyParagraph>, cell: Option<crate::CellParagraph>, byte: usize, back: bool,
    ) -> Option<usize> {
        let paragraph = match (body, cell) {
            (Some(body), _) => super::body_paragraph(&self.core, body)?,
            (_, Some(cell)) => {
                let table = super::body_table(&self.core, cell.table)?;
                super::cell_origin(table, cell.row, cell.column)?.paragraphs.get(cell.paragraph)?
            }
            _ => return None,
        };
        let deleted = |index: usize| {
            paragraph.char_offsets.get(index).is_some_and(|at| paragraph.track.iter().any(|span| {
                span.kind == ::rhwp::model::track_change::DELETE && span.start <= *at && *at < span.end
            }))
        };
        let text = paragraph.text.as_str();
        let count = text.chars().count();
        let start = text.get(..byte)?.chars().count();
        let mut index = start;
        if back {
            while index > 0 && deleted(index - 1) {
                index -= 1;
            }
        } else {
            while index < count && deleted(index) {
                index += 1;
            }
        }
        (index != start).then(|| text.char_indices().nth(index).map_or(text.len(), |(at, _)| at))
    }

    /// A document of its own holding `document`, to write it to a file.
    fn detached(&self, document: &Document) -> Self {
        Self {
            core: self.core.detached_tracked(document),
            checkpoints: Vec::new(), field_typing: None,
            opened_format: self.opened_format,
            page_hide_identity: Arc::new(()),
            bound_hwpx_body_ids: None,
            bound_hwpx_column_ids: None,
            reference_folder: Default::default(),
            track: TrackState::default(),
        }
    }

    /// A document of its own that draws what this one shows, made ready by `lay_out` on the
    /// thread that will draw it.
    pub(crate) fn output_copy(&self) -> Self {
        Self {
            core: self.core.output_copy(),
            checkpoints: Vec::new(), field_typing: None,
            opened_format: self.opened_format,
            page_hide_identity: Arc::new(()),
            bound_hwpx_body_ids: None,
            bound_hwpx_column_ids: None,
            reference_folder: Default::default(),
            track: TrackState::default(),
        }
    }

    /// The whole document as one that can be written to a file on another thread; None when this
    /// document's files need what only the document itself knows.
    pub(crate) fn encoding_copy(&self) -> Option<Self> {
        if self.bound_hwpx_body_ids.is_some() || self.bound_hwpx_column_ids.is_some() {
            return None;
        }
        match self.track.full.as_deref() {
            Some(full) => Some(self.detached(full)),
            None => Some(self.output_copy()),
        }
    }

    pub(crate) fn lay_out_output_copy(&mut self) -> bool {
        self.core.lay_out_output_copy()
    }

    /// The document to save while a view hides a part of it.
    pub(crate) fn detached_whole(&self) -> Option<Self> {
        self.track.full.as_deref().map(|full| self.detached(full))
    }

    pub(crate) fn kept_versions(&self) -> Vec<KeptVersion> {
        self.whole().history_versions().into_iter().map(|version| KeptVersion {
            number: version.number, time: version.time, author: version.author, description: version.description,
            locked: version.locked, auto_save: version.auto_save,
        }).collect()
    }

    fn change_whole(&mut self, change: impl Fn(&mut Document)) {
        change(self.core.document_mut());
        if let Some(full) = self.track.full.as_mut() {
            change(Arc::make_mut(full));
        }
    }

    /// 새 버전으로 저장: keeps the document as it is now, as a file of `format`.
    pub(crate) fn keep_version(&mut self, version: KeptVersion, format: DocumentFormat) -> Result<(), EncodeDocumentError> {
        let file = self.detached(&self.whole().without_history()).encode(format)?;
        let version = HistoryVersion {
            number: 0, time: version.time, author: version.author, description: version.description,
            locked: version.locked, auto_save: version.auto_save, difference: None, file: Some(file),
        };
        let mut whole = self.whole().clone();
        whole.keep_version(version);
        let (streams, parts, header) = (whole.extra_streams, whole.hwpx_aux_entries, whole.header);
        self.change_whole(|document| {
            document.extra_streams.clone_from(&streams);
            document.hwpx_aux_entries.clone_from(&parts);
            document.header = header.clone();
        });
        Ok(())
    }

    pub(crate) fn remove_version(&mut self, number: u32) -> bool {
        let mut whole = self.whole().clone();
        if !whole.remove_version(number) {
            return false;
        }
        let (streams, parts, header) = (whole.extra_streams, whole.hwpx_aux_entries, whole.header);
        self.change_whole(|document| {
            document.extra_streams.clone_from(&streams);
            document.hwpx_aux_entries.clone_from(&parts);
            document.header = header.clone();
        });
        true
    }

    /// 저장할 때 자동 저장 is kept with every version. Whether it changed.
    pub(crate) fn set_version_auto_save(&mut self, on: bool) -> bool {
        let mut whole = self.whole().clone();
        let mut versions = whole.history_versions();
        if versions.is_empty() || versions.iter().all(|version| version.auto_save == on) {
            return false;
        }
        for version in &mut versions {
            version.auto_save = on;
        }
        let last = whole.history_last_document();
        whole.set_history_versions(&versions, last.as_deref());
        let (streams, parts) = (whole.extra_streams, whole.hwpx_aux_entries);
        self.change_whole(|document| {
            document.extra_streams.clone_from(&streams);
            document.hwpx_aux_entries.clone_from(&parts);
        });
        true
    }

    /// Version `number` as an HWP or HWPX file.
    pub(crate) fn version_bytes(&self, number: u32) -> Option<Vec<u8>> {
        let file = self.whole().version_file(number)?;
        if matches!(::rhwp::parser::detect_format(&file), ::rhwp::parser::FileFormat::Hwp | ::rhwp::parser::FileFormat::Hwpx) {
            return Some(file);
        }
        let core = DocumentCore::from_bytes(&file).ok()?;
        core.export_hwpx_native_with_report().ok().map(|document| document.into_bytes())
    }
}
