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

/// Hangul 2024's 날짜/시간 형식 (Ctrl+K,F): the 기본 형식 row chosen last (0 to 14, in Hangul's
/// order) and its 입력 형식, 코드로 넣기 when `code`. 날짜/시간 문자열 and 날짜/시간 코드 use the row.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct CalendarDateStyle {
    pub row: u8,
    pub code: bool,
}

impl CalendarDateStyle {
    pub const ROWS: u8 = 15;
}

#[derive(Deserialize)]
struct Header {
    version: u32,
}

#[derive(Deserialize, Serialize)]
struct Record {
    version: u32,
    format: CalendarStampFormat,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    style: Option<CalendarDateStyle>,
    #[serde(flatten)]
    extra: serde_json::Map<String, serde_json::Value>,
}

fn decode(bytes: &[u8]) -> Result<Record, ViewPreferencesError> {
    let header: Header = serde_json::from_slice(bytes).map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
    if header.version != 1 {
        return Err(ViewPreferencesError::UnsupportedSchema(header.version));
    }
    let record: Record = serde_json::from_slice(bytes).map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
    if record.style.is_some_and(|style| style.row >= CalendarDateStyle::ROWS) {
        return Err(ViewPreferencesError::CorruptSnapshot);
    }
    Ok(record)
}

impl ViewPreferencesStore {
    fn load_calendar_record(&self) -> Result<Option<Record>, ViewPreferencesError> {
        if self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let bytes = snapshot_bytes(&self.directory.join(FILE), MAX_SETTING_BYTES)?;
        bytes.as_deref().map(decode).transpose()
    }

    pub fn load_calendar_format(&self) -> Result<CalendarStampFormat, ViewPreferencesError> {
        Ok(self.load_calendar_record()?.map_or_else(CalendarStampFormat::default, |record| record.format))
    }

    /// The 날짜/시간 형식 chosen last; None before one was ever chosen.
    pub fn load_calendar_style(&self) -> Result<Option<CalendarDateStyle>, ViewPreferencesError> {
        Ok(self.load_calendar_record()?.and_then(|record| record.style))
    }

    pub fn save_calendar_format(&self, format: CalendarStampFormat) -> Result<(), ViewPreferencesError> {
        self.update_calendar_record(|record| record.format = format)
    }

    pub fn save_calendar_style(&self, style: CalendarDateStyle) -> Result<(), ViewPreferencesError> {
        if style.row >= CalendarDateStyle::ROWS {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        self.update_calendar_record(|record| record.style = Some(style))
    }

    fn update_calendar_record(&self, change: impl FnOnce(&mut Record)) -> Result<(), ViewPreferencesError> {
        if self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let _writer = lock_writers(&self.directory.join(LOCK))?;
        let target = self.directory.join(FILE);
        let before = snapshot_bytes(&target, MAX_SETTING_BYTES)?;
        let mut record = match &before {
            Some(bytes) => decode(bytes)?,
            None => Record { version: 1, format: CalendarStampFormat::default(), style: None, extra: serde_json::Map::new() },
        };
        let unchanged = (record.format, record.style);
        change(&mut record);
        if before.is_some() && (record.format, record.style) == unchanged {
            return Ok(());
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_date_style_is_kept_beside_the_old_format_and_unknown_fields() {
        let folder = tempfile::tempdir().unwrap();
        let store = ViewPreferencesStore::open(folder.path()).unwrap();
        assert_eq!(store.load_calendar_style().unwrap(), None);
        store.save_calendar_style(CalendarDateStyle { row: 11, code: true }).unwrap();
        assert_eq!(store.load_calendar_style().unwrap(), Some(CalendarDateStyle { row: 11, code: true }));
        assert_eq!(store.load_calendar_format().unwrap(), CalendarStampFormat::default());
        let path = folder.path().join(FILE);
        let mut value: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        value["later"] = serde_json::json!(1);
        std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        store.save_calendar_format(CalendarStampFormat::Time).unwrap();
        let value: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(value["later"], 1);
        assert_eq!(value["style"], serde_json::json!({"row": 11, "code": true}));
        assert!(matches!(store.save_calendar_style(CalendarDateStyle { row: 15, code: false }), Err(ViewPreferencesError::InvalidEntry)));
        std::fs::write(&path, br#"{"version":1,"format":"time","style":{"row":40,"code":false}}"#).unwrap();
        assert!(matches!(store.load_calendar_style(), Err(ViewPreferencesError::CorruptSnapshot)));
    }
}
