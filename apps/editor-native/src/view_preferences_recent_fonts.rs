use super::*;

const FILE: &str = "recent-fonts.json";
const MAX_BYTES: u64 = 16 * 1024;
pub const LIMIT: u8 = 5;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecentFont {
    pub language: usize,
    pub name: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecentFonts {
    schema: u32,
    pub shown: bool,
    pub count: u8,
    entries: Vec<RecentFont>,
}

impl Default for RecentFonts {
    fn default() -> Self {
        Self { schema: 1, shown: true, count: LIMIT, entries: Vec::new() }
    }
}

impl RecentFonts {
    pub fn visible(&self, language: usize) -> impl Iterator<Item = &str> {
        self.entries.iter()
            .filter(move |font| font.language == language)
            .take(if self.shown { usize::from(self.count) } else { 0 })
            .map(|font| font.name.as_str())
    }

    fn valid(&self) -> bool {
        self.count <= LIMIT && self.count > 0 && self.entries.len() <= usize::from(LIMIT)
            && self.entries.iter().enumerate().all(|(index, font)| {
                font.language < 7 && !font.name.trim().is_empty() && font.name.len() <= 1024
                    && !self.entries[..index].contains(font)
            })
    }
}

fn decode(bytes: &[u8]) -> Result<RecentFonts, ViewPreferencesError> {
    let header: SnapshotHeader = serde_json::from_slice(bytes).map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
    if header.schema != 1 {
        return Err(ViewPreferencesError::UnsupportedSchema(header.schema));
    }
    let settings: RecentFonts = serde_json::from_slice(bytes).map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
    settings.valid().then_some(settings).ok_or(ViewPreferencesError::CorruptSnapshot)
}

impl ViewPreferencesStore {
    pub fn load_recent_fonts(&self) -> Result<RecentFonts, ViewPreferencesError> {
        if self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let bytes = snapshot_bytes(&self.directory.join(FILE), MAX_BYTES)?;
        Ok(bytes.as_deref().map(decode).transpose()?.unwrap_or_default())
    }

    pub fn record_recent_font(&self, font: RecentFont) -> Result<(), ViewPreferencesError> {
        self.update_recent_fonts(|settings| {
            settings.entries.retain(|entry| entry != &font);
            settings.entries.insert(0, font);
            settings.entries.truncate(usize::from(LIMIT));
        })
    }

    pub fn set_recent_font_display(&self, count: Option<u8>) -> Result<(), ViewPreferencesError> {
        self.update_recent_fonts(|settings| {
            settings.shown = count.is_some();
            if let Some(count) = count {
                settings.count = count;
            }
        })
    }

    fn update_recent_fonts(&self, update: impl FnOnce(&mut RecentFonts)) -> Result<(), ViewPreferencesError> {
        if self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let _writer = lock_writers(&self.directory.join("recent-fonts.lock"))?;
        let target = self.directory.join(FILE);
        let previous = snapshot_bytes(&target, MAX_BYTES)?;
        let mut settings = previous.as_deref().map(decode).transpose()?.unwrap_or_default();
        update(&mut settings);
        if !settings.valid() {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let bytes = serde_json::to_vec(&settings).map_err(|_| ViewPreferencesError::InvalidEntry)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        if previous.as_deref() == Some(&bytes) {
            return Ok(());
        }
        let mut stage = NamedTempFile::new_in(&self.directory)?;
        stage.write_all(&bytes)?;
        stage.as_file().sync_all()?;
        if snapshot_bytes(&target, MAX_BYTES)? != previous {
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

    #[test]
    fn recent_fonts_keep_five_and_preserve_unwritable_or_future_snapshots() {
        use std::os::windows::fs::OpenOptionsExt;

        let profile = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let first = ViewPreferencesStore::open(profile.path()).unwrap();
        for number in 0..6 {
            first.record_recent_font(RecentFont { language: 0, name: format!("한글 {number}") }).unwrap();
        }
        first.record_recent_font(RecentFont { language: 0, name: "한글 2".into() }).unwrap();
        let reopened = ViewPreferencesStore::open(profile.path()).unwrap();
        assert_eq!(reopened.load_recent_fonts().unwrap().visible(0).collect::<Vec<_>>(),
            ["한글 2", "한글 5", "한글 4", "한글 3", "한글 1"]);
        assert_eq!(reopened.load_recent_fonts().unwrap().visible(1).count(), 0);
        assert_eq!(ViewPreferencesStore::open(other.path()).unwrap().load_recent_fonts().unwrap(), RecentFonts::default());
        reopened.set_recent_font_display(None).unwrap();
        assert_eq!(first.load_recent_fonts().unwrap().visible(0).count(), 0);
        reopened.set_recent_font_display(Some(2)).unwrap();
        assert_eq!(first.load_recent_fonts().unwrap().visible(0).collect::<Vec<_>>(), ["한글 2", "한글 5"]);

        let path = profile.path().join(FILE);
        let before = fs::read(&path).unwrap();
        let handle = std::fs::OpenOptions::new().read(true).share_mode(1).open(&path).unwrap();
        assert!(reopened.set_recent_font_display(Some(4)).is_err());
        drop(handle);
        assert_eq!(fs::read(&path).unwrap(), before);
        for (raw, future) in [(br#"{"schema":9,"unknown":true}"#.as_slice(), true), (b"{", false)] {
            fs::write(&path, raw).unwrap();
            let result = reopened.record_recent_font(RecentFont { language: 1, name: "Latin".into() });
            if future {
                assert!(matches!(result, Err(ViewPreferencesError::UnsupportedSchema(9))));
            } else {
                assert!(matches!(result, Err(ViewPreferencesError::CorruptSnapshot)));
            }
            assert_eq!(fs::read(&path).unwrap(), raw);
        }
    }
}
