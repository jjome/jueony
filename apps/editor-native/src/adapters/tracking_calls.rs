//! 변경 내용 추적, 문서 비교 and kept versions between the editor's values and the engine's.

use rhwp_wrap::{Document, DocumentCheckpoint, TrackingChoice, TrackingSession, TrackingView};

use super::{edit_error, encode_error, local_moment};
use crate::contracts::{DocumentError, DocumentFormat};
use crate::tracked_changes::{
    DifferenceKind, DocumentDifference, KeptVersion, LineBox, TrackChoice, TrackStatus, TrackView, TrackedChange, TrackedKind,
};

fn kind_number(kind: TrackedKind) -> u8 {
    match kind {
        TrackedKind::Inserted => 16,
        TrackedKind::Deleted => 17,
        TrackedKind::CharacterShape => 18,
        TrackedKind::ParagraphShape => 19,
        TrackedKind::Object => 20,
    }
}

pub(super) fn line_boxes(boxes: Vec<(u32, f64, f64, f64, f64)>) -> Vec<LineBox> {
    boxes.into_iter()
        .map(|(page, left, top, right, height)| (page, [left as f32, top as f32, right as f32, height as f32]))
        .collect()
}

pub(super) fn status(document: &Document) -> TrackStatus {
    let view = document.tracking_view();
    TrackStatus {
        recording: document.tracking_on(),
        tracked: document.has_tracked_changes(),
        protected: document.tracking_protected(),
        view: TrackView {
            hide_inserted: view.hide_inserted,
            hide_deleted: view.hide_deleted,
            old_shapes: view.old_shapes,
            plain: view.plain,
        },
    }
}

pub(super) fn record(document: &mut Document, checkpoint: &DocumentCheckpoint) -> Result<(), DocumentError> {
    if !document.tracking_on() && !document.has_tracked_changes() {
        return Ok(());
    }
    let (author, formats) = crate::tracked_changes::track_session();
    let now = local_moment().map_or([2000, 1, 1, 0, 0], |now| [now.year, now.month, now.day, now.hour, now.minute]);
    document.record_tracked_edit(checkpoint, &TrackingSession { author, now, formats }).map_err(edit_error)
}

pub(super) fn set_view(document: &mut Document, view: TrackView) -> Result<(), DocumentError> {
    document.set_tracking_view(TrackingView {
        hide_inserted: view.hide_inserted,
        hide_deleted: view.hide_deleted,
        old_shapes: view.old_shapes,
        plain: view.plain,
    }).map_err(edit_error)
}

pub(super) fn resolve(document: &mut Document, choice: &TrackChoice, apply: bool) -> Result<bool, DocumentError> {
    let choice = match choice {
        TrackChoice::All => TrackingChoice::All,
        TrackChoice::Except(kinds) => TrackingChoice::Except(kinds.iter().copied().map(kind_number).collect()),
        TrackChoice::Ids(ids) => TrackingChoice::Ids(ids.clone()),
    };
    document.resolve_tracked(&choice, apply).map_err(edit_error)
}

pub(super) fn changes(document: &Document) -> Vec<TrackedChange> {
    document.tracked_changes().into_iter().map(|change| TrackedChange {
        id: change.id,
        kind: match change.kind {
            16 => TrackedKind::Inserted,
            17 => TrackedKind::Deleted,
            18 => TrackedKind::CharacterShape,
            20 => TrackedKind::Object,
            _ => TrackedKind::ParagraphShape,
        },
        hidden: change.hidden,
        author: change.author,
        time: change.time,
        text: change.text,
        note: change.note,
        place: change.place,
        start: change.start,
        end: change.end,
        boxes: line_boxes(change.boxes),
        turned: change.turned,
    }).collect()
}

pub(super) fn differences(old: &Document, new: &Document) -> Vec<DocumentDifference> {
    old.differences_to(new).into_iter().map(|found| DocumentDifference {
        kind: match found.kind {
            0 => DifferenceKind::Inserted,
            1 => DifferenceKind::Deleted,
            2 => DifferenceKind::Changed,
            3 => DifferenceKind::CharacterShape,
            4 => DifferenceKind::ParagraphShape,
            _ => DifferenceKind::Object,
        },
        part: found.part,
        note: found.note,
        old_text: found.old_text,
        new_text: found.new_text,
        old_place: found.old_place,
        new_place: found.new_place,
        old_boxes: line_boxes(found.old_boxes),
        new_boxes: line_boxes(found.new_boxes),
    }).collect()
}

pub(super) fn versions(document: &Document) -> Vec<KeptVersion> {
    document.kept_versions().into_iter().map(|version| KeptVersion {
        number: version.number,
        time: version.time,
        author: version.author,
        description: version.description,
        locked: version.locked,
        auto_save: version.auto_save,
    }).collect()
}

pub(super) fn keep_version(document: &mut Document, version: &KeptVersion, format: DocumentFormat) -> Result<(), DocumentError> {
    let format = match format {
        DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
        DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
    };
    document.keep_version(rhwp_wrap::KeptVersion {
        number: version.number,
        time: version.time,
        author: version.author.clone(),
        description: version.description.clone(),
        locked: version.locked,
        auto_save: version.auto_save,
    }, format).map_err(encode_error)
}
