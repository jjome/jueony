use super::{Version, VersionId, decode_name};
use crate::{Error, Format, History, encode, git_error, version_prefix};
use gix::{ObjectId, objs::Kind, refs::transaction::PreviousValue};

const MAX_LABEL_OBJECT_BYTES: u64 = 3 + 40 + 1 + 240;

#[derive(Clone, Debug)]
pub struct LabeledVersion {
    pub label: String,
    pub version: Version,
}

impl History {
    /// Labels are exact UTF-8 names, unique within one document and format.
    /// Repeating the same assignment succeeds. Assigning its name to another event fails.
    pub fn label_version(&self, document: &str, format: Format, id: &VersionId, label: &str) -> Result<(), Error> {
        let reference = label_ref(document, format, label)?;
        let _writer = self.lock_writer()?;
        if !self.matches_version(document, format, id)? {
            return Err(Error::InvalidVersion);
        }
        let prefix = version_prefix(document, format)?;
        let event = id.reference.strip_prefix(&prefix).ok_or(Error::InvalidVersion)?;
        self.version_date(id.object, &decode_name(event)?)?;
        let payload = format!("v1\n{}\n{event}", id.object);
        if let Some(existing) = self.label_payload(&reference)? {
            if existing == payload.as_bytes() { return Ok(()); }
            return Err(Error::LabelExists);
        }
        let object = self.0.write_blob(payload.as_bytes()).map_err(git_error)?.detach();
        self.0.reference(reference.as_str(), object, PreviousValue::MustNotExist, "").map_err(git_error)?;
        Ok(())
    }

    /// Removes only the selected name if it still points to the reviewed exact event.
    pub fn remove_label(&self, document: &str, format: Format, id: &VersionId, label: &str) -> Result<(), Error> {
        let name = label_ref(document, format, label)?;
        let _writer = self.lock_writer()?;
        let reference = self.0.try_find_reference(name.as_str()).map_err(git_error)?
            .ok_or(Error::InvalidVersion)?;
        let target = reference.try_id().ok_or(Error::SymbolicVersion)?.detach();
        let bytes = self.read_label_object(target)?;
        if !self.resolve_label(document, format, &bytes)?.is_some_and(|version| &version.id == id) {
            return Err(Error::InvalidVersion);
        }
        reference.delete().map_err(git_error)
    }

    /// Resolves a label to its exact original event, or returns None for an absent or stale label.
    pub fn version_by_label(&self, document: &str, format: Format, label: &str) -> Result<Option<Version>, Error> {
        let reference = label_ref(document, format, label)?;
        let Some(payload) = self.label_payload(&reference)? else { return Ok(None) };
        self.resolve_label(document, format, &payload)
    }

    /// Lists live labels in UTF-8 name order. Each row retains the original event ID and name.
    pub fn labeled_versions(&self, document: &str, format: Format) -> Result<Vec<LabeledVersion>, Error> {
        let prefix = label_prefix(document, format)?;
        let refs = self.0.references().map_err(git_error)?;
        let mut versions = Vec::new();
        for reference in refs.prefixed(prefix.as_bytes()).map_err(git_error)? {
            let reference = reference.map_err(Error::Git)?;
            let full_name = std::str::from_utf8(reference.name().as_bstr()).map_err(|_| Error::InvalidVersion)?;
            let label = decode_name(full_name.strip_prefix(&prefix).ok_or(Error::InvalidVersion)?)?;
            if !is_display_label(&label) { return Err(Error::InvalidLabel); }
            let id = reference.try_id().ok_or(Error::SymbolicVersion)?.detach();
            let payload = self.read_label_object(id)?;
            if let Some(version) = self.resolve_label(document, format, &payload)? {
                versions.push(LabeledVersion { label, version });
            }
        }
        versions.sort_by(|a, b| a.label.cmp(&b.label));
        Ok(versions)
    }

    fn resolve_label(&self, document: &str, format: Format, payload: &[u8]) -> Result<Option<Version>, Error> {
        let text = std::str::from_utf8(payload).map_err(|_| Error::InvalidVersion)?;
        let (object, event) = text.strip_prefix("v1\n").and_then(|text| text.split_once('\n'))
            .ok_or(Error::InvalidVersion)?;
        let object = ObjectId::from_hex(object.as_bytes()).map_err(|_| Error::InvalidVersion)?;
        let name = decode_name(event)?;
        let id = VersionId {
            repository: self.0.git_dir().to_owned(),
            reference: format!("{}{event}", version_prefix(document, format)?),
            object,
        };
        if !self.matches_version(document, format, &id)? {
            return Ok(None);
        }
        let saved_at_ms = self.version_date(object, &name)?;
        Ok(Some(Version { id, name, saved_at_ms }))
    }

    fn label_payload(&self, reference: &str) -> Result<Option<Vec<u8>>, Error> {
        let Some(reference) = self.0.try_find_reference(reference).map_err(git_error)? else { return Ok(None) };
        let id = reference.try_id().ok_or(Error::SymbolicVersion)?.detach();
        self.read_label_object(id).map(Some)
    }

    fn read_label_object(&self, id: ObjectId) -> Result<Vec<u8>, Error> {
        let header = self.0.find_header(id).map_err(git_error)?;
        if header.kind() != Kind::Blob || header.size() > MAX_LABEL_OBJECT_BYTES {
            return Err(Error::InvalidVersion);
        }
        let mut blob = self.0.find_blob(id).map_err(git_error)?;
        Ok(std::mem::take(&mut blob.data))
    }
}

fn label_ref(document: &str, format: Format, label: &str) -> Result<String, Error> {
    if !is_display_label(label) {
        return Err(Error::InvalidLabel);
    }
    let label = encode(label).map_err(|_| Error::InvalidLabel)?;
    Ok(format!("{}{label}", label_prefix(document, format)?))
}

fn is_display_label(label: &str) -> bool {
    !label.trim().is_empty() && !label.chars().any(char::is_control)
}

fn label_prefix(document: &str, format: Format) -> Result<String, Error> {
    let version = version_prefix(document, format)?;
    Ok(format!("refs/labels/{}", version.trim_start_matches("refs/")))
}
