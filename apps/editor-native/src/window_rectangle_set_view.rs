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
/// failed and the body caret moved on, the stale order is not applied over it. Returns
/// whether an order was restored, so the caller rechecks it after the first painted frame.
pub(super) fn restore(
    store: &ViewPreferencesStore, preview: &mut Preview, content: DocumentContentFingerprint,
    body: Option<StoredBodySelection>,
) -> bool {
    if preview.has_unsaved_changes() || preview.has_ordered_object_selection() || preview.has_rectangle_focus()
        || preview.picture_selection_bounds().is_some() || preview.selected_equation().is_some()
        || preview.visible_selected_text_box().is_some() || preview.has_body_span()
    {
        return false;
    }
    let Ok(fingerprint) = store.cell_fingerprint_for_content(content) else { return false };
    // Group picks do not move the body caret; they are bound to the physical file generation.
    if let Ok(source) = preview.verified_view_source()
        && source.content == content
        && let Ok(snapshot) = store.load_group_child_order()
        && let Some(saved) = snapshot.value().filter(StoredGroupChildOrder::has_target)
        && preview.restore_group_child_order(fingerprint, source.generation, &saved)
    {
        return true;
    }
    let Some(body) = body else { return false };
    if let Ok(snapshot) = store.load_rectangle_set_view()
        && let Some(saved) = snapshot.value().filter(StoredRectangleSet::has_target)
        && saved.matches_body_caret(&body)
        && preview.restore_rectangle_set_view(fingerprint, &saved)
    {
        return true;
    }
    store.load_rectangle_object_mix().ok()
        .and_then(|snapshot| snapshot.value().filter(StoredRectangleObjectMix::has_target))
        .is_some_and(|saved| saved.matches_body_caret(&body) && preview.restore_rectangle_object_mix(fingerprint, &saved))
}

/// Keeps the scoped records in step with the selection shown for the clean, saved file.
/// `content` is absent while the document has unsaved changes; the records then stay as they are.
/// Returns the orders whose clearing write failed: the caller then keeps a body caret that
/// equals their saved caret out of the view state, so the stale order is not restored later.
pub(super) fn persist(
    binding: &DocumentViewBinding, preview: &Preview, content: Option<DocumentContentFingerprint>,
) -> StaleOrders {
    let Some(fingerprint) = content.and_then(|content| binding.store.cell_fingerprint_for_content(content).ok())
        else { return StaleOrders::default() };
    let stale = StaleOrders {
        set: persist_set(binding, preview, fingerprint),
        mix: persist_mix(binding, preview, fingerprint),
    };
    persist_group(binding, preview, fingerprint);
    stale
}

/// Saved orders that are still on disk although the shown selection no longer has them.
#[derive(Default)]
pub(super) struct StaleOrders {
    set: Option<StoredRectangleSet>,
    mix: Option<StoredRectangleObjectMix>,
}

impl StaleOrders {
    /// A body caret that a stale order would accept as its own, such as a click at byte 0 of
    /// the active rectangle's anchor paragraph.
    pub(super) fn claims(&self, body: &StoredBodySelection) -> bool {
        self.set.as_ref().is_some_and(|saved| saved.matches_body_caret(body))
            || self.mix.as_ref().is_some_and(|saved| saved.matches_body_caret(body))
    }
}

fn persist_set(
    binding: &DocumentViewBinding, preview: &Preview, fingerprint: CellDocumentFingerprint,
) -> Option<StoredRectangleSet> {
    let selection = preview.capture_rectangle_set_view(fingerprint);
    let snapshot = match binding.store.load_rectangle_set_view() {
        Ok(snapshot) => snapshot,
        Err(error) => {
            if selection.is_some() {
                report_view_preferences_error("N015 rectangle set view", "load", &error);
            }
            return None;
        }
    };
    let stale = snapshot.value().filter(StoredRectangleSet::has_target);
    let clearing = selection.is_none();
    let record = match selection {
        Some(selection) => selection,
        None if stale.is_some() => StoredRectangleSet::cleared(fingerprint),
        None => return None,
    };
    if let Err(error) = binding.store.save_rectangle_set_view(&snapshot, record) {
        report_view_preferences_error("N015 rectangle set view", "save", &error);
        return stale.filter(|_| clearing);
    }
    None
}

fn persist_mix(
    binding: &DocumentViewBinding, preview: &Preview, fingerprint: CellDocumentFingerprint,
) -> Option<StoredRectangleObjectMix> {
    let selection = preview.capture_rectangle_object_mix(fingerprint);
    let snapshot = match binding.store.load_rectangle_object_mix() {
        Ok(snapshot) => snapshot,
        Err(error) => {
            if selection.is_some() {
                report_view_preferences_error("N015 rectangle object mix", "load", &error);
            }
            return None;
        }
    };
    let stale = snapshot.value().filter(StoredRectangleObjectMix::has_target);
    let clearing = selection.is_none();
    let record = match selection {
        Some(selection) => selection,
        None if stale.is_some() => StoredRectangleObjectMix::cleared(fingerprint),
        None => return None,
    };
    if let Err(error) = binding.store.save_rectangle_object_mix(&snapshot, record) {
        report_view_preferences_error("N015 rectangle object mix", "save", &error);
        return stale.filter(|_| clearing);
    }
    None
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

impl WindowState {
    /// N015: an order restored on open stays only when the first painted frame still belongs to
    /// the same tab, workspace and verified file generation. An external process may replace
    /// the file or switch the workspace between opening and painting.
    pub(crate) fn recheck_ordered_restore_after_paint(&self, hwnd: HWND) {
        let before = match self.document_view.try_borrow() {
            Ok(binding) => binding.as_ref().and_then(|binding| binding.ordered_restore.borrow_mut().take()),
            Err(_) => return,
        };
        let Some(before) = before else { return };
        let current = self.preview.try_borrow().ok().and_then(|preview| self.mixed_restore_frame_scope(&preview));
        if current.as_ref() == Some(&before) {
            return;
        }
        if let Ok(mut preview) = self.preview.try_borrow_mut() {
            preview.clear_rectangle_focus();
        }
        invalidate(hwnd);
    }
}
