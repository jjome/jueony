//! Protection of open documents: the 열기 암호 a document is saved under, its 쓰기 암호, 배포용
//! 문서 and protected personal details.
//!
//! An 열기 암호 lives only here, in memory that is wiped when the document closes. It goes to the
//! engine to encrypt a save or a recovery draft and nowhere else: not to a log, a preference, a
//! notice or the undo history. A document opened without its 쓰기 암호 and every 배포용 문서 is
//! sealed as a read-only document is, so the editing, saving and recovery ports refuse it.
use super::save::save_to_binding;
use super::{EngineDocument, Host, PreparedPlainFile, allocate_document_id, save};
use crate::contracts::{DocumentEngine, DocumentError, DocumentFormat, DocumentSecurityEngine, FileError, SaveReceipt};
use crate::document_security::{DistributionLimits, DocumentProtection, DocumentScript, PrivateDetail, PrivateField};
use crate::editing::Editing;
use crate::model::DocumentVersion;
use std::path::PathBuf;
use zeroize::Zeroizing;

#[derive(Default)]
pub(crate) struct DocumentSecurity {
    password: Option<Zeroizing<Vec<u8>>>,
    /// The 쓰기 암호 record the next save writes: a salted hash the window layer made.
    write_record: Option<String>,
    write_locked: bool,
    distribution: Option<DistributionLimits>,
}

/// An 열기 암호 on its way to a document made from the one it protects. It can only be given to
/// [`Host::protect_copy`]; nothing reads or shows it.
pub struct CopyPassword(Zeroizing<Vec<u8>>);

/// The bytes a save writes: encrypted when the document has an 열기 암호.
pub(super) fn encode_secured(
    editing: &Editing<crate::adapters::RhwpWrap>, document: &EngineDocument, format: DocumentFormat,
    security: Option<&DocumentSecurity>,
) -> Result<Vec<u8>, DocumentError> {
    if security.is_some_and(|security| security.write_locked || security.distribution.is_some()) {
        return Err(DocumentError::ProtectedDocument);
    }
    match security.and_then(|security| security.password.as_ref()) {
        Some(password) => editing.engine().encode_protected(document.engine_document(), format, password),
        None => editing.encode(document, format),
    }
}

/// Whether what `story` goes into is at the same place in `copy` as in `live`.
fn same_place(
    engine: &crate::adapters::RhwpWrap, live: &<crate::adapters::RhwpWrap as DocumentEngine>::Document,
    copy: &<crate::adapters::RhwpWrap as DocumentEngine>::Document, story: &crate::TypedStory,
) -> bool {
    use crate::annotations::AnnotationEdit;
    use crate::{CommentParagraph, TypedStory};
    match story {
        TypedStory::Screen { target, .. } => match (&target.paragraph, target.note()) {
            (CommentParagraph::Whole(crate::EditedStory::TextBox(place)), _) if place.is_caption() => {
                let captions = |document| crate::adapters::RhwpWrap::story_paragraphs(document).into_iter()
                    .filter(|info| info.kind == crate::story_edits::StoryKind::Caption).map(|info| (info.place, info.text)).collect::<Vec<_>>();
                captions(live) == captions(copy)
            }
            (CommentParagraph::Whole(crate::EditedStory::TextBox(place)), _) =>
                engine.text_box_of(live, &place.path()) == engine.text_box_of(copy, &place.path()),
            (CommentParagraph::Whole(_), _) => engine.document_stories(live) == engine.document_stories(copy),
            (_, Some(place)) => {
                let note = |document| engine.annotations(document).notes.into_iter().find(|note| note.place == place);
                note(live).is_some_and(|here| note(copy).is_some_and(|there| (here.kind, here.byte, here.text) == (there.kind, there.byte, there.text)))
            }
            _ => engine.hidden_comments_in(live, &target.paragraph) == engine.hidden_comments_in(copy, &target.paragraph),
        },
        TypedStory::Box(AnnotationEdit::SetMemo { place, .. }) => {
            let memo = |document| engine.annotations(document).memos.into_iter().find(|memo| memo.place == *place);
            memo(live).is_some_and(|here| memo(copy).is_some_and(|there| (here.bytes, here.text) == (there.bytes, there.text)))
        }
        TypedStory::Box(AnnotationEdit::SetForms(forms)) => {
            let listed = engine.annotations(copy).forms;
            forms.iter().all(|(place, form)| listed.iter().any(|there| there.place == *place && there.data.name == form.name))
        }
        TypedStory::Box(_) => false,
    }
}

impl Host {
    /// A 배포용 문서 prepared to be shown, or the error it was refused with.
    pub(super) fn prepare_distribution(
        &self, file: crate::file_storage::FileBinding, bytes: &[u8], refused: DocumentError,
    ) -> Result<super::PreparedFileOpen, FileError> {
        let opened = self.engine().open_distribution(bytes).map_err(FileError::Document)?;
        let (document, limits) = opened.ok_or(FileError::Document(refused))?;
        Ok(super::PreparedFileOpen::Plain(PreparedPlainFile { file, document, distribution: Some(limits) }))
    }

    /// Opens a 배포용 문서 file by path, as `open_file` opens the others.
    pub(super) fn open_distribution_file(
        &mut self, file: crate::file_storage::FileBinding, bytes: &[u8], refused: DocumentError,
    ) -> Result<DocumentVersion, FileError> {
        match self.prepare_distribution(file, bytes, refused)? {
            super::PreparedFileOpen::Plain(prepared) => self.attach_prepared_file(prepared),
            super::PreparedFileOpen::Protected(_) => Err(FileError::Document(refused)),
        }
    }

    /// Notes how a document just opened from its file is protected, and seals it when it may not be
    /// changed.
    pub(super) fn note_protection(&mut self, version: DocumentVersion, distribution: Option<DistributionLimits>) {
        let Some(document) = self.documents.get_mut(&version.document) else { return };
        let write_record = self.editing.engine().write_protection(document.engine_document());
        let write_locked = write_record.is_some();
        if write_locked || distribution.is_some() {
            document.seal_content();
        }
        if write_record.is_some() || distribution.is_some() {
            let security = self.security.entry(version.document).or_default();
            security.write_record = write_record;
            security.write_locked = write_locked;
            security.distribution = distribution;
        }
    }

    pub(crate) fn document_protection(&self, version: DocumentVersion) -> DocumentProtection {
        self.security.get(&version.document).map(|security| DocumentProtection {
            open_password: security.password.is_some(),
            write_password: security.write_record.is_some(),
            write_locked: security.write_locked,
            distribution: security.distribution,
        }).unwrap_or_default()
    }

    /// Opens the selected protected file for editing under `password`.
    pub(crate) fn attach_protected_file(
        &mut self, selected: crate::ProtectedFileOpen, password: &[u8],
    ) -> Result<DocumentVersion, FileError> {
        let file = selected.into_binding();
        let bytes = file.read_bound_bytes()?;
        let document = self.engine().open_protected(&bytes, file.format(), password).map_err(FileError::Document)?;
        let _source = file.hold_verified_source()?;
        let version = self.register(|editing, id| editing.create_from(id, document)).map_err(FileError::Document)?;
        self.files.insert(version.document, file);
        self.security.entry(version.document).or_default().password = Some(Zeroizing::new(password.to_vec()));
        self.note_protection(version, None);
        Ok(version)
    }

    /// Opens a protected recovery draft as an unbound document that keeps its password.
    pub(crate) fn open_protected_draft(
        &mut self, bytes: &[u8], format: DocumentFormat, password: &[u8],
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.engine().open_protected(bytes, format, password)?;
        let version = self.register(|editing, id| editing.create_from(id, document))?;
        self.security.entry(version.document).or_default().password = Some(Zeroizing::new(password.to_vec()));
        self.keep_write_record(version);
        Ok(version)
    }

    /// A draft was made by someone who could change the document, so it stays open for changes and
    /// its later saves keep the 쓰기 암호.
    fn keep_write_record(&mut self, version: DocumentVersion) {
        let Some(document) = self.documents.get(&version.document) else { return };
        if let Some(record) = self.editing.engine().write_protection(document.engine_document()) {
            self.security.entry(version.document).or_default().write_record = Some(record);
        }
    }

    /// Whether `password` is the 열기 암호 the open document has now.
    pub(crate) fn check_open_password(&self, version: DocumentVersion, password: &[u8]) -> bool {
        self.security.get(&version.document).and_then(|security| security.password.as_ref())
            .is_some_and(|current| !password.is_empty() && current.as_slice() == password)
    }

    /// The document's 쓰기 암호 record, for checking a typed password against it.
    pub(crate) fn write_password_record(&self, version: DocumentVersion) -> Option<String> {
        self.security.get(&version.document)?.write_record.clone()
    }

    /// Lets a document opened without its 쓰기 암호 be changed. The caller checked the password
    /// against `write_password_record`; `record` names what it checked.
    pub(crate) fn unlock_writing(&mut self, version: DocumentVersion, record: &str) -> Result<(), DocumentError> {
        self.current_document(version)?;
        let security = self.security.get_mut(&version.document).ok_or(DocumentError::ProtectedDocument)?;
        if !security.write_locked || security.distribution.is_some() || security.write_record.as_deref() != Some(record) {
            return Err(DocumentError::ProtectedDocument);
        }
        security.write_locked = false;
        self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?.unseal_content();
        Ok(())
    }

    /// Sets, changes or removes both passwords of the open document; its next save applies them. A
    /// value of None leaves that password as it is, Some(None) removes it.
    pub(crate) fn set_document_passwords(
        &mut self, version: DocumentVersion, open: Option<Option<Zeroizing<Vec<u8>>>>, write: Option<Option<String>>,
    ) -> Result<(), DocumentError> {
        if self.current_document(version)?.content_read_only() {
            return Err(DocumentError::ProtectedDocument);
        }
        if matches!(&open, Some(Some(password)) if password.is_empty()) {
            return Err(DocumentError::InvalidRange);
        }
        let security = self.security.entry(version.document).or_default();
        if let Some(open) = open {
            security.password = open;
        }
        if let Some(write) = write {
            security.write_record = write;
        }
        self.sync_write_record(version);
        Ok(())
    }

    /// Puts the 쓰기 암호 record into the engine document, where undo may have dropped it.
    pub(super) fn sync_write_record(&mut self, version: DocumentVersion) {
        let Some(security) = self.security.get(&version.document) else { return };
        if security.write_locked || security.distribution.is_some() {
            return;
        }
        if let Some(document) = self.documents.get_mut(&version.document) {
            self.editing.set_write_protection(document, security.write_record.as_deref());
        }
    }

    /// The bytes of a recovery draft: encrypted under the document's own password.
    pub(crate) fn encode_draft(&self, version: DocumentVersion, format: DocumentFormat) -> Result<Vec<u8>, DocumentError> {
        encode_secured(&self.editing, self.current_document(version)?, format, self.security.get(&version.document))
    }

    /// As [`Self::encode_draft`] with what is being typed outside the document (`typed`) put into a
    /// copy of it. The open document, its history and its version stay as they are.
    pub(crate) fn encode_typed_draft(
        &self, version: DocumentVersion, format: DocumentFormat, typed: &[crate::TypedStory],
    ) -> Result<Vec<u8>, DocumentError> {
        let document = self.current_document(version)?;
        let security = self.security.get(&version.document);
        if security.is_some_and(|security| security.write_locked || security.distribution.is_some()) {
            return Err(DocumentError::ProtectedDocument);
        }
        let engine = self.engine();
        let live = document.engine_document();
        let mut copy = engine.open(&engine.encode(live, format)?)?;
        for story in typed {
            // The place must name the same thing in the copy, read back from its own bytes.
            if !same_place(engine, live, &copy, story) {
                return Err(DocumentError::EngineFailure);
            }
            match story {
                crate::TypedStory::Screen { target, story } => engine.set_hidden_comment_story_in(&mut copy, target, story)?,
                crate::TypedStory::Box(edit) => engine.edit_annotation(&mut copy, edit)?,
            }
        }
        match security.and_then(|security| security.password.as_ref()) {
            Some(password) => engine.encode_protected(&copy, format, password),
            None => engine.encode(&copy, format),
        }
    }

    /// The 열기 암호 of `version` for a document made from it ([`Self::protect_copy`]); none when it
    /// has none.
    pub(crate) fn password_for_copy(&self, version: DocumentVersion) -> Option<CopyPassword> {
        self.security.get(&version.document)?.password.clone().map(CopyPassword)
    }

    /// Puts a document made from a protected one under the same 열기 암호, for its saves and drafts.
    pub(crate) fn protect_copy(&mut self, version: DocumentVersion, password: &CopyPassword) -> Result<(), DocumentError> {
        self.set_document_passwords(version, Some(Some(password.0.clone())), None)
    }

    /// The bytes of another file of the same document (동시 저장): under the same password.
    pub(crate) fn encode_companion(&self, version: DocumentVersion, format: DocumentFormat) -> Result<Vec<u8>, DocumentError> {
        self.encode_draft(version, format)
    }

    /// 배포용 문서로 저장: a separate HWP file; the open document and its file stay as they are.
    pub(crate) fn export_distribution_copy(
        &self, version: DocumentVersion, path: PathBuf, password: &str, limits: DistributionLimits,
    ) -> Result<SaveReceipt, FileError> {
        let document = self.current_document(version).map_err(FileError::Document)?;
        if document.content_read_only() || password.is_empty() {
            return Err(FileError::Document(DocumentError::ProtectedDocument));
        }
        let engine = self.engine();
        save::save_copy(path, version, Some(DocumentFormat::Hwp), |_| {
            engine.encode_distribution(document.engine_document(), password, limits).map(|bytes| (bytes, ()))
        }, || Ok(None)).map(|(receipt, ())| receipt)
    }

    /// Writes the open 배포용 문서 again under a new password and limits, given its current password.
    pub(crate) fn change_distribution_password(
        &mut self, version: DocumentVersion, current: &str, new: &str, limits: DistributionLimits,
    ) -> Result<SaveReceipt, FileError> {
        self.current_document(version).map_err(FileError::Document)?;
        if self.document_protection(version).distribution.is_none() || new.is_empty() {
            return Err(FileError::Document(DocumentError::ProtectedDocument));
        }
        let editing = &self.editing;
        let file = self.files.get_mut(&version.document).ok_or(FileError::NoFileBinding)?;
        let bytes = file.read_bound_bytes()?;
        let document = editing.engine().release_distribution(&bytes, current).map_err(FileError::Document)?;
        let encoded = editing.engine().encode_distribution(&document, new, limits).map_err(FileError::Document)?;
        let (receipt, ()) = save_to_binding(file, version, |_| Ok(encoded), |_, _, _, _| ())?;
        self.security.entry(version.document).or_default().distribution = Some(limits);
        Ok(receipt)
    }

    /// Turns the open 배포용 문서 into an ordinary document that can be edited, given its password.
    /// Its file changes only when it is saved. The old document is closed.
    pub(crate) fn release_distribution(
        &mut self, version: DocumentVersion, password: &str,
    ) -> Result<DocumentVersion, FileError> {
        self.current_document(version).map_err(FileError::Document)?;
        if self.document_protection(version).distribution.is_none() {
            return Err(FileError::Document(DocumentError::ProtectedDocument));
        }
        let bytes = self.files.get(&version.document).ok_or(FileError::NoFileBinding)?.read_bound_bytes()?;
        let document = self.engine().release_distribution(&bytes, password).map_err(FileError::Document)?;
        let id = allocate_document_id().map_err(FileError::Document)?;
        let mut released = self.editing.create_from(id, document).map_err(FileError::Document)?;
        released.edit_policy = self.documents.get(&version.document).and_then(|document| document.edit_policy.clone());
        let next = released.version();
        let file = self.files.remove(&version.document).expect("bound distribution document");
        self.documents.remove(&version.document);
        self.security.remove(&version.document);
        self.documents.insert(id, released);
        self.files.insert(id, file);
        Ok(next)
    }

    /// Refuses text and object copies from a 배포용 문서 that forbids them.
    pub(crate) fn copy_allowed(&self, version: DocumentVersion) -> bool {
        !self.document_protection(version).distribution.is_some_and(|limits| limits.no_copy)
    }

    pub(crate) fn print_allowed(&self, version: DocumentVersion) -> bool {
        !self.document_protection(version).distribution.is_some_and(|limits| limits.no_print)
    }

    /// Whether another file may be made from the document: never from a 배포용 문서.
    pub(crate) fn check_export(&self, version: DocumentVersion) -> Result<(), DocumentError> {
        match self.document_protection(version).distribution {
            Some(_) => Err(DocumentError::ProtectedDocument),
            None => Ok(()),
        }
    }

    pub(crate) fn check_copy(&self, version: DocumentVersion) -> Result<(), DocumentError> {
        if self.copy_allowed(version) { Ok(()) } else { Err(DocumentError::ProtectedDocument) }
    }

    pub(super) fn check_print(&self, version: DocumentVersion) -> Result<(), DocumentError> {
        if self.print_allowed(version) { Ok(()) } else { Err(DocumentError::ProtectedDocument) }
    }

    pub(crate) fn private_fields(&self, version: DocumentVersion) -> Result<Vec<PrivateField>, DocumentError> {
        Ok(self.engine().private_fields(self.current_document(version)?.engine_document()))
    }

    /// The parts of `bytes` at `place` that 선택 글자 보호 can put behind a mask.
    pub(crate) fn protectable_text(
        &self, version: DocumentVersion, place: &crate::story_edits::StoryAddress, bytes: &std::ops::Range<usize>,
    ) -> Result<Vec<std::ops::Range<usize>>, DocumentError> {
        Ok(self.engine().protectable_text(self.current_document(version)?.engine_document(), place, bytes))
    }

    pub(crate) fn protect_private(
        &mut self, version: DocumentVersion, details: &[PrivateDetail],
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.protect_private(document, version, details)
    }

    pub(crate) fn release_private(
        &mut self, version: DocumentVersion, originals: &[Option<String>],
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.release_private(document, version, originals)
    }

    pub(crate) fn reseal_private(
        &mut self, version: DocumentVersion, sealed: &[Option<String>],
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.reseal_private(document, version, sealed)
    }

    pub(crate) fn document_scripts(&self, version: DocumentVersion) -> Result<Vec<DocumentScript>, DocumentError> {
        Ok(self.engine().document_scripts(self.current_document(version)?.engine_document()))
    }
}

impl Host {
    /// A workspace history version of `version`'s file, which may be encrypted under its password.
    pub(super) fn open_restored(
        &self, version: DocumentVersion, id: crate::model::DocumentId, bytes: &[u8],
    ) -> Result<EngineDocument, DocumentError> {
        match self.editing.open(id, bytes) {
            Err(DocumentError::ProtectedDocument) => {
                let password = self.security.get(&version.document).and_then(|security| security.password.as_ref())
                    .ok_or(DocumentError::ProtectedDocument)?;
                let format = self.files.get(&version.document).ok_or(DocumentError::DocumentNotFound)?.format();
                self.editing.create_from(id, self.engine().open_protected(bytes, format, password)?)
            }
            opened => opened,
        }
    }

    /// The restored file is what history held: it keeps the password only when it is encrypted.
    pub(super) fn restore_security(&mut self, from: DocumentVersion, to: crate::model::DocumentId, receipt: &SaveReceipt) {
        let encrypted = self.files.get(&to).and_then(|file| file.read_bound_bytes().ok())
            .is_some_and(|bytes| crate::contracts::DocumentReads::is_password_protected(self.engine(), &bytes));
        let previous = self.security.remove(&from.document);
        if let Some(password) = previous.and_then(|security| security.password).filter(|_| encrypted) {
            self.security.entry(to).or_default().password = Some(password);
        }
        self.keep_write_record(receipt.version);
    }
}
