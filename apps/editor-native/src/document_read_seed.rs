use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;

use crate::{
    DocumentVersion, Jueony, Paragraph,
    document_context::{ApprovedDocumentContext, ContextError, MAX_PARAGRAPHS, MAX_READ_CHARACTERS},
    model_runtime::ChatModelSettings,
};

/// Local binding for a reviewed read-only request. It is never serialized.
#[derive(Clone, Eq, PartialEq)]
pub struct ReadSeedScope {
    pub tab: u64,
    pub version: DocumentVersion,
    pub workspace_revision: u64,
    pub chat: ChatModelSettings,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReadSeedError {
    Context(ContextError),
    ScopeChanged,
    Cancelled,
    Encoding,
}

/// One explicitly approved first page of addresses. This token has no edit or
/// network authority and does not carry body text.
pub struct ApprovedReadSeed {
    scope: ReadSeedScope,
    context: ApprovedDocumentContext,
    addresses: Vec<Paragraph>,
}

impl ApprovedReadSeed {
    /// An optional suggestion carries no authority to read or send body text.
    pub fn proposed_paragraph(&self, response: &str) -> Option<Paragraph> {
        let paragraph = crate::document_read_loop::ScopedReadWire::proposed_whole_paragraph(response.as_bytes())?;
        self.addresses.contains(&paragraph).then_some(paragraph)
    }

    pub fn after_user_approval(
        editor: &Jueony, scope: ReadSeedScope, section: usize,
    ) -> Result<Self, ReadSeedError> {
        let context = ApprovedDocumentContext::from_user_approval(editor, scope.version, Vec::new())
            .map_err(ReadSeedError::Context)?;
        context.check_current(editor).map_err(ReadSeedError::Context)?;
        let addresses = context.list(editor, section, 0).map_err(ReadSeedError::Context)?.paragraphs;
        if addresses.is_empty() {
            return Err(ReadSeedError::Context(ContextError::InvalidRange));
        }
        Ok(Self { scope, context, addresses })
    }

    /// Encode after rechecking the live UI state. The caller still needs a
    /// distinct destination approval and an actual read-only transport.
    pub fn into_seed_payload(
        &self, editor: &Jueony, current: &ReadSeedScope, cancelled: &AtomicBool,
    ) -> Result<Vec<u8>, ReadSeedError> {
        if cancelled.load(Ordering::Acquire) { return Err(ReadSeedError::Cancelled); }
        if self.scope != *current { return Err(ReadSeedError::ScopeChanged); }
        self.context.check_current(editor).map_err(ReadSeedError::Context)?;
        let bytes = self.preview_payload()?;
        if cancelled.load(Ordering::Acquire) { return Err(ReadSeedError::Cancelled); }
        Ok(bytes)
    }

    /// Read a complete paragraph from the approved first page.
    pub fn review_paragraph(
        &mut self, editor: &Jueony, current: &ReadSeedScope, paragraph: Paragraph,
    ) -> Result<String, ReadSeedError> {
        if self.scope != *current || !self.addresses.contains(&paragraph) {
            return Err(ReadSeedError::ScopeChanged);
        }
        self.context.check_current(editor).map_err(ReadSeedError::Context)?;
        let window = self.context.read(editor, paragraph, 0, MAX_READ_CHARACTERS)
            .map_err(ReadSeedError::Context)?;
        if window.next_offset.is_some() {
            return Err(ReadSeedError::Context(ContextError::BudgetExceeded));
        }
        if window.text.trim().is_empty() || window.text.contains('\0') {
            return Err(ReadSeedError::Context(ContextError::InvalidRange));
        }
        Ok(window.text.to_owned())
    }

    /// Exact local preview of the address data for the separate destination review.
    pub fn preview_payload(&self) -> Result<Vec<u8>, ReadSeedError> {
        let addresses = self.addresses.iter().map(|address| SeedAddress {
            section: address.section, paragraph: address.index,
        }).collect();
        let payload = SeedPayload {
            kind: "jueony_read_only_seed", addresses,
            max_characters: MAX_READ_CHARACTERS, max_paragraphs: MAX_PARAGRAPHS,
            proposal_instruction: "Optionally suggest one listed address as JSON only: {\"action\":\"read\",\"paragraph\":{\"section\":0,\"index\":0},\"start\":0,\"count\":4000}. Replace section and index with the listed section and paragraph.",
        };
        serde_json::to_vec(&payload).map_err(|_| ReadSeedError::Encoding)
    }
}

#[derive(Serialize)]
struct SeedAddress {
    section: usize,
    paragraph: usize,
}

#[derive(Serialize)]
struct SeedPayload {
    #[serde(rename = "type")]
    kind: &'static str,
    addresses: Vec<SeedAddress>,
    max_characters: usize,
    max_paragraphs: usize,
    proposal_instruction: &'static str,
}
