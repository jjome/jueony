use super::*;
use crate::BodyObjectAddress;

const MAX_BYTES: u64 = 2048;
const GROUP_TEXT_BOX_SELECTION: &str = "group-text-box.json";
const NESTED_GROUP_TEXT_BOX_SELECTION: &str = "nested-group-text-box.json";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NestedGroupTextBoxView {
    leaf: GroupTextBoxView,
    parent: usize,
}

impl NestedGroupTextBoxView {
    pub fn capture(fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration, page: u32,
        hit: &crate::NestedGroupTextHit, text: &str, range: (usize, usize)) -> Option<Self> {
        let [parent, child] = hit.children;
        let direct = crate::DirectGroupTextHit { group: hit.group, child, utf16: hit.utf16.clone(), bounds: hit.bounds, root_bounds: None };
        Some(Self { leaf: GroupTextBoxView::capture(fingerprint, generation, page, &direct, text, range)?, parent })
    }

    pub fn restore(self, fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration, page: u32,
        hit: &crate::NestedGroupTextHit, text: &str) -> Option<(usize, usize)> {
        let range = (self.leaf.view.anchor, self.leaf.view.focus);
        (Self::capture(fingerprint, generation, page, hit, text, range)? == self).then_some(range)
    }
}
const DIRECT_GROUP_FOCUS: &str = "direct-group-focus.json";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DirectGroupFocus {
    fingerprint: CellDocumentFingerprint,
    generation: ViewSourceGeneration,
    target: Option<DirectGroupFocusTarget>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DirectGroupFocusTarget {
    address: [usize; 3],
    child: usize,
    point: [u64; 2],
    bounds: [u64; 4],
    range: [usize; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    root_bounds: Option<[u64; 4]>,
}

impl DirectGroupFocus {
    pub fn capture(
        fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration,
        point: (f64, f64), hit: &crate::DirectGroupTextHit, root_selected: bool,
    ) -> Option<Self> {
        let (x, y) = point;
        let r = hit.bounds;
        if ![x, y, r.x, r.y, r.width, r.height, r.x + r.width, r.y + r.height]
            .into_iter().all(f64::is_finite)
            || !(x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height)
            || hit.utf16.is_empty()
        {
            return None;
        }
        let root_bounds = if root_selected {
            let root = hit.root_bounds?;
            if ![root.x, root.y, root.width, root.height, root.x + root.width, root.y + root.height]
                .into_iter().all(f64::is_finite)
                || root.width <= 0.0 || root.height <= 0.0 || r.x < root.x || r.y < root.y
                || r.x + r.width > root.x + root.width || r.y + r.height > root.y + root.height
            { return None; }
            Some([root.x, root.y, root.width, root.height].map(f64::to_bits))
        } else { None };
        Some(Self {
            fingerprint, generation,
            target: Some(DirectGroupFocusTarget {
                address: [hit.group.anchor.section, hit.group.anchor.index, hit.group.control],
                child: hit.child, point: [x, y].map(f64::to_bits),
                bounds: [r.x, r.y, r.width, r.height].map(f64::to_bits),
                range: [hit.utf16.start, hit.utf16.end],
                root_bounds,
            }),
        })
    }

    pub fn cleared(fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration) -> Self {
        Self { fingerprint, generation, target: None }
    }

    pub fn has_target(self) -> bool { self.target.is_some() }

    pub fn selects_root(self) -> bool { self.target.is_some_and(|target| target.root_bounds.is_some()) }

    pub fn point(self, fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration) -> Option<(f64, f64)> {
        if self.fingerprint != fingerprint || self.generation != generation { return None; }
        let [x, y] = self.target?.point.map(f64::from_bits);
        (x.is_finite() && y.is_finite()).then_some((x, y))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroupTextBoxView {
    view: TextBoxView,
    generation: ViewSourceGeneration,
    child: usize,
    page: u32,
    bounds: [u64; 4],
}

impl GroupTextBoxView {
    pub fn capture(
        fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration, page: u32,
        hit: &crate::DirectGroupTextHit, text: &str, range: (usize, usize),
    ) -> Option<Self> {
        let bounds = hit.bounds;
        let geometry = [bounds.x, bounds.y, bounds.width, bounds.height];
        if text.is_empty() || text.chars().any(char::is_control) || hit.utf16 != (0..text.encode_utf16().count())
            || !geometry.into_iter().all(f64::is_finite) || bounds.width <= 0.0 || bounds.height <= 0.0
        {
            return None;
        }
        Some(Self {
            view: TextBoxView::capture(fingerprint, hit.group, text, range)?, generation,
            child: hit.child, page, bounds: geometry.map(f64::to_bits),
        })
    }

    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration, page: u32,
        hit: &crate::DirectGroupTextHit, text: &str,
    ) -> Option<(usize, usize)> {
        let range = (self.view.anchor, self.view.focus);
        (Self::capture(fingerprint, generation, page, hit, text, range)? == self).then_some(range)
    }
}

impl ViewPreferencesStore {
    pub fn load_nested_group_text_box_view(&self) -> Result<footnote_view::ScopedSelectionSnapshot<NestedGroupTextBoxView>, ViewPreferencesError> {
        self.load_scoped_selection(NESTED_GROUP_TEXT_BOX_SELECTION, |selection: &NestedGroupTextBoxView| {
            selection.leaf.view.fingerprint.scope == self.cell_scope()
        })
    }

    pub fn save_nested_group_text_box_view(
        &self, expected: &footnote_view::ScopedSelectionSnapshot<NestedGroupTextBoxView>, selection: NestedGroupTextBoxView,
    ) -> Result<(), ViewPreferencesError> {
        if selection.leaf.view.fingerprint.scope != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_scoped_selection(NESTED_GROUP_TEXT_BOX_SELECTION, expected, selection)
    }
    pub fn load_direct_group_focus(&self) -> Result<footnote_view::ScopedSelectionSnapshot<DirectGroupFocus>, ViewPreferencesError> {
        self.load_scoped_selection(DIRECT_GROUP_FOCUS, |selection: &DirectGroupFocus| {
            selection.fingerprint.scope == self.cell_scope()
        })
    }

    pub fn save_direct_group_focus(
        &self, expected: &footnote_view::ScopedSelectionSnapshot<DirectGroupFocus>, selection: DirectGroupFocus,
    ) -> Result<(), ViewPreferencesError> {
        if selection.fingerprint.scope != self.cell_scope() { return Err(ViewPreferencesError::Conflict); }
        self.save_scoped_selection(DIRECT_GROUP_FOCUS, expected, selection)
    }

    pub fn load_group_text_box_view(&self) -> Result<footnote_view::ScopedSelectionSnapshot<GroupTextBoxView>, ViewPreferencesError> {
        self.load_scoped_selection(GROUP_TEXT_BOX_SELECTION, |selection: &GroupTextBoxView| {
            selection.view.fingerprint.scope == self.cell_scope()
        })
    }

    pub fn save_group_text_box_view(
        &self, expected: &footnote_view::ScopedSelectionSnapshot<GroupTextBoxView>, selection: GroupTextBoxView,
    ) -> Result<(), ViewPreferencesError> {
        if selection.view.fingerprint.scope != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_scoped_selection(GROUP_TEXT_BOX_SELECTION, expected, selection)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextBoxView {
    fingerprint: CellDocumentFingerprint,
    text: DocumentContentFingerprint,
    section: usize,
    paragraph: usize,
    control: usize,
    anchor: usize,
    focus: usize,
}

impl TextBoxView {
    /// The most paragraphs of a direct text box story that the read-only view and a saved range cover.
    pub const MAX_STORY_PARAGRAPHS: usize = 16;

    /// Validates a directed selection in the read-only two- to eight-paragraph projection.
    pub fn paragraph_range_is_valid(text: &str, range: (usize, usize)) -> bool {
        Self::range_is_valid_within(text, range, 8)
    }

    /// Validates a directed selection in a direct text box story of two to sixteen paragraphs.
    pub fn story_range_is_valid(text: &str, range: (usize, usize)) -> bool {
        Self::range_is_valid_within(text, range, Self::MAX_STORY_PARAGRAPHS)
    }

    fn range_is_valid_within(text: &str, range: (usize, usize), limit: usize) -> bool {
        let (anchor, focus) = range;
        if !text.is_char_boundary(anchor) || !text.is_char_boundary(focus) {
            return false;
        }
        let mut paragraphs = text.split("\r\n");
        let Some(first) = paragraphs.next() else { return false };
        let mut last = first;
        let mut count = 1;
        let mut end = first.len();
        for paragraph in paragraphs {
            // The byte between CR and LF does not belong to either paragraph.
            if count == limit || anchor == end + 1 || focus == end + 1 {
                return false;
            }
            count += 1;
            end += 2 + paragraph.len();
            last = paragraph;
        }
        count == 2 || (count >= 3 && !first.is_empty() && !last.is_empty())
    }
    pub fn capture(
        fingerprint: CellDocumentFingerprint, owner: BodyObjectAddress, text: &str, range: (usize, usize),
    ) -> Option<Self> {
        if owner.is_inner() || !text.is_char_boundary(range.0) || !text.is_char_boundary(range.1)
            || (text.contains("\r\n") && !Self::story_range_is_valid(text, range))
        {
            return None;
        }
        Some(Self {
            fingerprint, text: DocumentContentFingerprint::of(text.as_bytes()),
            section: owner.anchor.section, paragraph: owner.anchor.index,
            control: owner.control, anchor: range.0, focus: range.1,
        })
    }

    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, owner: BodyObjectAddress, text: &str,
    ) -> Option<(usize, usize)> {
        let range = (self.anchor, self.focus);
        (Self::capture(fingerprint, owner, text, range)? == self).then_some(range)
    }
}

pub struct TextBoxViewSnapshot {
    target: PathBuf,
    bytes: Option<Vec<u8>>,
    pub selection: Option<TextBoxView>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    schema: u32,
    selection: TextBoxView,
}

impl ViewPreferencesStore {
    pub fn load_text_box_view(&self) -> Result<TextBoxViewSnapshot, ViewPreferencesError> {
        self.load_text_box_selection(false)
    }

    pub fn load_text_box_selection(&self, two_paragraphs: bool) -> Result<TextBoxViewSnapshot, ViewPreferencesError> {
        if !self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let target = self.text_box_selection_path(two_paragraphs);
        let bytes = snapshot_bytes(&target, MAX_BYTES)?;
        let selection = bytes.as_deref().map(|bytes| {
            let invalid = |_| ViewPreferencesError::CorruptSnapshot;
            let header: SnapshotHeader = serde_json::from_slice(bytes).map_err(invalid)?;
            if header.schema != 1 {
                return Err(ViewPreferencesError::UnsupportedSchema(header.schema));
            }
            let saved: Saved = serde_json::from_slice(bytes).map_err(invalid)?;
            if saved.selection.fingerprint.scope != self.cell_scope() {
                return Err(ViewPreferencesError::Conflict);
            }
            Ok(saved.selection)
        }).transpose()?;
        Ok(TextBoxViewSnapshot { target, bytes, selection })
    }

    pub fn save_text_box_view(
        &self, expected: &TextBoxViewSnapshot, selection: TextBoxView,
    ) -> Result<(), ViewPreferencesError> {
        self.save_text_box_selection(false, expected, selection)
    }

    pub fn save_text_box_selection(
        &self, two_paragraphs: bool, expected: &TextBoxViewSnapshot, selection: TextBoxView,
    ) -> Result<(), ViewPreferencesError> {
        if !self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let target = self.text_box_selection_path(two_paragraphs);
        if expected.target != target || selection.fingerprint.scope != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        let _writer = lock_writers(&self.lock)?;
        if snapshot_bytes(&target, MAX_BYTES)? != expected.bytes {
            return Err(ViewPreferencesError::Conflict);
        }
        if expected.selection == Some(selection) {
            return Ok(());
        }
        let bytes = serde_json::to_vec(&Saved { schema: 1, selection }).map_err(|_| ViewPreferencesError::InvalidEntry)?;
        let mut stage = NamedTempFile::new_in(&self.directory)?;
        stage.write_all(&bytes)?;
        stage.as_file().sync_all()?;
        if snapshot_bytes(&target, MAX_BYTES)? != expected.bytes {
            return Err(ViewPreferencesError::Conflict);
        }
        if expected.bytes.is_some() {
            stage.persist(target)
        } else {
            stage.persist_noclobber(target)
        }.map_err(|error| error.error)?;
        Ok(())
    }

    fn text_box_selection_path(&self, two_paragraphs: bool) -> PathBuf {
        self.target.with_extension(if two_paragraphs { "text-box-two-paragraphs.json" } else { "text-box.json" })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textbox_paragraph_view_preserves_schema_one_and_rejects_mixed_contexts() {
        let root = tempfile::tempdir().unwrap();
        let mut workspaces = crate::workspaces::WorkspaceStore::open(root.path()).unwrap();
        workspaces.apply(crate::workspaces::WorkspaceCommand::CreateWorkspace { name: "문단 보기" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let path = root.path().join("text-box.hwpx");
        std::fs::write(&path, b"original").unwrap();
        let store = ViewPreferencesStore::open_document(root.path(), workspace, &path).unwrap();
        let fingerprint = store.cell_document_fingerprint(b"original").unwrap();
        let owner = BodyObjectAddress { anchor: Paragraph { section: 0, index: 0 }, control: 2 };
        let two = "가😀다\r\n나";
        let three = "가😀다\r\n나😀끝\r\n마지막";
        let legacy_range = (two.len(), 3);
        let legacy = serde_json::json!({
            "schema": 1,
            "selection": {
                "fingerprint": fingerprint,
                "text": DocumentContentFingerprint::of(two.as_bytes()),
                "section": 0, "paragraph": 0, "control": 2,
                "anchor": legacy_range.0, "focus": legacy_range.1
            }
        });
        let snapshot_file = store.text_box_selection_path(true);
        let bytes = serde_json::to_vec(&legacy).unwrap();
        std::fs::write(&snapshot_file, &bytes).unwrap();
        let previous = store.load_text_box_selection(true).unwrap();
        let selected = previous.selection.unwrap();
        assert_eq!(selected.restore(fingerprint, owner, two), Some(legacy_range));
        assert_eq!(selected.restore(fingerprint, owner, three), None);
        assert_eq!(std::fs::read(&snapshot_file).unwrap(), bytes);

        let first = (7, 0);
        let middle_start = "가😀다\r\n".len();
        let middle = (middle_start + "나😀".len(), middle_start);
        let third_start = "가😀다\r\n나😀끝\r\n".len();
        for range in [(4, 0), (middle_start - 1, 0), (0, third_start - 1)] {
            assert!(TextBoxView::capture(fingerprint, owner, three, range).is_none(), "{range:?}");
        }
        for range in [middle, (third_start, third_start), (3, third_start + "마".len()), (third_start + "마".len(), 3)] {
            let view = TextBoxView::capture(fingerprint, owner, three, range).unwrap();
            assert_eq!(view.restore(fingerprint, owner, three), Some(range));
        }
        let blank_middle = "가😀다\r\n\r\n마지막";
        let caret = (middle_start, middle_start);
        let blank_view = TextBoxView::capture(fingerprint, owner, blank_middle, caret).unwrap();
        assert_eq!(blank_view.restore(fingerprint, owner, blank_middle), Some(caret));
        assert_eq!(blank_view.restore(fingerprint, owner, three), None);
        for range in [(middle_start - 1, middle_start), (middle_start, middle_start + 1)] {
            assert!(TextBoxView::capture(fingerprint, owner, blank_middle, range).is_none());
        }
        for empty_edge in ["\r\n나😀끝\r\n마지막", "가😀다\r\n나😀끝\r\n"] {
            assert!(TextBoxView::capture(fingerprint, owner, empty_edge, (0, 0)).is_none());
        }
        let first_view = TextBoxView::capture(fingerprint, owner, three, first).unwrap();
        store.save_text_box_selection(true, &previous, first_view).unwrap();
        let published: serde_json::Value = serde_json::from_slice(&std::fs::read(&snapshot_file).unwrap()).unwrap();
        assert_eq!(published["schema"], serde_json::json!(1));
        let saved = store.load_text_box_selection(true).unwrap().selection.unwrap();
        assert_eq!(saved.restore(fingerprint, owner, three), Some(first));
        assert_eq!(saved.restore(fingerprint, owner, two), None);
        assert_eq!(saved.restore(fingerprint, BodyObjectAddress { control: 3, ..owner }, three), None);
        std::fs::write(&path, b"changed").unwrap();
        let changed = store.cell_document_fingerprint(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved.restore(changed, owner, three), None);
        assert_eq!(std::fs::read(path).unwrap(), b"changed");
        assert!(store.load_text_box_view().unwrap().selection.is_none());
    }

    #[test]
    fn n014_story_range_covers_nine_to_sixteen_paragraphs_and_keeps_the_eight_paragraph_rule() {
        let root = tempfile::tempdir().unwrap();
        let mut workspaces = crate::workspaces::WorkspaceStore::open(root.path()).unwrap();
        workspaces.apply(crate::workspaces::WorkspaceCommand::CreateWorkspace { name: "긴 글상자" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let path = root.path().join("long-story.hwpx");
        std::fs::write(&path, b"original").unwrap();
        let store = ViewPreferencesStore::open_document(root.path(), workspace, &path).unwrap();
        let fingerprint = store.cell_document_fingerprint(b"original").unwrap();
        let owner = BodyObjectAddress { anchor: Paragraph { section: 0, index: 0 }, control: 2 };
        let story = |count: usize| (1..=count).map(|index| format!("문단😀{index}")).collect::<Vec<_>>().join("\r\n");

        for count in [9, 12, TextBoxView::MAX_STORY_PARAGRAPHS] {
            let text = story(count);
            let last = text.rfind("\r\n").unwrap() + 2;
            let reverse = (last + "문단😀".len(), "문단".len());
            assert!(TextBoxView::story_range_is_valid(&text, reverse), "{count}");
            // Header, footer and footnote views keep their own eight-paragraph ceiling.
            assert!(!TextBoxView::paragraph_range_is_valid(&text, reverse), "{count}");
            let view = TextBoxView::capture(fingerprint, owner, &text, reverse).unwrap();
            assert_eq!(view.restore(fingerprint, owner, &text), Some(reverse), "{count}");
            assert_eq!(view.restore(fingerprint, owner, &story(count - 1)), None, "{count}");
            assert_eq!(view.restore(fingerprint, BodyObjectAddress { control: 3, ..owner }, &text), None, "{count}");
            // The byte between CR and LF and a split scalar are not positions in any paragraph.
            for invalid in [(last - 1, 0), (0, last - 1), ("문단".len() + 1, 0)] {
                assert!(!TextBoxView::story_range_is_valid(&text, invalid), "{count} {invalid:?}");
                assert!(TextBoxView::capture(fingerprint, owner, &text, invalid).is_none(), "{count} {invalid:?}");
            }
        }
        let eight = story(8);
        assert!(TextBoxView::paragraph_range_is_valid(&eight, (0, eight.len())));
        assert!(TextBoxView::story_range_is_valid(&eight, (0, eight.len())));
        let seventeen = story(TextBoxView::MAX_STORY_PARAGRAPHS + 1);
        assert!(!TextBoxView::story_range_is_valid(&seventeen, (0, 0)));
        assert!(TextBoxView::capture(fingerprint, owner, &seventeen, (0, 0)).is_none());
        for empty_edge in [format!("\r\n{}", story(9)), format!("{}\r\n", story(9))] {
            assert!(!TextBoxView::story_range_is_valid(&empty_edge, (0, 0)));
        }
        let blank_middle = format!("{}\r\n\r\n{}", story(4), story(5));
        let caret = story(4).len() + 2;
        assert!(TextBoxView::story_range_is_valid(&blank_middle, (caret, caret)));
        assert_eq!(std::fs::read(path).unwrap(), b"original");
    }

    #[test]
    fn textbox_view_uses_exact_owner_text_file_and_workspace() {
        let root = tempfile::tempdir().unwrap();
        let mut workspaces = crate::workspaces::WorkspaceStore::open(root.path()).unwrap();
        let mut workspace = |name| {
            workspaces.apply(crate::workspaces::WorkspaceCommand::CreateWorkspace { name }).unwrap();
            workspaces.state().active_workspace().unwrap()
        };
        let first = workspace("원래 업무");
        let other = workspace("다른 업무");
        let file = root.path().join("text-box.hwp");
        let store = ViewPreferencesStore::open_document(root.path(), first, &file).unwrap();
        let foreign = ViewPreferencesStore::open_document(root.path(), other, &file).unwrap();
        let fingerprint = store.cell_document_fingerprint(b"first text and style").unwrap();
        let owner = BodyObjectAddress { anchor: Paragraph { section: 0, index: 0 }, control: 2 };
        let text = "가😀다";
        assert!(TextBoxView::capture(fingerprint, owner, text, (4, 0)).is_none());
        let selected = TextBoxView::capture(fingerprint, owner, text, (7, 0)).unwrap();
        assert_eq!(selected.restore(fingerprint, owner, text), Some((7, 0)));
        assert_eq!(selected.restore(fingerprint, owner, "나😀다"), None);
        assert_eq!(selected.restore(fingerprint, BodyObjectAddress { control: 3, ..owner }, text), None);
        assert_eq!(selected.restore(store.cell_document_fingerprint(b"style changed").unwrap(), owner, text), None);
        assert_eq!(selected.restore(foreign.cell_document_fingerprint(b"first text and style").unwrap(), owner, text), None);

        let before = store.load_text_box_view().unwrap();
        store.save_text_box_view(&before, selected).unwrap();
        assert_eq!(store.load_text_box_view().unwrap().selection, Some(selected));
        assert!(matches!(store.save_text_box_view(&before, selected), Err(ViewPreferencesError::Conflict)));
        assert!(matches!(foreign.save_text_box_view(&foreign.load_text_box_view().unwrap(), selected), Err(ViewPreferencesError::Conflict)));
        assert!(foreign.load_text_box_view().unwrap().selection.is_none());
        assert!(store.load().unwrap().story_selection().is_none());
        assert!(store.load_footnote_view().unwrap().value().is_none());
    }
}
