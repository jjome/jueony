use super::*;

const FILE: &str = "auto-recovery.json";
const LOCK: &str = "auto-recovery.lock";
const MAX_SETTING_BYTES: u64 = 256;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Record {
    schema: u32,
    enabled: bool,
}

/// The checked profile and exact bytes displayed by the recovery settings dialog.
pub struct AutoRecoverySetting {
    profile: PathBuf,
    // Hold the checked directory while the displayed option is awaiting approval.
    _profile_hold: CheckedDirectory,
    bytes: Option<Vec<u8>>,
    enabled: bool,
}

impl AutoRecoverySetting {
    pub fn enabled(&self) -> bool {
        self.enabled
    }
}

fn decode(bytes: Option<&[u8]>) -> Result<bool, ViewPreferencesError> {
    let Some(bytes) = bytes else { return Ok(true); };
    let header: SnapshotHeader = serde_json::from_slice(bytes).map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
    if header.schema != 1 {
        return Err(ViewPreferencesError::UnsupportedSchema(header.schema));
    }
    let record: Record = serde_json::from_slice(bytes).map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
    Ok(record.enabled)
}

impl ViewPreferencesStore {
    pub fn load_auto_recovery_setting(&self) -> Result<AutoRecoverySetting, ViewPreferencesError> {
        if self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let directory = checked_directory(&self.directory)?;
        let bytes = snapshot_bytes(&self.directory.join(FILE), MAX_SETTING_BYTES)?;
        let enabled = decode(bytes.as_deref())?;
        Ok(AutoRecoverySetting { profile: self.directory.clone(), _profile_hold: directory, bytes, enabled })
    }

    pub fn save_auto_recovery_setting(
        &self, expected: &AutoRecoverySetting, enabled: bool,
    ) -> Result<(), ViewPreferencesError> {
        if self.document || expected.profile != self.directory {
            return Err(ViewPreferencesError::Conflict);
        }
        let _directory = checked_directory(&self.directory)?;
        let target = self.directory.join(FILE);
        let _writer = lock_writers(&self.directory.join(LOCK))?;
        let before = snapshot_bytes(&target, MAX_SETTING_BYTES)?;
        if before != expected.bytes {
            return Err(ViewPreferencesError::Conflict);
        }
        if expected.enabled == enabled {
            return Ok(());
        }
        let bytes = serde_json::to_vec(&Record { schema: 1, enabled })
            .map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
        let mut stage = NamedTempFile::new_in(&self.directory)?;
        stage.write_all(&bytes)?;
        stage.as_file().sync_all()?;
        if snapshot_bytes(&target, MAX_SETTING_BYTES)? != before {
            return Err(ViewPreferencesError::Conflict);
        }
        if before.is_some() {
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

    #[test]
    fn auto_recovery_profile_is_versioned_and_preserves_newer_settings() {
        let scratch = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let store = ViewPreferencesStore::open(scratch.path()).unwrap();
        let foreign = ViewPreferencesStore::open(other.path()).unwrap();
        let absent = store.load_auto_recovery_setting().unwrap();
        assert!(absent.enabled());
        assert!(!scratch.path().join(FILE).exists());
        assert!(matches!(foreign.save_auto_recovery_setting(&absent, false), Err(ViewPreferencesError::Conflict)));
        store.save_auto_recovery_setting(&absent, false).unwrap();
        let disabled = ViewPreferencesStore::open(scratch.path()).unwrap().load_auto_recovery_setting().unwrap();
        assert!(!disabled.enabled());
        let target = scratch.path().join(FILE);
        let saved = std::fs::read(&target).unwrap();
        assert!(matches!(store.save_auto_recovery_setting(&absent, true), Err(ViewPreferencesError::Conflict)));
        assert_eq!(std::fs::read(&target).unwrap(), saved);
        for (bytes, expected) in [
            (br#"{"schema":2,"enabled":false}"#.as_slice(), "future"),
            (br#"{"schema":1,"enabled":1}"#.as_slice(), "invalid"),
        ] {
            std::fs::write(&target, bytes).unwrap();
            let result = store.load_auto_recovery_setting();
            match expected {
                "future" => assert!(matches!(result, Err(ViewPreferencesError::UnsupportedSchema(2)))),
                _ => assert!(matches!(result, Err(ViewPreferencesError::CorruptSnapshot))),
            }
            assert!(matches!(store.save_auto_recovery_setting(&disabled, true), Err(ViewPreferencesError::Conflict)));
            assert_eq!(std::fs::read(&target).unwrap(), bytes);
        }
    }
}
