use super::*;
use crate::user_style_shortcuts::StyleChoice;

const MAX_BYTES: u64 = 32 * 1024;

#[derive(Debug, Eq, PartialEq)]
pub struct StyleShortcutSnapshot {
    target: PathBuf,
    bytes: Vec<u8>,
    saved: Saved,
}

#[derive(Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    schema: u32,
    revision: u64,
    content: DocumentContentFingerprint,
    slots: [Option<StyleChoice>; 10],
}

impl StyleShortcutSnapshot {
    pub fn slots(&self, content: &DocumentContentFingerprint) -> Option<&[Option<StyleChoice>; 10]> {
        (&self.saved.content == content).then_some(&self.saved.slots)
    }

    pub fn claims(&self, digit: u8) -> bool {
        self.saved.slots.get(usize::from(digit)).is_some_and(Option::is_some)
    }
}

impl ViewPreferencesStore {
    pub fn load_style_shortcuts(&self) -> Result<Option<StyleShortcutSnapshot>, ViewPreferencesError> {
        if !self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let target = self.target.with_extension("style-shortcuts.json");
        let Some(bytes) = snapshot_bytes(&target, MAX_BYTES)? else { return Ok(None) };
        let header: SnapshotHeader = serde_json::from_slice(&bytes).map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
        if header.schema != 1 {
            return Err(ViewPreferencesError::UnsupportedSchema(header.schema));
        }
        let saved = serde_json::from_slice(&bytes).map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
        Ok(Some(StyleShortcutSnapshot { target, bytes, saved }))
    }

    pub fn save_style_shortcuts(
        &self, expected: Option<&StyleShortcutSnapshot>, content: DocumentContentFingerprint,
        slots: [Option<StyleChoice>; 10],
    ) -> Result<(), ViewPreferencesError> {
        if !self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let _lock = lock_writers(&self.lock.with_extension("style-shortcuts.lock"))?;
        let target = self.target.with_extension("style-shortcuts.json");
        let previous = self.load_style_shortcuts()?;
        if previous.as_ref() != expected {
            return Err(ViewPreferencesError::Conflict);
        }
        let revision = previous.as_ref().map_or(0, |old| old.saved.revision)
            .checked_add(1).ok_or(ViewPreferencesError::InvalidEntry)?;
        let saved = Saved { schema: 1, revision, content, slots };
        let bytes = serde_json::to_vec(&saved).map_err(|_| ViewPreferencesError::InvalidEntry)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let mut stage = NamedTempFile::new_in(&self.directory)?;
        stage.write_all(&bytes)?;
        stage.as_file().sync_all()?;
        if snapshot_bytes(&target, MAX_BYTES)?.as_deref() != previous.as_ref().map(|old| old.bytes.as_slice()) {
            return Err(ViewPreferencesError::Conflict);
        }
        if previous.is_some() {
            stage.persist(target)
        } else {
            stage.persist_noclobber(target)
        }.map_err(|error| error.error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspaces::{WorkspaceCommand, WorkspaceStore};

    #[test]
    fn n013_profile_keeps_legacy_view_and_rejects_stale_writers() {
        let root = tempfile::tempdir().unwrap();
        let mut workspace = WorkspaceStore::open(root.path()).unwrap();
        workspace.apply(WorkspaceCommand::CreateWorkspace { name: "합성" }).unwrap();
        let id = workspace.state().active_workspace().unwrap();
        let source = root.path().join("synthetic.hwp");
        std::fs::write(&source, b"original").unwrap();
        let source = source.canonicalize().unwrap();
        let first = ViewPreferencesStore::open_document(root.path(), id, &source).unwrap();
        let second = ViewPreferencesStore::open_document(root.path(), id, &source).unwrap();
        first.save(&first.load().unwrap(), ViewPreferences::FitPage).unwrap();
        let legacy = std::fs::read(&first.target).unwrap();
        assert!(first.load_style_shortcuts().unwrap().is_none());
        let original = DocumentContentFingerprint::of(b"original");
        let changed = DocumentContentFingerprint::of(b"changed");
        let mut slots = std::array::from_fn(|_| None);
        slots[2] = Some(StyleChoice { id: 20, name: "합성 스타일".into() });
        first.save_style_shortcuts(None, original.clone(), slots.clone()).unwrap();
        assert!(matches!(second.save_style_shortcuts(None, changed.clone(), slots.clone()),
            Err(ViewPreferencesError::Conflict)));
        let stale = second.load_style_shortcuts().unwrap().unwrap();
        assert_eq!(stale.slots(&original), Some(&slots));
        assert_eq!(stale.slots(&changed), None);
        first.save_style_shortcuts(Some(&stale), changed.clone(), slots.clone()).unwrap();
        assert!(matches!(second.save_style_shortcuts(Some(&stale), original.clone(), slots.clone()),
            Err(ViewPreferencesError::Conflict)));
        let current = first.load_style_shortcuts().unwrap().unwrap();
        let lock = first.lock.with_extension("style-shortcuts.lock");
        let held = lock_writers(&lock).unwrap();
        assert!(matches!(second.save_style_shortcuts(Some(&current), original, slots.clone()),
            Err(ViewPreferencesError::Busy)));
        drop(held);
        std::fs::remove_file(&lock).unwrap();
        std::fs::create_dir(&lock).unwrap();
        assert!(second.save_style_shortcuts(Some(&current), original, slots.clone()).is_err());
        assert_eq!(first.load_style_shortcuts().unwrap().unwrap().slots(&changed), Some(&slots));
        std::fs::remove_dir(&lock).unwrap();
        second.save_style_shortcuts(Some(&current), original, slots.clone()).unwrap();
        assert_eq!(first.load_style_shortcuts().unwrap().unwrap().slots(&original), Some(&slots));
        assert_eq!(std::fs::read(&first.target).unwrap(), legacy);
        let unknown = br#"{"schema":99}"#;
        let sidecar = first.target.with_extension("style-shortcuts.json");
        std::fs::write(&sidecar, unknown).unwrap();
        assert!(matches!(first.load_style_shortcuts(), Err(ViewPreferencesError::UnsupportedSchema(99))));
        assert!(second.save_style_shortcuts(None, original, slots).is_err());
        assert_eq!(std::fs::read(&sidecar).unwrap(), unknown);
    }
}
