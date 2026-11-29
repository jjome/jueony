use ::rhwp::model::style::Numbering;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{paragraph_alignment::certified_portable_section_outline, EngineDocument};
use crate::{BodyParagraph, EditDocumentError};

const FORMAT: &str = "jueony-outline-binding";
const MAX_BYTES: usize = 32 * 1024;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct OutlineBinding {
    format: String,
    version: u8,
    source_definition_id: u16,
    level: u8,
    definition: OutlineDefinition,
    definition_sha256: String,
}

// Field order is part of the legacy compact UTF-8 JSON digest contract.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct OutlineDefinition {
    heads: [OutlineHead; 7],
    level_formats: [String; 7],
    level_start_numbers: [u32; 7],
    start_number: u16,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct OutlineHead {
    attr: u32,
    char_shape_id: u32,
    number_format: u8,
    text_distance: i16,
    width_adjust: i16,
}

impl OutlineDefinition {
    fn from_numbering(numbering: &Numbering) -> Self {
        Self {
            heads: numbering.heads.each_ref().map(|head| OutlineHead {
                attr: head.attr,
                char_shape_id: head.char_shape_id,
                number_format: head.number_format,
                text_distance: head.text_distance,
                width_adjust: head.width_adjust,
            }),
            level_formats: numbering.level_formats.clone(),
            level_start_numbers: numbering.level_start_numbers,
            start_number: numbering.start_number,
        }
    }

    fn matches(&self, numbering: &Numbering) -> bool {
        self.start_number == numbering.start_number
            && self.level_formats == numbering.level_formats
            && self.level_start_numbers == numbering.level_start_numbers
            && self.heads.iter().zip(&numbering.heads).all(|(left, right)| {
                left.attr == right.attr && left.char_shape_id == right.char_shape_id
                    && left.number_format == right.number_format && left.text_distance == right.text_distance
                    && left.width_adjust == right.width_adjust
            })
    }

    fn digest(&self) -> Result<String, EditDocumentError> {
        // JS String.length counts UTF-16 code units in the archived v1 reader.
        if self.level_formats.iter().any(|format| format.encode_utf16().count() > 500) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let bytes = serde_json::to_vec(self).map_err(|_| EditDocumentError::EditFailed)?;
        Ok(Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect())
    }
}

impl EngineDocument {
    pub(crate) fn export_body_outline_binding(&self, paragraph: BodyParagraph) -> Result<Vec<u8>, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let current = self.body_paragraph_outline(paragraph)?;
        let level = current.level.filter(|level| current.supports_level(*level)).ok_or(unsupported)?;
        let format = self.opened_format.ok_or(unsupported)?;
        let (id, numbering, _) = certified_portable_section_outline(&self.core, format)?;
        if current.definition_id != id {
            return Err(unsupported);
        }
        let definition = OutlineDefinition::from_numbering(numbering);
        let packet = OutlineBinding {
            format: FORMAT.to_owned(), version: 1, source_definition_id: id, level,
            definition_sha256: definition.digest()?, definition,
        };
        serde_json::to_vec_pretty(&packet).map_err(|_| EditDocumentError::EditFailed)
    }

    pub(crate) fn checked_body_outline_binding_level(&self, paragraph: BodyParagraph, bytes: &[u8]) -> Result<u8, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        if bytes.len() > MAX_BYTES {
            return Err(unsupported);
        }
        let packet: OutlineBinding = serde_json::from_slice(bytes).map_err(|_| unsupported)?;
        let definition = packet.definition;
        if packet.format != FORMAT || packet.version != 1 || !(1..=200).contains(&packet.source_definition_id)
            || packet.level > 6 || packet.definition_sha256 != definition.digest()?
        {
            return Err(unsupported);
        }
        let current = self.body_paragraph_outline(paragraph)?;
        let format = self.opened_format.ok_or(unsupported)?;
        let (id, numbering, _) = certified_portable_section_outline(&self.core, format)?;
        if current.definition_id != id || !current.supports_level(packet.level) || !definition.matches(numbering) {
            return Err(unsupported);
        }
        // Even an unsupported raw record with the same seven-head projection
        // makes the archive's exact resource match ambiguous.
        let numberings = &self.core.document().doc_info.numberings;
        if numberings.iter().filter(|candidate| definition.matches(candidate)).take(2).count() != 1 {
            return Err(unsupported);
        }
        Ok(packet.level)
    }
}
