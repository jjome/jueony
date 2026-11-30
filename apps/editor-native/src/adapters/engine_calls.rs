//! Wrapper calls that the host, the services and app modules used to make directly.
//!
//! Each entry takes and returns Jueony values, so its caller no longer names a wrapper type.
//! Translation helpers stay private to the adapter in the parent module.

use super::*;

#[cfg(windows)]
impl RhwpWrap {
    /// A detached HWPX review copy with one blank direct story in its second section.
    /// None when the saved source lies outside the scoped writer's input contract.
    pub(crate) fn encode_blank_story_review_copy(
        source: &[u8], kind: HeaderFooterKind,
    ) -> Result<Option<Vec<u8>>, DocumentError> {
        rhwp_wrap::encode_blank_story_review_copy(source, engine_story_kind(kind))
            .map_err(|_| DocumentError::EngineFailure)
    }
}
