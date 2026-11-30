//! N015: ordered selections that do not fit the ordinary view record live in their own
//! scoped records beside it: four to thirty-two direct rectangles, rectangles mixed
//! with inline PNGs and equations, and text-bearing children of one direct group.
use super::*;
use jueony_editor_native::view_preferences::{
    CellDocumentFingerprint, DocumentContentFingerprint, StoredBodySelection,
    group_child_order::StoredGroupChildOrder, rectangle_object_mix::StoredRectangleObjectMix,
    rectangle_set_view::StoredRectangleSet,
};

/// Runs after the ordinary view restore. An object selection restored there wins.
/// `body` is the caret saved in the same view state; when an earlier clearing write
/// failed and the body caret moved on, the stale order is not applied over it.
pub(super) fn restore(
    store: &ViewPreferencesStore, preview: &mut Preview, content: DocumentContentFingerprint,
    body: Option<StoredBodySelection>,
) {
    if preview.has_unsaved_changes() || preview.has_ordered_object_selection() || preview.has_rectangle_focus()
        || preview.picture_selection_bounds().is_some() || preview.selected_equation().is_some()
        || preview.visible_selected_text_box().is_some() || preview.has_body_span()
    {
        return;
    }
    let Ok(fingerprint) = store.cell_fingerprint_for_content(content) else { return };
    // Group picks do not move the body caret; they are bound to the physical file generation.
    if let Ok(source) = preview.verified_view_source()
        && source.content == content
        && let Ok(snapshot) = store.load_group_child_order()
        && let Some(saved) = snapshot.value().filter(StoredGroupChildOrder::has_target)
        && preview.restore_group_child_order(fingerprint, source.generation, &saved)
    {
        return;
    }
    let Some(body) = body else { return };
    if let Ok(snapshot) = store.load_rectangle_set_view()
        && let Some(saved) = snapshot.value().filter(StoredRectangleSet::has_target)
        && saved.matches_body_caret(&body)
        && preview.restore_rectangle_set_view(fingerprint, &saved)
    {
        return;
    }
    if let Ok(snapshot) = store.load_rectangle_object_mix()
        && let Some(saved) = snapshot.value().filter(StoredRectangleObjectMix::has_target)
        && saved.matches_body_caret(&body)
    {
        preview.restore_rectangle_object_mix(fingerprint, &saved);
    }
}

/// Keeps the scoped records in step with the selection shown for the clean, saved file.
/// `content` is absent while the document has unsaved changes; the records then stay as they are.
pub(super) fn persist(
    binding: &DocumentViewBinding, preview: &Preview, content: Option<DocumentContentFingerprint>,
) {
    let Some(fingerprint) = content.and_then(|content| binding.store.cell_fingerprint_for_content(content).ok())
        else { return };
    persist_set(binding, preview, fingerprint);
    persist_mix(binding, preview, fingerprint);
    persist_group(binding, preview, fingerprint);
}

fn persist_set(binding: &DocumentViewBinding, preview: &Preview, fingerprint: CellDocumentFingerprint) {
    let selection = preview.capture_rectangle_set_view(fingerprint);
    let snapshot = match binding.store.load_rectangle_set_view() {
        Ok(snapshot) => snapshot,
        Err(error) => {
            if selection.is_some() {
                report_view_preferences_error("N015 rectangle set view", "load", &error);
            }
            return;
        }
    };
    let record = match selection {
        Some(selection) => selection,
        None if snapshot.value().is_some_and(|saved| saved.has_target()) => StoredRectangleSet::cleared(fingerprint),
        None => return,
    };
    if let Err(error) = binding.store.save_rectangle_set_view(&snapshot, record) {
        report_view_preferences_error("N015 rectangle set view", "save", &error);
    }
}

fn persist_mix(binding: &DocumentViewBinding, preview: &Preview, fingerprint: CellDocumentFingerprint) {
    let selection = preview.capture_rectangle_object_mix(fingerprint);
    let snapshot = match binding.store.load_rectangle_object_mix() {
        Ok(snapshot) => snapshot,
        Err(error) => {
            if selection.is_some() {
                report_view_preferences_error("N015 rectangle object mix", "load", &error);
            }
            return;
        }
    };
    let record = match selection {
        Some(selection) => selection,
        None if snapshot.value().is_some_and(|saved| saved.has_target()) => StoredRectangleObjectMix::cleared(fingerprint),
        None => return,
    };
    if let Err(error) = binding.store.save_rectangle_object_mix(&snapshot, record) {
        report_view_preferences_error("N015 rectangle object mix", "save", &error);
    }
}

fn persist_group(binding: &DocumentViewBinding, preview: &Preview, fingerprint: CellDocumentFingerprint) {
    let Ok(source) = preview.verified_view_source() else { return };
    if source.path != binding.canonical {
        return;
    }
    let selection = preview.capture_group_child_order(fingerprint, source.generation);
    let snapshot = match binding.store.load_group_child_order() {
        Ok(snapshot) => snapshot,
        Err(error) => {
            if selection.is_some() {
                report_view_preferences_error("N015 group child order", "load", &error);
            }
            return;
        }
    };
    let record = match selection {
        Some(selection) => selection,
        None if snapshot.value().is_some_and(|saved| saved.has_target()) =>
            StoredGroupChildOrder::cleared(fingerprint, source.generation),
        None => return,
    };
    if let Err(error) = binding.store.save_group_child_order(&snapshot, record) {
        report_view_preferences_error("N015 group child order", "save", &error);
    }
}
