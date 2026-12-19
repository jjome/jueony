//! N015: one ordered selection that mixes direct body Rectangles with inline PNG pictures
//! and direct equations on one page of a clean, saved document.
use super::*;
use crate::{BodyObjectAddress, DocumentPage, PageRect};

const EXTENSION: &str = "rectangle-object-mix.json";
/// Scoped selection files are read back with a 2048-byte ceiling, including the schema wrapper.
const MAX_RECORD_BYTES: usize = 1984;
pub const MAX_MIXED_OBJECTS: usize = 32;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MixedObjectKind {
    Rectangle,
    Picture,
    Equation,
}

/// One selectable object of the page projection. Pictures and equations carry the digest
/// of their image bytes or script and SVG; rectangles are pinned by the file fingerprint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MixedPageObject {
    pub kind: MixedObjectKind,
    pub owner: BodyObjectAddress,
    pub bounds: PageRect,
    payload: Option<DocumentContentFingerprint>,
}

impl MixedPageObject {
    fn key(&self) -> Option<(MixedObjectKind, [u32; 3])> {
        Some((self.kind, [self.owner.anchor.section.try_into().ok()?, self.owner.anchor.index.try_into().ok()?,
            self.owner.control.try_into().ok()?]))
    }

    pub fn hits(&self, x: f64, y: f64) -> bool {
        let b = self.bounds;
        x >= b.x && x < b.x + b.width && y >= b.y && y < b.y + b.height
    }
}

fn overlap(a: PageRect, b: PageRect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

/// The complete selectable set of a page that shows at least one eligible direct Rectangle
/// and at least one inline PNG or fully drawn direct equation. Every object must have
/// finite, positive, page-contained bounds that overlap no other object, and no two
/// pictures or equations may share a payload. Otherwise the page offers no mixed set.
pub fn mixed_page_objects(page: &DocumentPage) -> Option<Vec<MixedPageObject>> {
    let mut objects = Vec::new();
    let rectangles = page.basic_rectangle.iter()
        .chain(page.basic_rectangle_pair.iter().flatten())
        .chain(page.basic_rectangle_triple.iter().flatten())
        .chain(page.basic_rectangle_set.iter());
    for rectangle in rectangles {
        objects.push(MixedPageObject {
            kind: MixedObjectKind::Rectangle, owner: rectangle.owner, bounds: rectangle.bounds, payload: None,
        });
    }
    let rectangle_count = objects.len();
    for picture in &page.pictures {
        let owner = picture.owner?;
        if !picture.inline || picture.png.is_empty() {
            return None;
        }
        objects.push(MixedPageObject {
            kind: MixedObjectKind::Picture, owner, bounds: picture.bounds,
            payload: Some(DocumentContentFingerprint::of(&picture.png)),
        });
    }
    for equation in &page.equations {
        let svg = equation.svg_content.as_deref()?;
        if equation.script.is_empty() {
            return None;
        }
        objects.push(MixedPageObject {
            kind: MixedObjectKind::Equation, owner: equation.owner, bounds: equation.bounds,
            payload: Some(equation_payload_fingerprint(&equation.script, svg)),
        });
    }
    if rectangle_count == 0 || objects.len() == rectangle_count || objects.len() > MAX_MIXED_OBJECTS {
        return None;
    }
    let size = page.size;
    for (index, object) in objects.iter().enumerate() {
        let b = object.bounds;
        if ![b.x, b.y, b.width, b.height, b.x + b.width, b.y + b.height].into_iter().all(f64::is_finite)
            || b.width <= 0.0 || b.height <= 0.0 || b.x < size.x || b.y < size.y
            || b.x + b.width > size.x + size.width || b.y + b.height > size.y + size.height
        {
            return None;
        }
        object.key()?;
        if objects[..index].iter().any(|other| {
            other.owner == object.owner || overlap(other.bounds, b)
                || (object.payload.is_some() && other.kind == object.kind && other.payload == object.payload)
        }) {
            return None;
        }
    }
    Some(objects)
}

/// The click order of a mixed selection; the last entry is the active object.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredRectangleObjectMix {
    fingerprint: CellDocumentFingerprint,
    page: u32,
    /// How many objects the page offered when the order was captured.
    eligible: u32,
    /// Empty only for a record that clears an earlier selection.
    order: Vec<(MixedObjectKind, [u32; 3])>,
    /// Digest over the kind, owner and payload of every ordered object.
    payloads: DocumentContentFingerprint,
}

fn payload_digest(objects: &[&MixedPageObject]) -> Option<DocumentContentFingerprint> {
    let mut digest = Sha256::new();
    digest.update(b"jueony.view.rectangle-object-mix.v1\0");
    for object in objects {
        let (kind, address) = object.key()?;
        digest.update([kind as u8]);
        for part in address {
            digest.update(part.to_le_bytes());
        }
        match object.payload {
            Some(payload) => { digest.update([1]); digest.update(payload.0); }
            None => digest.update([0]),
        }
    }
    Some(DocumentContentFingerprint(digest.finalize().into()))
}

fn distinct<T: PartialEq>(items: &[T]) -> bool {
    items.iter().enumerate().all(|(index, item)| !items[..index].contains(item))
}

impl StoredRectangleObjectMix {
    /// `candidates` is the complete result of [`mixed_page_objects`] and `order` holds indices into it.
    /// The order must name at least one rectangle and at least one picture or equation.
    pub fn capture(
        fingerprint: CellDocumentFingerprint, page: u32, candidates: &[MixedPageObject], order: &[usize],
    ) -> Option<Self> {
        if !(2..=MAX_MIXED_OBJECTS).contains(&candidates.len()) || order.len() < 2 || order.len() > candidates.len()
            || !distinct(order)
        {
            return None;
        }
        let ordered = order.iter().map(|&index| candidates.get(index)).collect::<Option<Vec<_>>>()?;
        if !ordered.iter().any(|object| object.kind == MixedObjectKind::Rectangle)
            || ordered.iter().all(|object| object.kind == MixedObjectKind::Rectangle)
        {
            return None;
        }
        let selection = Self {
            fingerprint, page, eligible: candidates.len() as u32,
            order: ordered.iter().map(|object| object.key()).collect::<Option<Vec<_>>>()?,
            payloads: payload_digest(&ordered)?,
        };
        selection.fits().then_some(selection)
    }

    pub fn cleared(fingerprint: CellDocumentFingerprint) -> Self {
        Self { fingerprint, page: 0, eligible: 0, order: Vec::new(), payloads: DocumentContentFingerprint([0; 32]) }
    }

    pub fn has_target(&self) -> bool { !self.order.is_empty() }

    pub fn page(&self) -> u32 { self.page }

    fn fits(&self) -> bool {
        serde_json::to_vec(self).is_ok_and(|bytes| bytes.len() <= MAX_RECORD_BYTES)
    }

    fn is_well_formed(&self) -> bool {
        if self.order.is_empty() {
            return self.eligible == 0 && self.page == 0 && self.payloads == DocumentContentFingerprint([0; 32]);
        }
        (2..=MAX_MIXED_OBJECTS).contains(&(self.eligible as usize)) && self.order.len() >= 2
            && self.order.len() <= self.eligible as usize && distinct(&self.order)
            && self.order.iter().any(|(kind, _)| *kind == MixedObjectKind::Rectangle)
            && self.order.iter().any(|(kind, _)| *kind != MixedObjectKind::Rectangle)
            && self.fits()
    }

    /// See [`super::rectangle_set_view::StoredRectangleSet::matches_body_caret`].
    pub fn matches_body_caret(&self, body: &StoredBodySelection) -> bool {
        let Some(&(_, [section, paragraph, _])) = self.order.last() else { return false };
        body.fingerprint == self.fingerprint.content && body.anchor == body.focus
            && body.focus.section == section && body.focus.paragraph == paragraph && body.focus.byte == 0
    }

    /// Indices into `candidates` in click order; the last index is the active object.
    pub fn restore(
        &self, fingerprint: CellDocumentFingerprint, page: u32, candidates: &[MixedPageObject],
    ) -> Option<Vec<usize>> {
        if self.fingerprint != fingerprint || self.page != page || !self.has_target() || !self.is_well_formed()
            || candidates.len() != self.eligible as usize
        {
            return None;
        }
        let keys = candidates.iter().map(MixedPageObject::key).collect::<Option<Vec<_>>>()?;
        if !distinct(&keys) {
            return None;
        }
        let order = self.order.iter()
            .map(|entry| keys.iter().position(|key| key == entry))
            .collect::<Option<Vec<_>>>()?;
        let ordered: Vec<_> = order.iter().map(|&index| &candidates[index]).collect();
        (payload_digest(&ordered)? == self.payloads).then_some(order)
    }
}

pub type RectangleObjectMixSnapshot = footnote_view::ScopedSelectionSnapshot<StoredRectangleObjectMix>;

impl ViewPreferencesStore {
    pub fn load_rectangle_object_mix(&self) -> Result<RectangleObjectMixSnapshot, ViewPreferencesError> {
        self.load_scoped_selection(EXTENSION, |selection: &StoredRectangleObjectMix| {
            selection.fingerprint.scope == self.cell_scope() && selection.is_well_formed()
        })
    }

    pub fn save_rectangle_object_mix(
        &self, expected: &RectangleObjectMixSnapshot, selection: StoredRectangleObjectMix,
    ) -> Result<(), ViewPreferencesError> {
        if selection.fingerprint.scope != self.cell_scope() || !selection.is_well_formed() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_scoped_selection(EXTENSION, expected, selection)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspaces::{WorkspaceCommand, WorkspaceStore};
    use crate::{PageBasicRectangle, PageEquation, PagePicture};
    use std::fs;

    fn owner(control: usize) -> BodyObjectAddress {
        BodyObjectAddress { anchor: Paragraph { section: 0, index: 0 }, control }
    }

    fn rect(x: f64) -> PageRect {
        PageRect { x, y: 100.0, width: 40.0, height: 20.0 }
    }

    fn page(pictures: Vec<PagePicture>, equations: Vec<PageEquation>) -> DocumentPage {
        let rectangle = |control, x| PageBasicRectangle { owner: owner(control), bounds: rect(x), fill: Some([0, 0, 255]), stroke: None };
        DocumentPage {
            index: 0, size: PageRect { x: 0.0, y: 0.0, width: 600.0, height: 800.0 },
            solid_background: None, gradient_background: None, png_background: None,
            basic_rectangle: None, basic_rectangle_pair: Some([rectangle(1, 10.0), rectangle(2, 60.0)]),
            basic_rectangle_triple: None, basic_rectangle_set: Vec::new(), rotated_text_boxes: Vec::new(), cell_text_boxes: Vec::new(), simple_shapes: Vec::new(), simple_shape_owners: Vec::new(), rules: Vec::new(), paragraph_patterns: Vec::new(), ole_objects: Vec::new(), drawings: Default::default(),
            cell_backgrounds: Vec::new(), paragraph_backgrounds: Vec::new(), paragraph_borders: Vec::new(),
            text: Vec::new(), note_marks: Vec::new(), tables: Vec::new(), table_cells: Vec::new(), merged_cells: Vec::new(),
            pictures, equations, text_boxes: Vec::new(),
        }
    }

    fn picture(control: usize, x: f64, png: &[u8]) -> PagePicture {
        PagePicture { owner: Some(owner(control)), inline: true, bounds: rect(x), png: png.to_vec() }
    }

    fn equation(control: usize, x: f64, script: &str) -> PageEquation {
        PageEquation { owner: owner(control), bounds: rect(x), script: script.into(), svg_content: Some(format!("<g>{script}</g>")) }
    }

    #[test]
    fn mixed_page_objects_require_rectangles_and_distinct_unclipped_objects() {
        let ok = page(vec![picture(3, 110.0, b"png-a")], vec![equation(4, 160.0, "x^2")]);
        let objects = mixed_page_objects(&ok).unwrap();
        assert_eq!(objects.iter().map(|object| (object.kind, object.owner.control)).collect::<Vec<_>>(), [
            (MixedObjectKind::Rectangle, 1), (MixedObjectKind::Rectangle, 2),
            (MixedObjectKind::Picture, 3), (MixedObjectKind::Equation, 4),
        ]);
        let mut only_rectangles = ok.clone();
        only_rectangles.pictures.clear();
        only_rectangles.equations.clear();
        let mut no_rectangles = ok.clone();
        no_rectangles.basic_rectangle_pair = None;
        let mut overlapping = ok.clone();
        overlapping.pictures[0].bounds = rect(70.0);
        let mut floating = ok.clone();
        floating.pictures[0].inline = false;
        let mut clipped = ok.clone();
        clipped.equations[0].svg_content = None;
        let mut outside = ok.clone();
        outside.equations[0].bounds.x = 590.0;
        let mut twins = ok.clone();
        twins.pictures.push(picture(5, 210.0, b"png-a"));
        for (name, rejected) in [("rectangles only", only_rectangles), ("no rectangles", no_rectangles),
            ("overlap", overlapping), ("floating", floating), ("clipped", clipped), ("outside", outside), ("twins", twins)]
        {
            assert!(mixed_page_objects(&rejected).is_none(), "{name}");
        }
    }

    #[test]
    fn rectangle_object_mix_restores_order_and_rejects_changed_objects_or_scope() {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path();
        let mut workspaces = WorkspaceStore::open(root).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "섞인 개체" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
        let other = workspaces.state().active_workspace().unwrap();
        let source = root.join("mix.hwpx");
        fs::write(&source, b"saved objects").unwrap();
        let store = ViewPreferencesStore::open_document(root, workspace, &source).unwrap();
        let fingerprint = store.cell_document_fingerprint(b"saved objects").unwrap();
        let shown = page(vec![picture(3, 110.0, b"png-a")], vec![equation(4, 160.0, "x^2")]);
        let objects = mixed_page_objects(&shown).unwrap();

        assert!(StoredRectangleObjectMix::capture(fingerprint, 0, &objects, &[0, 1]).is_none(), "rectangles only");
        assert!(StoredRectangleObjectMix::capture(fingerprint, 0, &objects, &[2, 3]).is_none(), "no rectangle");
        assert!(StoredRectangleObjectMix::capture(fingerprint, 0, &objects, &[1]).is_none());
        assert!(StoredRectangleObjectMix::capture(fingerprint, 0, &objects, &[1, 1, 2]).is_none());
        assert!(StoredRectangleObjectMix::capture(fingerprint, 0, &objects, &[1, 9]).is_none());
        let selection = StoredRectangleObjectMix::capture(fingerprint, 0, &objects, &[3, 1, 2]).unwrap();
        assert_eq!(selection.restore(fingerprint, 0, &objects), Some(vec![3, 1, 2]));
        let reversed: Vec<_> = objects.iter().rev().copied().collect();
        assert_eq!(selection.restore(fingerprint, 0, &reversed), Some(vec![0, 2, 1]));
        assert_eq!(selection.restore(fingerprint, 1, &objects), None);
        assert_eq!(selection.restore(store.cell_document_fingerprint(b"changed").unwrap(), 0, &objects), None);
        for changed in [
            page(vec![picture(3, 110.0, b"png-b")], vec![equation(4, 160.0, "x^2")]),
            page(vec![picture(3, 110.0, b"png-a")], vec![equation(4, 160.0, "y^2")]),
            page(vec![picture(5, 110.0, b"png-a")], vec![equation(4, 160.0, "x^2")]),
            page(vec![picture(3, 110.0, b"png-a"), picture(5, 210.0, b"png-c")], vec![equation(4, 160.0, "x^2")]),
        ] {
            let current = mixed_page_objects(&changed).unwrap();
            assert_eq!(selection.restore(fingerprint, 0, &current), None, "{changed:?}");
        }
        // Body caret binding: the active equation's anchor paragraph at byte 0 only.
        let content = DocumentContentFingerprint::of(b"saved objects");
        let at = |byte| crate::TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte };
        let text = |_| Some("본문");
        assert!(selection.matches_body_caret(&StoredBodySelection::capture(content, at(0), at(0), text).unwrap()));
        assert!(!selection.matches_body_caret(&StoredBodySelection::capture(content, at(3), at(3), text).unwrap()));

        let empty = store.load_rectangle_object_mix().unwrap();
        let foreign = ViewPreferencesStore::open_document(root, other, &source).unwrap();
        assert!(matches!(foreign.save_rectangle_object_mix(&foreign.load_rectangle_object_mix().unwrap(), selection.clone()),
            Err(ViewPreferencesError::Conflict)));
        store.save_rectangle_object_mix(&empty, selection.clone()).unwrap();
        let saved = ViewPreferencesStore::open_document(root, workspace, &source).unwrap()
            .load_rectangle_object_mix().unwrap();
        assert_eq!(saved.value(), Some(selection.clone()));
        assert!(store.load_rectangle_set_view().unwrap().value().is_none());
        let cleared = StoredRectangleObjectMix::cleared(fingerprint);
        assert!(!cleared.has_target());
        store.save_rectangle_object_mix(&saved, cleared.clone()).unwrap();
        assert_eq!(store.load_rectangle_object_mix().unwrap().value(), Some(cleared));

        let target = store.target.with_extension(EXTENSION);
        let mut tampered: serde_json::Value = serde_json::to_value(&selection).unwrap();
        tampered["order"][1] = tampered["order"][0].clone();
        fs::write(&target, serde_json::to_vec(&serde_json::json!({ "schema": 1, "selection": tampered })).unwrap()).unwrap();
        assert!(matches!(store.load_rectangle_object_mix(), Err(ViewPreferencesError::Conflict)));
        assert_eq!(fs::read(&source).unwrap(), b"saved objects");
    }
}
