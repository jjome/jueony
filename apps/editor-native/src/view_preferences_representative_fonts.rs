use super::*;

const FILE: &str = "representative-fonts.json";
const MAX_BYTES: u64 = 32 * 1024;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RepresentativeFonts(pub [String; 7]);

impl RepresentativeFonts {
    pub fn resolve(
        &self, mut declarations: impl FnMut(usize) -> Result<Vec<(u16, String)>, crate::DocumentError>,
    ) -> Result<[u16; 7], crate::DocumentError> {
        use crate::DocumentError;
        if !self.valid() {
            return Err(DocumentError::InvalidRange);
        }
        let mut ids = [0; 7];
        for (language, name) in self.0.iter().enumerate() {
            let entries = declarations(language)?;
            let mut matching = entries.iter().filter(|(_, candidate)| candidate == name);
            let Some(&(id, _)) = matching.next() else { return Err(DocumentError::Unsupported) };
            if matching.next().is_some() {
                return Err(DocumentError::Unsupported);
            }
            ids[language] = id;
        }
        Ok(ids)
    }

    fn valid(&self) -> bool {
        self.0.iter().all(|name| !name.trim().is_empty() && name.len() <= 512 && !name.chars().any(char::is_control))
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct RepresentativeFontSnapshot {
    target: PathBuf,
    bytes: Vec<u8>,
    value: RepresentativeFonts,
}

impl RepresentativeFontSnapshot {
    pub fn value(&self) -> &RepresentativeFonts {
        &self.value
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    schema: u32,
    fonts: RepresentativeFonts,
}

fn decode(bytes: &[u8]) -> Result<RepresentativeFonts, ViewPreferencesError> {
    let header: SnapshotHeader = serde_json::from_slice(bytes).map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
    if header.schema != 1 {
        return Err(ViewPreferencesError::UnsupportedSchema(header.schema));
    }
    let saved: Saved = serde_json::from_slice(bytes).map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
    saved.fonts.valid().then_some(saved.fonts).ok_or(ViewPreferencesError::CorruptSnapshot)
}

impl ViewPreferencesStore {
    pub fn load_representative_fonts(&self) -> Result<Option<RepresentativeFontSnapshot>, ViewPreferencesError> {
        if self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let target = self.directory.join(FILE);
        let Some(bytes) = snapshot_bytes(&target, MAX_BYTES)? else { return Ok(None) };
        let value = decode(&bytes)?;
        Ok(Some(RepresentativeFontSnapshot { target, bytes, value }))
    }

    pub fn save_representative_fonts(
        &self, expected: Option<&RepresentativeFontSnapshot>, fonts: RepresentativeFonts,
    ) -> Result<(), ViewPreferencesError> {
        if self.document || !fonts.valid() {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let _lock = lock_writers(&self.directory.join("representative-fonts.lock"))?;
        let target = self.directory.join(FILE);
        let previous = self.load_representative_fonts()?;
        if previous.as_ref() != expected {
            return Err(ViewPreferencesError::Conflict);
        }
        if previous.as_ref().is_some_and(|snapshot| snapshot.value == fonts) {
            return Ok(());
        }
        let bytes = serde_json::to_vec(&Saved { schema: 1, fonts }).map_err(|_| ViewPreferencesError::InvalidEntry)?;
        let mut stage = NamedTempFile::new_in(&self.directory)?;
        stage.write_all(&bytes)?;
        stage.as_file().sync_all()?;
        if snapshot_bytes(&target, MAX_BYTES)?.as_deref() != previous.as_ref().map(|snapshot| snapshot.bytes.as_slice()) {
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
    use std::fs;

    fn fonts(prefix: &str) -> RepresentativeFonts {
        RepresentativeFonts(std::array::from_fn(|slot| format!("{prefix} {slot}")))
    }

    #[test]
    fn representative_fonts_validate_seven_names_and_require_unique_declarations() {
        let fonts = fonts("한글");
        assert_eq!(fonts.resolve(|slot| Ok(vec![(slot as u16 + 8, fonts.0[slot].clone())])).unwrap(),
            [8, 9, 10, 11, 12, 13, 14]);
        for declarations in [vec![], vec![(1, fonts.0[0].clone()), (2, fonts.0[0].clone())]] {
            assert_eq!(fonts.resolve(|_| Ok(declarations.clone())), Err(crate::DocumentError::Unsupported));
        }
    }

    #[test]
    fn representative_fonts_preserve_stale_settings_and_allow_retry_without_lost_writes() {
        let directory = tempfile::tempdir().unwrap();
        let first = ViewPreferencesStore::open(directory.path()).unwrap();
        let other = ViewPreferencesStore::open(directory.path()).unwrap();
        first.save_representative_fonts(None, fonts("first")).unwrap();
        let stale = first.load_representative_fonts().unwrap().unwrap();
        other.save_representative_fonts(Some(&stale), fonts("second")).unwrap();
        let path = directory.path().join(FILE);
        let before = fs::read(&path).unwrap();
        assert!(matches!(first.save_representative_fonts(Some(&stale), fonts("stale")), Err(ViewPreferencesError::Conflict)));
        let current = first.load_representative_fonts().unwrap().unwrap();
        let input = fonts("retry");
        let locked = OpenOptions::new().read(true).share_mode(1).open(&path).unwrap();
        assert!(first.save_representative_fonts(Some(&current), input.clone()).is_err());
        drop(locked);
        assert_eq!(fs::read(&path).unwrap(), before);
        first.save_representative_fonts(Some(&current), input.clone()).unwrap();
        assert_eq!(other.load_representative_fonts().unwrap().unwrap().value(), &input);

        for raw in [br#"{"schema":0}"#.to_vec(), br#"{"schema":2}"#.to_vec(), b"{".to_vec(), vec![b'x'; MAX_BYTES as usize + 1]] {
            fs::write(&path, &raw).unwrap();
            assert!(first.load_representative_fonts().is_err());
            assert!(first.save_representative_fonts(None, input.clone()).is_err());
            assert_eq!(fs::read(&path).unwrap(), raw);
        }
        let unrelated = tempfile::tempdir().unwrap();
        assert!(ViewPreferencesStore::open(unrelated.path()).unwrap().load_representative_fonts().unwrap().is_none());
    }
}
