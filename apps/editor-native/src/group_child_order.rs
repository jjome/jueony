//! N015: the click order of two or more children of one direct body group: text runs of direct
//! children and of children of a group one level below it, and direct Rectangle children hit
//! where they paint no text.
use super::*;
use crate::{DirectGroupShapeHit, DirectGroupTextHit, GroupTextHit};

const EXTENSION: &str = "group-child-order.json";
/// Scoped selection files are read back with a 2048-byte ceiling, including the schema wrapper.
const MAX_RECORD_BYTES: usize = 1984;
pub const MAX_GROUP_CHILDREN: usize = 16;

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct GroupChildPick {
    child: u32,
    /// The child inside the nested group at `child`; absent for a direct child, so records of
    /// direct picks keep their earlier bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    nested: Option<u32>,
    /// A direct Rectangle child picked by its shape rather than a text run; its range is empty.
    #[serde(default, skip_serializing_if = "is_false")]
    shape: bool,
    point: [u64; 2],
    bounds: [u64; 4],
    range: [u32; 2],
}

/// One picked child: a text run of a direct or nested child, or a direct Rectangle child.
#[derive(Clone, Debug, PartialEq)]
pub enum GroupChildHit {
    Text(GroupTextHit),
    Shape(DirectGroupShapeHit),
}

impl GroupChildHit {
    /// The root body group the child belongs to.
    pub fn group(&self) -> crate::BodyObjectAddress {
        match self {
            Self::Text(GroupTextHit::Direct(hit)) => hit.group,
            Self::Text(GroupTextHit::Nested(hit)) => hit.group,
            Self::Shape(hit) => hit.group,
        }
    }

    /// The child index at each group level below the root group.
    pub fn path(&self) -> Vec<usize> {
        match self {
            Self::Text(GroupTextHit::Direct(hit)) => vec![hit.child],
            Self::Text(GroupTextHit::Nested(hit)) => hit.children.to_vec(),
            Self::Shape(hit) => vec![hit.child],
        }
    }

    pub fn bounds(&self) -> crate::PageRect {
        match self {
            Self::Text(GroupTextHit::Direct(hit)) => hit.bounds,
            Self::Text(GroupTextHit::Nested(hit)) => hit.bounds,
            Self::Shape(hit) => hit.bounds,
        }
    }
}

impl GroupChildPick {
    fn capture(point: (f64, f64), hit: &GroupChildHit) -> Option<Self> {
        let (child, nested, utf16, shape) = match hit {
            GroupChildHit::Text(GroupTextHit::Direct(hit)) => (hit.child, None, hit.utf16.clone(), false),
            GroupChildHit::Text(GroupTextHit::Nested(hit)) => (hit.children[0], Some(hit.children[1]), hit.utf16.clone(), false),
            GroupChildHit::Shape(hit) => (hit.child, None, 0..0, true),
        };
        let (x, y) = point;
        let b = hit.bounds();
        if ![x, y, b.x, b.y, b.width, b.height, b.x + b.width, b.y + b.height].into_iter().all(f64::is_finite)
            || b.width <= 0.0 || b.height <= 0.0
            || !(x >= b.x && x < b.x + b.width && y >= b.y && y < b.y + b.height)
            || utf16.is_empty() != shape
        {
            return None;
        }
        Some(Self {
            child: child.try_into().ok()?,
            nested: nested.map(u32::try_from).transpose().ok()?,
            shape,
            point: [x, y].map(f64::to_bits),
            bounds: [b.x, b.y, b.width, b.height].map(f64::to_bits),
            range: [utf16.start.try_into().ok()?, utf16.end.try_into().ok()?],
        })
    }

    fn point(self) -> (f64, f64) {
        let [x, y] = self.point.map(f64::from_bits);
        (x, y)
    }
}

/// Picked children of one group with the exact hit each click produced; the last pick is active.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredGroupChildOrder {
    fingerprint: CellDocumentFingerprint,
    generation: ViewSourceGeneration,
    page: u32,
    group: [u32; 3],
    /// Empty only for a record that clears an earlier selection.
    children: Vec<GroupChildPick>,
}

fn group_address(group: crate::BodyObjectAddress) -> Option<[u32; 3]> {
    Some([group.anchor.section.try_into().ok()?, group.anchor.index.try_into().ok()?, group.control.try_into().ok()?])
}

impl StoredGroupChildOrder {
    /// `picks` are the click points and engine hits in click order, all in one direct group.
    pub fn capture(
        fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration, page: u32,
        picks: &[((f64, f64), DirectGroupTextHit)],
    ) -> Option<Self> {
        let picks: Vec<_> = picks.iter()
            .map(|(point, hit)| (*point, GroupChildHit::Text(GroupTextHit::Direct(hit.clone())))).collect();
        Self::capture_picks(fingerprint, generation, page, &picks)
    }

    /// `picks` may mix direct children and children of a nested group under the same root group.
    pub fn capture_hits(
        fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration, page: u32,
        picks: &[((f64, f64), GroupTextHit)],
    ) -> Option<Self> {
        let picks: Vec<_> = picks.iter().map(|(point, hit)| (*point, GroupChildHit::Text(hit.clone()))).collect();
        Self::capture_picks(fingerprint, generation, page, &picks)
    }

    /// `picks` may also hold direct Rectangle children picked by their shape. One child is
    /// picked once, whichever way it was hit.
    pub fn capture_picks(
        fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration, page: u32,
        picks: &[((f64, f64), GroupChildHit)],
    ) -> Option<Self> {
        let [(_, first), ..] = picks else { return None };
        let group = first.group();
        if !(2..=MAX_GROUP_CHILDREN).contains(&picks.len())
            || picks.iter().any(|(_, hit)| hit.group() != group)
        {
            return None;
        }
        let children = picks.iter().map(|(point, hit)| GroupChildPick::capture(*point, hit))
            .collect::<Option<Vec<_>>>()?;
        let selection = Self { fingerprint, generation, page, group: group_address(group)?, children };
        selection.is_well_formed().then_some(selection)
    }

    pub fn cleared(fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration) -> Self {
        Self { fingerprint, generation, page: 0, group: [0; 3], children: Vec::new() }
    }

    pub fn has_target(&self) -> bool { !self.children.is_empty() }

    pub fn page(&self) -> u32 { self.page }

    fn is_well_formed(&self) -> bool {
        if self.children.is_empty() {
            return self.page == 0 && self.group == [0; 3];
        }
        (2..=MAX_GROUP_CHILDREN).contains(&self.children.len())
            && self.children.iter().enumerate().all(|(index, pick)| {
                !self.children[..index].iter().any(|other| (other.child, other.nested) == (pick.child, pick.nested))
                    && !(pick.shape && pick.nested.is_some())
            })
            && serde_json::to_vec(self).is_ok_and(|bytes| bytes.len() <= MAX_RECORD_BYTES)
    }

    /// Hits every stored point again in the same physical file generation and page. Each
    /// hit must name the same group, child, run bounds and UTF-16 range as when it was picked.
    pub fn restore(
        &self, fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration, page: u32,
        rehit: impl Fn(f64, f64) -> Option<DirectGroupTextHit>,
    ) -> Option<Vec<((f64, f64), DirectGroupTextHit)>> {
        self.restore_hits(fingerprint, generation, page, |x, y| rehit(x, y).map(GroupTextHit::Direct))?
            .into_iter().map(|(point, hit)| match hit {
                GroupTextHit::Direct(hit) => Some((point, hit)),
                GroupTextHit::Nested(_) => None,
            }).collect()
    }

    /// [`Self::restore`] for picks that may include nested group children.
    pub fn restore_hits(
        &self, fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration, page: u32,
        rehit: impl Fn(f64, f64) -> Option<GroupTextHit>,
    ) -> Option<Vec<((f64, f64), GroupTextHit)>> {
        self.restore_picks(fingerprint, generation, page, |x, y| rehit(x, y).map(GroupChildHit::Text))?
            .into_iter().map(|(point, hit)| match hit {
                GroupChildHit::Text(hit) => Some((point, hit)),
                GroupChildHit::Shape(_) => None,
            }).collect()
    }

    /// [`Self::restore`] for picks that may include nested and shape-picked children. `rehit`
    /// returns the text hit at a point when there is one, otherwise the shape hit.
    pub fn restore_picks(
        &self, fingerprint: CellDocumentFingerprint, generation: ViewSourceGeneration, page: u32,
        rehit: impl Fn(f64, f64) -> Option<GroupChildHit>,
    ) -> Option<Vec<((f64, f64), GroupChildHit)>> {
        if self.fingerprint != fingerprint || self.generation != generation || self.page != page
            || !self.has_target() || !self.is_well_formed()
        {
            return None;
        }
        self.children.iter().map(|pick| {
            let point = pick.point();
            let hit = rehit(point.0, point.1)?;
            (group_address(hit.group())? == self.group && GroupChildPick::capture(point, &hit)? == *pick)
                .then_some((point, hit))
        }).collect()
    }
}

pub type GroupChildOrderSnapshot = footnote_view::ScopedSelectionSnapshot<StoredGroupChildOrder>;

impl ViewPreferencesStore {
    pub fn load_group_child_order(&self) -> Result<GroupChildOrderSnapshot, ViewPreferencesError> {
        self.load_scoped_selection(EXTENSION, |selection: &StoredGroupChildOrder| {
            selection.fingerprint.scope == self.cell_scope() && selection.is_well_formed()
        })
    }

    pub fn save_group_child_order(
        &self, expected: &GroupChildOrderSnapshot, selection: StoredGroupChildOrder,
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
    use crate::{BodyObjectAddress, PageRect};

    fn hit(control: usize, child: usize, x: f64) -> DirectGroupTextHit {
        DirectGroupTextHit {
            root_bounds: None,
            group: BodyObjectAddress { anchor: Paragraph { section: 0, index: 0 }, control },
            child, utf16: 0..4, bounds: PageRect { x, y: 50.0, width: 80.0, height: 16.0 },
        }
    }

    #[test]
    fn group_child_order_rehits_each_child_in_the_same_generation() {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path();
        let mut workspaces = WorkspaceStore::open(root).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "그룹 자식" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let source = root.join("group.hwpx");
        std::fs::write(&source, b"saved group").unwrap();
        let store = ViewPreferencesStore::open_document(root, workspace, &source).unwrap();
        let fingerprint = store.cell_document_fingerprint(b"saved group").unwrap();
        let generation = ViewSourceGeneration([7; 32]);
        let picks = vec![((150.0, 58.0), hit(2, 1, 120.0)), ((20.0, 58.0), hit(2, 0, 10.0))];
        let current = |x: f64, _y: f64| Some(if x >= 120.0 { hit(2, 1, 120.0) } else { hit(2, 0, 10.0) });

        assert!(StoredGroupChildOrder::capture(fingerprint, generation, 0, &picks[..1]).is_none());
        assert!(StoredGroupChildOrder::capture(fingerprint, generation, 0, &[picks[0].clone(), picks[0].clone()]).is_none());
        assert!(StoredGroupChildOrder::capture(fingerprint, generation, 0, &[picks[0].clone(), ((20.0, 58.0), hit(3, 0, 10.0))]).is_none());
        assert!(StoredGroupChildOrder::capture(fingerprint, generation, 0, &[picks[0].clone(), ((500.0, 58.0), hit(2, 0, 10.0))]).is_none());
        let order = StoredGroupChildOrder::capture(fingerprint, generation, 0, &picks).unwrap();
        assert_eq!(order.restore(fingerprint, generation, 0, current), Some(picks.clone()));
        assert_eq!(order.restore(fingerprint, ViewSourceGeneration([8; 32]), 0, current), None);
        assert_eq!(order.restore(fingerprint, generation, 1, current), None);
        assert_eq!(order.restore(store.cell_document_fingerprint(b"other").unwrap(), generation, 0, current), None);
        // A changed run range, moved bounds, another child or another group under a stored point.
        let shorter = |x: f64, y: f64| current(x, y).map(|mut hit| { hit.utf16 = 0..3; hit });
        let moved = |x: f64, y: f64| current(x, y).map(|mut hit| { hit.bounds.y += 1.0; hit });
        let swapped = |x: f64, _y: f64| Some(if x >= 120.0 { hit(2, 0, 120.0) } else { hit(2, 1, 10.0) });
        let regrouped = |x: f64, y: f64| current(x, y).map(|mut hit| { hit.group.control = 3; hit });
        assert_eq!(order.restore(fingerprint, generation, 0, shorter), None);
        assert_eq!(order.restore(fingerprint, generation, 0, moved), None);
        assert_eq!(order.restore(fingerprint, generation, 0, swapped), None);
        assert_eq!(order.restore(fingerprint, generation, 0, regrouped), None);
        assert_eq!(order.restore(fingerprint, generation, 0, |_, _| None), None);

        let empty = store.load_group_child_order().unwrap();
        store.save_group_child_order(&empty, order.clone()).unwrap();
        let saved = store.load_group_child_order().unwrap();
        assert_eq!(saved.value(), Some(order.clone()));
        let cleared = StoredGroupChildOrder::cleared(fingerprint, generation);
        store.save_group_child_order(&saved, cleared.clone()).unwrap();
        assert_eq!(store.load_group_child_order().unwrap().value(), Some(cleared));
        assert_eq!(std::fs::read(&source).unwrap(), b"saved group");
    }

    fn nested(control: usize, children: [usize; 2], x: f64) -> crate::NestedGroupTextHit {
        crate::NestedGroupTextHit {
            group: BodyObjectAddress { anchor: Paragraph { section: 0, index: 0 }, control },
            children, utf16: 0..4, bounds: PageRect { x, y: 50.0, width: 80.0, height: 16.0 },
        }
    }

    #[test]
    fn n015_group_child_order_keeps_nested_children_apart_from_direct_ones() {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path();
        let mut workspaces = WorkspaceStore::open(root).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "중첩 그룹 자식" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let source = root.join("nested.hwpx");
        std::fs::write(&source, b"saved nested group").unwrap();
        let store = ViewPreferencesStore::open_document(root, workspace, &source).unwrap();
        let fingerprint = store.cell_document_fingerprint(b"saved nested group").unwrap();
        let generation = ViewSourceGeneration([9; 32]);
        let picks = vec![
            ((150.0, 58.0), GroupTextHit::Nested(nested(2, [0, 1], 120.0))),
            ((20.0, 58.0), GroupTextHit::Direct(hit(2, 1, 10.0))),
            ((250.0, 58.0), GroupTextHit::Nested(nested(2, [0, 0], 220.0))),
        ];
        let current = |x: f64, _y: f64| Some(match x {
            x if x >= 220.0 => GroupTextHit::Nested(nested(2, [0, 0], 220.0)),
            x if x >= 120.0 => GroupTextHit::Nested(nested(2, [0, 1], 120.0)),
            _ => GroupTextHit::Direct(hit(2, 1, 10.0)),
        });

        let order = StoredGroupChildOrder::capture_hits(fingerprint, generation, 0, &picks).unwrap();
        assert_eq!(order.restore_hits(fingerprint, generation, 0, current), Some(picks.clone()));
        assert_eq!(order.restore(fingerprint, generation, 0, |x, y| match current(x, y)? {
            GroupTextHit::Direct(hit) => Some(hit),
            GroupTextHit::Nested(_) => None,
        }), None, "the direct reader never drops nested picks");
        // Another nested path, the outer child read as a direct child, or another root group.
        let other_path = |x: f64, y: f64| current(x, y).map(|hit| match hit {
            GroupTextHit::Nested(mut hit) if hit.children == [0, 1] => { hit.children = [1, 1]; GroupTextHit::Nested(hit) }
            hit => hit,
        });
        let flattened = |x: f64, y: f64| current(x, y).map(|hit| match hit {
            GroupTextHit::Nested(hit) if hit.children == [0, 1] => GroupTextHit::Direct(DirectGroupTextHit {
                root_bounds: None, group: hit.group, child: 0, utf16: hit.utf16, bounds: hit.bounds,
            }),
            hit => hit,
        });
        let regrouped = |x: f64, y: f64| current(x, y).map(|hit| match hit {
            GroupTextHit::Nested(mut hit) => { hit.group.control = 3; GroupTextHit::Nested(hit) }
            hit => hit,
        });
        assert_eq!(order.restore_hits(fingerprint, generation, 0, other_path), None);
        assert_eq!(order.restore_hits(fingerprint, generation, 0, flattened), None);
        assert_eq!(order.restore_hits(fingerprint, generation, 0, regrouped), None);
        // The same nested path twice and a pick from another root group are refused.
        assert!(StoredGroupChildOrder::capture_hits(fingerprint, generation, 0,
            &[picks[0].clone(), ((160.0, 58.0), picks[0].1.clone())]).is_none());
        assert!(StoredGroupChildOrder::capture_hits(fingerprint, generation, 0,
            &[picks[0].clone(), ((20.0, 58.0), GroupTextHit::Nested(nested(3, [0, 0], 10.0)))]).is_none());

        // Direct-only records keep their bytes: the nested field is absent for them.
        let direct = StoredGroupChildOrder::capture(fingerprint, generation, 0,
            &[((150.0, 58.0), hit(2, 1, 120.0)), ((20.0, 58.0), hit(2, 0, 10.0))]).unwrap();
        assert!(!String::from_utf8(serde_json::to_vec(&direct).unwrap()).unwrap().contains("nested"));
        assert!(String::from_utf8(serde_json::to_vec(&order).unwrap()).unwrap().contains("\"nested\":1"));

        let empty = store.load_group_child_order().unwrap();
        store.save_group_child_order(&empty, order.clone()).unwrap();
        assert_eq!(store.load_group_child_order().unwrap().value(), Some(order));
        assert_eq!(std::fs::read(&source).unwrap(), b"saved nested group");
    }

    #[test]
    fn n015_group_child_order_keeps_shape_picked_children() {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path();
        let mut workspaces = WorkspaceStore::open(root).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "글 없는 그룹 자식" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let source = root.join("shapes.hwpx");
        std::fs::write(&source, b"saved shapes").unwrap();
        let store = ViewPreferencesStore::open_document(root, workspace, &source).unwrap();
        let fingerprint = store.cell_document_fingerprint(b"saved shapes").unwrap();
        let generation = ViewSourceGeneration([5; 32]);
        let shape = |child: usize, x: f64| crate::DirectGroupShapeHit {
            group: BodyObjectAddress { anchor: Paragraph { section: 0, index: 0 }, control: 2 },
            child, bounds: PageRect { x, y: 40.0, width: 80.0, height: 40.0 },
        };
        let picks = vec![
            ((150.0, 70.0), GroupChildHit::Shape(shape(1, 120.0))),
            ((20.0, 58.0), GroupChildHit::Text(GroupTextHit::Direct(hit(2, 0, 10.0)))),
        ];
        let current = |x: f64, _y: f64| Some(if x >= 120.0 {
            GroupChildHit::Shape(shape(1, 120.0))
        } else {
            GroupChildHit::Text(GroupTextHit::Direct(hit(2, 0, 10.0)))
        });
        let order = StoredGroupChildOrder::capture_picks(fingerprint, generation, 0, &picks).unwrap();
        assert_eq!(order.restore_picks(fingerprint, generation, 0, current), Some(picks.clone()));
        assert_eq!(order.restore_hits(fingerprint, generation, 0, |x, y| match current(x, y)? {
            GroupChildHit::Text(hit) => Some(hit),
            GroupChildHit::Shape(_) => None,
        }), None, "the text reader never drops shape picks");
        // The shape now carries text at the stored point, or it moved or became another child.
        let texted = |x: f64, y: f64| current(x, y).map(|hit| match hit {
            GroupChildHit::Shape(_) => GroupChildHit::Text(GroupTextHit::Direct(hit_at(1, 120.0))),
            hit => hit,
        });
        let moved = |x: f64, y: f64| current(x, y).map(|hit| match hit {
            GroupChildHit::Shape(mut hit) => { hit.bounds.y += 1.0; GroupChildHit::Shape(hit) }
            hit => hit,
        });
        let other = |x: f64, y: f64| current(x, y).map(|hit| match hit {
            GroupChildHit::Shape(hit) => GroupChildHit::Shape(shape(3, hit.bounds.x)),
            hit => hit,
        });
        assert_eq!(order.restore_picks(fingerprint, generation, 0, texted), None);
        assert_eq!(order.restore_picks(fingerprint, generation, 0, moved), None);
        assert_eq!(order.restore_picks(fingerprint, generation, 0, other), None);
        // One child picked by its shape and again by its text is a duplicate.
        assert!(StoredGroupChildOrder::capture_picks(fingerprint, generation, 0, &[
            ((20.0, 58.0), GroupChildHit::Text(GroupTextHit::Direct(hit(2, 0, 10.0)))),
            ((30.0, 70.0), GroupChildHit::Shape(shape(0, 10.0))),
        ]).is_none());
        assert!(String::from_utf8(serde_json::to_vec(&order).unwrap()).unwrap().contains("\"shape\":true"));
        let empty = store.load_group_child_order().unwrap();
        store.save_group_child_order(&empty, order.clone()).unwrap();
        assert_eq!(store.load_group_child_order().unwrap().value(), Some(order));
    }

    fn hit_at(child: usize, x: f64) -> DirectGroupTextHit {
        DirectGroupTextHit { bounds: PageRect { x, y: 40.0, width: 80.0, height: 40.0 }, ..hit(2, child, x) }
    }
}
