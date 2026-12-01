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
    confirmed_ttf: Option<[bool; 7]>,
}

impl RepresentativeFontSnapshot {
    pub fn confirmed_ttf(&self) -> Option<&[bool; 7]> { self.confirmed_ttf.as_ref() }

    pub fn value(&self) -> &RepresentativeFonts {
        &self.value
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    schema: u32,
    fonts: RepresentativeFonts,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    confirmed_ttf: Option<[bool; 7]>,
}

fn decode(bytes: &[u8]) -> Result<Saved, ViewPreferencesError> {
    let header: SnapshotHeader = serde_json::from_slice(bytes).map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
    if !matches!(header.schema, 1 | 2) {
        return Err(ViewPreferencesError::UnsupportedSchema(header.schema));
    }
    let saved: Saved = serde_json::from_slice(bytes).map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
    (saved.fonts.valid() && (header.schema == 2) == saved.confirmed_ttf.is_some())
        .then_some(saved).ok_or(ViewPreferencesError::CorruptSnapshot)
}

impl ViewPreferencesStore {
    pub fn load_representative_fonts(&self) -> Result<Option<RepresentativeFontSnapshot>, ViewPreferencesError> {
        if self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let target = self.directory.join(FILE);
        let Some(bytes) = snapshot_bytes(&target, MAX_BYTES)? else { return Ok(None) };
        let Saved { fonts: value, confirmed_ttf, .. } = decode(&bytes)?;
        Ok(Some(RepresentativeFontSnapshot { target, bytes, value, confirmed_ttf }))
    }

    pub fn save_representative_fonts(
        &self, expected: Option<&RepresentativeFontSnapshot>, fonts: RepresentativeFonts,
    ) -> Result<(), ViewPreferencesError> {
        self.save_representative_fonts_with_kind(expected, fonts, None)
    }

    /// Save the kind verified from the selected document's font tables by the editor.
    pub fn save_verified_representative_fonts(
        &self, expected: Option<&RepresentativeFontSnapshot>, fonts: RepresentativeFonts,
        confirmed_ttf: [bool; 7],
    ) -> Result<(), ViewPreferencesError> {
        let kinds = confirmed_ttf.iter().any(|confirmed| *confirmed).then_some(confirmed_ttf);
        self.save_representative_fonts_with_kind(expected, fonts, kinds)
    }

    /// Moves a representative font file that no version can read aside to
    /// `representative-fonts.json.damaged-<sha256 prefix>`, keeping its
    /// bytes, so a new choice can be saved. A readable file and one of a newer
    /// schema stay in place. Returns where the damaged file went.
    pub fn set_aside_damaged_representative_fonts(&self) -> Result<Option<PathBuf>, ViewPreferencesError> {
        if self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let _lock = lock_writers(&self.directory.join("representative-fonts.lock"))?;
        let target = self.directory.join(FILE);
        // Files above this bound are left for the user rather than judged.
        let Some(bytes) = snapshot_bytes(&target, 1024 * 1024)? else { return Ok(None) };
        if bytes.len() as u64 <= MAX_BYTES && matches!(decode(&bytes), Ok(_) | Err(ViewPreferencesError::UnsupportedSchema(_))) {
            return Ok(None);
        }
        let digest = Sha256::digest(&bytes);
        let tag: String = digest[..8].iter().map(|byte| format!("{byte:02x}")).collect();
        let aside = self.directory.join(format!("{FILE}.damaged-{tag}"));
        if aside.exists() {
            // The same damaged bytes are already kept.
            std::fs::remove_file(&target)?;
        } else {
            std::fs::rename(&target, &aside)?;
        }
        Ok(Some(aside))
    }

    fn save_representative_fonts_with_kind(
        &self, expected: Option<&RepresentativeFontSnapshot>, fonts: RepresentativeFonts,
        confirmed_ttf: Option<[bool; 7]>,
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
        if previous.as_ref().is_some_and(|snapshot| snapshot.value == fonts && snapshot.confirmed_ttf == confirmed_ttf) {
            return Ok(());
        }
        let schema = if confirmed_ttf.is_some() { 2 } else { 1 };
        let bytes = serde_json::to_vec(&Saved { schema, fonts, confirmed_ttf }).map_err(|_| ViewPreferencesError::InvalidEntry)?;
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

    #[test]
    fn representative_font_v1_preserves_names_without_ttf_proof_and_v2_reopens_exact_slots() {
        let directory = tempfile::tempdir().unwrap();
        let store = ViewPreferencesStore::open(directory.path()).unwrap();
        let names = fonts("G113 synthetic");
        store.save_representative_fonts(None, names.clone()).unwrap();
        let legacy = store.load_representative_fonts().unwrap().unwrap();
        assert_eq!(legacy.value(), &names);
        assert_eq!(legacy.confirmed_ttf(), None);
        assert_eq!(legacy.value().resolve(|slot| Ok(vec![(12, names.0[slot].clone())])).unwrap(), [12; 7]);

        let confirmed = [true, true, true, true, true, true, false];
        store.save_verified_representative_fonts(Some(&legacy), names.clone(), confirmed).unwrap();
        let reopened = ViewPreferencesStore::open(directory.path()).unwrap();
        let current = reopened.load_representative_fonts().unwrap().unwrap();
        assert_eq!(current.value(), &names);
        assert_eq!(current.confirmed_ttf(), Some(&confirmed));
        assert!(matches!(reopened.save_representative_fonts(Some(&legacy), names), Err(ViewPreferencesError::Conflict)));
    }

    #[test]
    fn representative_fonts_g116_conflicts_retry_and_document_history() {
        use crate::{DocumentError, DocumentFormat, Paragraph, ReplaceText, TextPosition, TextRange};
        use std::io::{Cursor, Read};
        use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

        let scratch = tempfile::tempdir().unwrap();
        let first = ViewPreferencesStore::open(scratch.path()).unwrap();
        let second = ViewPreferencesStore::open(scratch.path()).unwrap();
        let path = scratch.path().join(FILE);

        let mut editor = crate::open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let text = "한A字あ📝 끝";
        let selected = "한A字あ📝".len();
        let at = |byte| TextPosition { paragraph, byte };
        let range = || TextRange { paragraph, bytes: 0..selected };
        let blank = editor.create_document().unwrap();
        let typed = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: text,
        }).unwrap();
        let hwpx = editor.encode_document(typed, DocumentFormat::Hwpx).unwrap();
        // Give every existing slot declaration a deterministic synthetic name.
        // Keep its type, ID, and all character-shape references intact.
        let mut input = ZipArchive::new(Cursor::new(hwpx)).unwrap();
        let mut header = String::new();
        input.by_name("Contents/header.xml").unwrap().read_to_string(&mut header).unwrap();
        let tree = roxmltree::Document::parse(&header).unwrap();
        let names = tree.descendants().filter(|node| node.has_tag_name("fontface"))
            .enumerate().flat_map(|(slot, group)| {
                group.children().filter(|node| node.has_tag_name("font")).map(move |font| {
                    let face = font.attribute_node("face").unwrap();
                    let id = font.attribute("id").unwrap();
                    (face.range_value(), format!("G116 slot {slot} face {id}"))
                })
            }).collect::<Vec<_>>();
        assert!(!names.is_empty());
        for (range, name) in names.into_iter().rev() {
            header.replace_range(range, &name);
        }
        let mut output = ZipWriter::new(Cursor::new(Vec::new()));
        for index in 0..input.len() {
            let entry = input.by_index(index).unwrap();
            if entry.name() == "Contents/header.xml" {
                output.start_file(entry.name(), SimpleFileOptions::default()).unwrap();
                output.write_all(header.as_bytes()).unwrap();
            } else {
                output.raw_copy_file(entry).unwrap();
            }
        }
        let synthetic = output.finish().unwrap().into_inner();
        let source = editor.open_document(&synthetic).unwrap();
        let original = editor.body_font_ids_at(source, at(0)).unwrap();
        let declarations = |editor: &crate::Jueony, version| {
            std::array::from_fn::<_, 7, _>(|slot| editor.font_declarations(version, slot).unwrap())
        };
        let existing = declarations(&editor, source);
        let wanted = std::array::from_fn(|slot| {
            existing[slot].iter().find(|(id, _)| *id != original[slot]).unwrap().0
        });
        let preset = RepresentativeFonts(std::array::from_fn(|slot| {
            existing[slot].iter().find(|(id, _)| *id == wanted[slot]).unwrap().1.clone()
        }));
        let mut collision = existing.clone();
        collision[6].push((u16::MAX, preset.0[6].clone()));
        assert_eq!(preset.resolve(|slot| Ok(collision[slot].clone())), Err(DocumentError::Unsupported));

        first.save_representative_fonts(None, fonts("initial")).unwrap();
        let stale = first.load_representative_fonts().unwrap().unwrap();
        second.save_representative_fonts(Some(&stale), fonts("other window")).unwrap();
        let winner = fs::read(&path).unwrap();
        assert!(matches!(first.save_representative_fonts(Some(&stale), preset.clone()), Err(ViewPreferencesError::Conflict)));
        let current = first.load_representative_fonts().unwrap().unwrap();

        let sharing = OpenOptions::new().read(true).share_mode(SHARE_READ).open(&path).unwrap();
        assert!(matches!(first.save_representative_fonts(Some(&current), preset.clone()), Err(ViewPreferencesError::Io(error))
            if matches!(error.raw_os_error(), Some(5 | 32))));
        drop(sharing);
        assert_eq!(fs::read(&path).unwrap(), winner);

        let lock_path = scratch.path().join("representative-fonts.lock");
        let mut permissions = fs::metadata(&lock_path).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&lock_path, permissions.clone()).unwrap();
        let denied = first.save_representative_fonts(Some(&current), preset.clone());
        permissions.set_readonly(false);
        fs::set_permissions(&lock_path, permissions).unwrap();
        assert!(matches!(denied, Err(ViewPreferencesError::Io(error)) if error.kind() == io::ErrorKind::PermissionDenied));
        assert_eq!(fs::read(&path).unwrap(), winner);
        first.save_representative_fonts(Some(&current), preset.clone()).unwrap();
        let saved = second.load_representative_fonts().unwrap().unwrap();
        assert_eq!(saved.value(), &preset);
        let committed = fs::read(&path).unwrap();

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = editor.encode_document(source, format).unwrap();
            let mut window = crate::open();
            let opened = window.open_document(&bytes).unwrap();
            let ids = saved.value().resolve(|slot| window.font_declarations(opened, slot)).unwrap();
            assert_eq!(ids, wanted);
            let applied = window.set_body_font_ids(opened, range(), ids).unwrap();
            assert!(matches!(window.set_body_font_ids(opened, range(), original), Err(DocumentError::StaleVersion)));
            let undone = window.undo(applied).unwrap();
            let assert_reopened = |window: &crate::Jueony, version, selected_ids| {
                let mut reopened = crate::open();
                let saved = reopened.open_document(&window.encode_document(version, format).unwrap()).unwrap();
                assert_eq!(reopened.paragraph(saved, paragraph).unwrap(), text);
                assert_eq!(declarations(&reopened, saved), existing);
                for (byte, _) in text.char_indices() {
                    assert_eq!(reopened.body_font_ids_at(saved, at(byte)).unwrap(),
                        if byte < selected { selected_ids } else { original });
                }
            };
            assert_reopened(&window, undone, original);
            let redone = window.redo(undone).unwrap();
            assert_reopened(&window, redone, wanted);
            assert_eq!(editor.encode_document(source, format).unwrap(), bytes);
        }
        assert_eq!(fs::read(&path).unwrap(), committed);
    }
}

#[cfg(test)]
#[path = "view_preferences_representative_fonts_g116_tests.rs"]
mod g116_tests;
