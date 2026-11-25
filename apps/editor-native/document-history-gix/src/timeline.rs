use crate::{Error, Format, History, encode, git_error, version_prefix};
use gix::{ObjectId, objs::{Kind, Tree, tree::{Entry, EntryKind}}};
use std::{path::PathBuf, time::{SystemTime, UNIX_EPOCH}};

#[path = "labels.rs"]
mod labels;
pub use labels::LabeledVersion;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VersionId {
    repository: PathBuf,
    reference: String,
    object: ObjectId,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Version {
    pub id: VersionId,
    pub name: String,
    /// Unix time in milliseconds. Blob-only versions written before the timeline lack a date.
    pub saved_at_ms: Option<u64>,
}

impl History {
    pub fn versions(&self, document: &str, format: Format) -> Result<Vec<Version>, Error> {
        let prefix = version_prefix(document, format)?;
        let refs = self.0.references().map_err(git_error)?;
        let repository = self.0.git_dir();
        let mut versions = Vec::new();
        for reference in refs.prefixed(prefix.as_bytes()).map_err(git_error)? {
            let reference = reference.map_err(Error::Git)?;
            let full_name = std::str::from_utf8(reference.name().as_bstr()).map_err(|_| Error::InvalidVersion)?;
            let encoded = full_name.strip_prefix(&prefix).ok_or(Error::InvalidVersion)?;
            let name = decode_name(encoded)?;
            let object = reference.try_id().ok_or(Error::SymbolicVersion)?.detach();
            let saved_at_ms = self.version_date(object, &name)?;
            versions.push(Version {
                id: VersionId { repository: repository.into(), reference: full_name.into(), object },
                name, saved_at_ms,
            });
        }
        versions.sort_by(|a, b| b.saved_at_ms.cmp(&a.saved_at_ms).then_with(|| a.name.cmp(&b.name)));
        Ok(versions)
    }

    pub fn read_version(&self, document: &str, format: Format, id: &VersionId) -> Result<Option<Vec<u8>>, Error> {
        if !self.matches_version(document, format, id)? { return Ok(None); }
        self.version_bytes(id.object).map(Some)
    }

    pub fn read_before_version(&self, document: &str, format: Format, id: &VersionId) -> Result<Option<Vec<u8>>, Error> {
        if !self.matches_version(document, format, id)? { return Ok(None); }
        let object = self.0.find_object(id.object).map_err(git_error)?;
        match object.kind {
            Kind::Blob => Ok(None),
            Kind::Tree => {
                let tree = object.into_tree();
                let Some(entry) = tree.find_entry("before") else { return Ok(None); };
                let mut blob = self.0.find_blob(entry.id()).map_err(git_error)?;
                Ok(Some(std::mem::take(&mut blob.data)))
            }
            _ => Err(Error::InvalidVersion),
        }
    }

    fn matches_version(&self, document: &str, format: Format, id: &VersionId) -> Result<bool, Error> {
        if id.repository != self.0.git_dir() || !id.reference.starts_with(&version_prefix(document, format)?) {
            return Ok(false);
        }
        let Some(reference) = self.0.try_find_reference(id.reference.as_str()).map_err(git_error)? else {
            return Ok(false);
        };
        Ok(reference.try_id().ok_or(Error::SymbolicVersion)?.detach() == id.object)
    }

    pub(super) fn write_version(&self, name: &str, bytes: &[u8], before: Option<&[u8]>) -> Result<ObjectId, Error> {
        let millis = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_| Error::InvalidTimestamp)?.as_millis();
        let millis = u64::try_from(millis).map_err(|_| Error::InvalidTimestamp)?;
        let mut metadata = millis.to_le_bytes().to_vec();
        metadata.extend_from_slice(name.as_bytes());
        let document = self.0.write_blob(bytes).map_err(git_error)?.detach();
        let metadata = self.0.write_blob(metadata).map_err(git_error)?.detach();
        let mut entries = Vec::with_capacity(3);
        if let Some(bytes) = before {
            let oid = self.0.write_blob(bytes).map_err(git_error)?.detach();
            entries.push(Entry { mode: EntryKind::Blob.into(), filename: "before".into(), oid });
        }
        entries.extend([
            Entry { mode: EntryKind::Blob.into(), filename: "document".into(), oid: document },
            Entry { mode: EntryKind::Blob.into(), filename: "metadata-v1".into(), oid: metadata },
        ]);
        self.0.write_object(Tree { entries }).map(|id| id.detach()).map_err(git_error)
    }

    pub(super) fn version_bytes(&self, id: ObjectId) -> Result<Vec<u8>, Error> {
        let mut object = self.0.find_object(id).map_err(git_error)?;
        match object.kind {
            Kind::Blob => Ok(std::mem::take(&mut object.data)),
            Kind::Tree => {
                let tree = object.into_tree();
                let entry = tree.find_entry("document").ok_or(Error::InvalidVersion)?;
                let mut blob = self.0.find_blob(entry.id()).map_err(git_error)?;
                Ok(std::mem::take(&mut blob.data))
            }
            _ => Err(Error::InvalidVersion),
        }
    }

    fn version_date(&self, id: ObjectId, name: &str) -> Result<Option<u64>, Error> {
        // The header distinguishes a legacy blob without loading its document payload.
        match self.0.find_header(id).map_err(git_error)?.kind() {
            Kind::Blob => Ok(None),
            Kind::Tree => {
                let tree = self.0.find_tree(id).map_err(git_error)?;
                let entry = tree.find_entry("metadata-v1").ok_or(Error::InvalidVersion)?;
                let blob = self.0.find_blob(entry.id()).map_err(git_error)?;
                let (date, stored_name) = blob.data.split_first_chunk::<8>().ok_or(Error::InvalidVersion)?;
                if stored_name != name.as_bytes() { return Err(Error::InvalidVersion); }
                Ok(Some(u64::from_le_bytes(*date)))
            }
            _ => Err(Error::InvalidVersion),
        }
    }
}

fn decode_name(encoded: &str) -> Result<String, Error> {
    if encoded.is_empty() || encoded.len() > 240 || encoded.len() % 2 != 0 {
        return Err(Error::InvalidVersion);
    }
    let decoded = encoded.as_bytes().chunks_exact(2).map(|pair| {
        let digits = std::str::from_utf8(pair).map_err(|_| Error::InvalidVersion)?;
        u8::from_str_radix(digits, 16).map_err(|_| Error::InvalidVersion)
    }).collect::<Result<Vec<_>, _>>()?;
    let name = String::from_utf8(decoded).map_err(|_| Error::InvalidVersion)?;
    if encode(&name)? != encoded { return Err(Error::InvalidVersion); }
    Ok(name)
}
