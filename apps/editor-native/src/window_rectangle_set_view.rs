//! N015: the click order of four to thirty-two direct rectangles on one page lives in
//! its own scoped record beside the ordinary document view state.
use super::*;
use jueony_editor_native::view_preferences::{DocumentContentFingerprint, rectangle_set_view::StoredRectangleSet};

/// Runs after the ordinary view restore. An object selection restored there wins.
/// `body` is the caret saved in the same view state; when an earlier clearing write
/// failed and the body caret moved on, the stale order is not applied over it.
pub(super) fn restore(
    store: &ViewPreferencesStore, preview: &mut Preview, content: DocumentContentFingerprint,
    body: Option<jueony_editor_native::view_preferences::StoredBodySelection>,
) {
    if preview.has_unsaved_changes() || preview.has_ordered_object_selection() || preview.has_rectangle_focus()
        || preview.picture_selection_bounds().is_some() || preview.selected_equation().is_some()
        || preview.visible_selected_text_box().is_some() || preview.has_body_span()
    {
        return;
    }
    let Ok(snapshot) = store.load_rectangle_set_view() else { return };
    let Some(saved) = snapshot.value().filter(StoredRectangleSet::has_target) else { return };
    if !body.is_some_and(|body| saved.matches_body_caret(&body)) {
        return;
    }
    let Ok(fingerprint) = store.cell_fingerprint_for_content(content) else { return };
    preview.restore_rectangle_set_view(fingerprint, &saved);
}

/// Keeps the scoped record in step with the selection shown for the clean, saved file.
/// `content` is absent while the document has unsaved changes; the record then stays as it is.
pub(super) fn persist(
    binding: &DocumentViewBinding, preview: &Preview, content: Option<DocumentContentFingerprint>,
) {
    let Some(fingerprint) = content.and_then(|content| binding.store.cell_fingerprint_for_content(content).ok())
        else { return };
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
