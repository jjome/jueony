use super::*;

const FILE: &str = "calendar-format.json";
const LOCK: &str = "calendar-format.lock";
const MAX_SETTING_BYTES: u64 = 4096;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CalendarStampFormat {
    #[default]
    DateDots,
    DateKorean,
    DateIso,
    Time,
    DateTime,
}

impl CalendarStampFormat {
    pub const ALL: [Self; 5] = [Self::DateDots, Self::DateKorean, Self::DateIso, Self::Time, Self::DateTime];
}

#[derive(Deserialize)]
struct Header {
    version: u32,
}

#[derive(Deserialize, Serialize)]
struct Record {
    version: u32,
    format: CalendarStampFormat,
    #[serde(flatten)]
    extra: serde_json::Map<String, serde_json::Value>,
}

fn decode(bytes: &[u8]) -> Result<Record, ViewPreferencesError> {
    let header: Header = serde_json::from_slice(bytes).map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
    if header.version != 1 {
        return Err(ViewPreferencesError::UnsupportedSchema(header.version));
    }
    serde_json::from_slice(bytes).map_err(|_| ViewPreferencesError::CorruptSnapshot)
}

impl ViewPreferencesStore {
    pub fn load_calendar_format(&self) -> Result<CalendarStampFormat, ViewPreferencesError> {
        if self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let bytes = snapshot_bytes(&self.directory.join(FILE), MAX_SETTING_BYTES)?;
        Ok(bytes.as_deref().map(decode).transpose()?.map_or_else(CalendarStampFormat::default, |record| record.format))
    }

    pub fn save_calendar_format(&self, format: CalendarStampFormat) -> Result<(), ViewPreferencesError> {
        if self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let _writer = lock_writers(&self.directory.join(LOCK))?;
        let target = self.directory.join(FILE);
        let before = snapshot_bytes(&target, MAX_SETTING_BYTES)?;
        let mut record = match &before {
            Some(bytes) => {
                let record = decode(bytes)?;
                if record.format == format {
                    return Ok(());
                }
                record
            }
            None => Record { version: 1, format, extra: serde_json::Map::new() },
        };
        record.format = format;
        let bytes = serde_json::to_vec(&record).map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
        if bytes.len() as u64 > MAX_SETTING_BYTES {
            return Err(ViewPreferencesError::TooLarge);
        }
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
