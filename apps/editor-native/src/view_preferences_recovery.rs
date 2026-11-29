use super::*;

const FILE: &str = "auto-recovery.json";
const LOCK: &str = "auto-recovery.lock";
const MAX_SETTING_BYTES: u64 = 256;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct LegacyRecord {
    schema: u32,
    enabled: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AutoRecoverySchedule {
    enabled: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    periodic_minutes: Option<u16>,
    #[serde(deserialize_with = "Option::deserialize")]
    idle_seconds: Option<u16>,
}

impl AutoRecoverySchedule {
    pub const NATIVE_IDLE_SECONDS: u16 = 3;
    pub const DEFAULT: Self = Self { enabled: true, periodic_minutes: None, idle_seconds: Some(Self::NATIVE_IDLE_SECONDS) };

    pub fn new(enabled: bool, periodic_minutes: Option<u16>, idle_seconds: Option<u16>) -> Option<Self> {
        if periodic_minutes.is_some_and(|minutes| !(1..=120).contains(&minutes))
            || idle_seconds.is_some_and(|seconds| seconds != Self::NATIVE_IDLE_SECONDS && !(5..=600).contains(&seconds))
            || (enabled && periodic_minutes.is_none() && idle_seconds.is_none())
        {
            return None;
        }
        Some(Self { enabled, periodic_minutes, idle_seconds })
    }

    pub const fn enabled(self) -> bool { self.enabled }
    pub const fn periodic_minutes(self) -> Option<u16> { self.periodic_minutes }
    pub const fn idle_seconds(self) -> Option<u16> { self.idle_seconds }
    pub const fn paused(self) -> Self { Self { enabled: false, ..self } }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ScheduleRecord {
    schema: u32,
    schedule: AutoRecoverySchedule,
}

/// The checked profile and exact bytes displayed by the recovery settings dialog.
pub struct AutoRecoverySetting {
    profile: PathBuf,
    // Hold the checked directory while the displayed option is awaiting approval.
    _profile_hold: CheckedDirectory,
    bytes: Option<Vec<u8>>,
    needs_repair: bool,
    schedule: AutoRecoverySchedule,
}

impl AutoRecoverySetting {
    pub fn enabled(&self) -> bool { self.schedule.enabled() }
    pub fn schedule(&self) -> AutoRecoverySchedule { self.schedule }
    pub fn needs_repair(&self) -> bool { self.needs_repair }
}

fn decode(bytes: Option<&[u8]>) -> Result<AutoRecoverySchedule, ViewPreferencesError> {
    let Some(bytes) = bytes else { return Ok(AutoRecoverySchedule::DEFAULT); };
    let invalid = |_| ViewPreferencesError::CorruptSnapshot;
    let header: SnapshotHeader = serde_json::from_slice(bytes).map_err(invalid)?;
    match header.schema {
        1 => {
            let record: LegacyRecord = serde_json::from_slice(bytes).map_err(invalid)?;
            Ok(AutoRecoverySchedule { enabled: record.enabled, ..AutoRecoverySchedule::DEFAULT })
        }
        2 => {
            let record: ScheduleRecord = serde_json::from_slice(bytes).map_err(invalid)?;
            let schedule = record.schedule;
            AutoRecoverySchedule::new(schedule.enabled, schedule.periodic_minutes, schedule.idle_seconds)
                .ok_or(ViewPreferencesError::CorruptSnapshot)
        }
        schema => Err(ViewPreferencesError::UnsupportedSchema(schema)),
    }
}

impl ViewPreferencesStore {
    pub fn load_auto_recovery_setting(&self) -> Result<AutoRecoverySetting, ViewPreferencesError> {
        self.load_auto_recovery_snapshot(false)
    }

    /// Allows explicit repair of an invalid schedule in a recognized version.
    pub fn load_auto_recovery_setting_for_edit(&self) -> Result<AutoRecoverySetting, ViewPreferencesError> {
        self.load_auto_recovery_snapshot(true)
    }

    fn load_auto_recovery_snapshot(&self, allow_repair: bool) -> Result<AutoRecoverySetting, ViewPreferencesError> {
        if self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let directory = checked_directory(&self.directory)?;
        let bytes = snapshot_bytes(&self.directory.join(FILE), MAX_SETTING_BYTES)?;
        let (schedule, needs_repair) = match decode(bytes.as_deref()) {
            Ok(schedule) => (schedule, false),
            Err(ViewPreferencesError::CorruptSnapshot) if allow_repair && bytes.as_deref()
                .and_then(|bytes| serde_json::from_slice::<SnapshotHeader>(bytes).ok())
                .is_some_and(|header| matches!(header.schema, 1 | 2)) =>
            {
                (AutoRecoverySchedule::DEFAULT.paused(), true)
            }
            Err(error) => return Err(error),
        };
        Ok(AutoRecoverySetting { profile: self.directory.clone(), _profile_hold: directory, bytes, needs_repair, schedule })
    }

    pub fn save_auto_recovery_setting(
        &self, expected: &AutoRecoverySetting, enabled: bool,
    ) -> Result<(), ViewPreferencesError> {
        let current = expected.schedule();
        let schedule = AutoRecoverySchedule::new(enabled, current.periodic_minutes(), current.idle_seconds())
            .unwrap_or(AutoRecoverySchedule::DEFAULT);
        self.save_auto_recovery_schedule(expected, schedule)
    }

    pub fn save_auto_recovery_schedule(
        &self, expected: &AutoRecoverySetting, schedule: AutoRecoverySchedule,
    ) -> Result<(), ViewPreferencesError> {
        if self.document || expected.profile != self.directory {
            return Err(ViewPreferencesError::Conflict);
        }
        if AutoRecoverySchedule::new(schedule.enabled, schedule.periodic_minutes, schedule.idle_seconds).is_none() {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let target = self.directory.join(FILE);
        let _writer = lock_writers(&self.directory.join(LOCK))?;
        let before = snapshot_bytes(&target, MAX_SETTING_BYTES)?;
        if before != expected.bytes {
            return Err(ViewPreferencesError::Conflict);
        }
        if !expected.needs_repair && expected.schedule == schedule {
            return Ok(());
        }
        let bytes = serde_json::to_vec(&ScheduleRecord { schema: 2, schedule })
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
        let custom = AutoRecoverySchedule::new(true, Some(15), Some(20)).unwrap();
        store.save_auto_recovery_schedule(&disabled, custom).unwrap();
        assert_eq!(store.load_auto_recovery_setting().unwrap().schedule(), custom);
        let legacy = br#"{"schema":1,"enabled":false}"#;
        std::fs::write(&target, legacy).unwrap();
        assert_eq!(store.load_auto_recovery_setting().unwrap().schedule(), AutoRecoverySchedule::DEFAULT.paused());
        assert_eq!(std::fs::read(&target).unwrap(), legacy);
        for (bytes, expected) in [
            (br#"{"schema":3,"enabled":false}"#.as_slice(), "future"),
            (br#"{"schema":1,"enabled":1}"#.as_slice(), "invalid"),
            (br#"{"schema":2,"schedule":{"enabled":true,"periodic_minutes":0,"idle_seconds":20}}"#.as_slice(), "invalid"),
        ] {
            std::fs::write(&target, bytes).unwrap();
            let result = store.load_auto_recovery_setting();
            match expected {
                "future" => assert!(matches!(result, Err(ViewPreferencesError::UnsupportedSchema(3)))),
                _ => assert!(matches!(result, Err(ViewPreferencesError::CorruptSnapshot))),
            }
            assert!(matches!(store.save_auto_recovery_setting(&disabled, true), Err(ViewPreferencesError::Conflict)));
            assert_eq!(std::fs::read(&target).unwrap(), bytes);
            let editable = store.load_auto_recovery_setting_for_edit();
            if expected == "future" {
                assert!(matches!(editable, Err(ViewPreferencesError::UnsupportedSchema(3))));
                continue;
            }
            let repair = editable.unwrap();
            assert!(repair.needs_repair());
            assert_eq!(repair.schedule(), AutoRecoverySchedule::DEFAULT.paused());
            assert_eq!(std::fs::read(&target).unwrap(), bytes);
            std::fs::write(&target, legacy).unwrap();
            assert!(matches!(store.save_auto_recovery_schedule(&repair, repair.schedule()), Err(ViewPreferencesError::Conflict)));
            assert_eq!(std::fs::read(&target).unwrap(), legacy);
            std::fs::write(&target, bytes).unwrap();
            store.save_auto_recovery_schedule(&repair, repair.schedule()).unwrap();
            let repaired = store.load_auto_recovery_setting().unwrap();
            assert!(!repaired.needs_repair());
            assert_eq!(repaired.schedule(), AutoRecoverySchedule::DEFAULT.paused());
        }
    }
}
