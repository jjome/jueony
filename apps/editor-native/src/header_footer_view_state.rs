use serde::{Deserialize, Serialize};

use crate::{DocumentVersion, HeaderFooterAddress, HeaderFooterKind, Jueony, TextPosition};

use super::{CellDocumentFingerprint, StoredBodySelection, ViewPreferencesError};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoryKind {
    Header,
    Footer,
}

impl From<HeaderFooterKind> for StoryKind {
    fn from(kind: HeaderFooterKind) -> Self {
        match kind {
            HeaderFooterKind::Header => Self::Header,
            HeaderFooterKind::Footer => Self::Footer,
        }
    }
}

impl From<StoryKind> for HeaderFooterKind {
    fn from(kind: StoryKind) -> Self {
        match kind {
            StoryKind::Header => Self::Header,
            StoryKind::Footer => Self::Footer,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoryPages {
    All,
    Even,
    Odd,
}

impl From<crate::HeaderFooterPages> for StoryPages {
    fn from(pages: crate::HeaderFooterPages) -> Self {
        use crate::HeaderFooterPages;
        match pages {
            HeaderFooterPages::All => Self::All,
            HeaderFooterPages::Even => Self::Even,
            HeaderFooterPages::Odd => Self::Odd,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoryOwner {
    section: u32,
    paragraph: u32,
    control: u32,
    kind: StoryKind,
    pages: StoryPages,
}

impl TryFrom<HeaderFooterAddress> for StoryOwner {
    type Error = ViewPreferencesError;

    fn try_from(owner: HeaderFooterAddress) -> Result<Self, Self::Error> {
        let narrow = |value| u32::try_from(value).map_err(|_| ViewPreferencesError::InvalidEntry);
        Ok(Self {
            section: narrow(owner.anchor.section)?,
            paragraph: narrow(owner.anchor.index)?,
            control: narrow(owner.control)?,
            kind: owner.kind.into(),
            pages: owner.pages.into(),
        })
    }
}

/// Directed selection in a supported header/footer and the original body caret.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoredHeaderFooterSelection {
    fingerprint: CellDocumentFingerprint,
    page: u32,
    owner: StoryOwner,
    anchor: u32,
    focus: u32,
    body_return: StoredBodySelection,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RestoredHeaderFooterSelection {
    pub page: u32,
    pub owner: HeaderFooterAddress,
    pub anchor: usize,
    pub focus: usize,
    pub body_return: TextPosition,
}

impl StoredHeaderFooterSelection {
    pub(super) fn scope(&self) -> [u8; 32] {
        self.fingerprint.scope
    }
    pub fn capture(
        fingerprint: CellDocumentFingerprint, editor: &Jueony, version: DocumentVersion,
        selection: RestoredHeaderFooterSelection,
    ) -> Result<Self, ViewPreferencesError> {
        let narrow = |value| u32::try_from(value).map_err(|_| ViewPreferencesError::InvalidEntry);
        let body_return = StoredBodySelection::capture(
            fingerprint.content, selection.body_return, selection.body_return,
            |paragraph| editor.paragraph(version, paragraph).ok(),
        )?;
        let saved = Self {
            fingerprint, page: selection.page, owner: selection.owner.try_into()?,
            anchor: narrow(selection.anchor)?, focus: narrow(selection.focus)?, body_return,
        };
        saved.restore(fingerprint, editor, version)?;
        Ok(saved)
    }

    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, editor: &Jueony, version: DocumentVersion,
    ) -> Result<RestoredHeaderFooterSelection, ViewPreferencesError> {
        if fingerprint != self.fingerprint {
            return Err(ViewPreferencesError::DocumentChanged);
        }
        let owner = editor.page_header_footer(version, self.page, self.owner.kind.into())
            .map_err(|_| ViewPreferencesError::InvalidEntry)?
            .ok_or(ViewPreferencesError::InvalidEntry)?;
        if StoryOwner::try_from(owner)? != self.owner {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let text = editor.header_footer_text(version, owner).map_err(|_| ViewPreferencesError::InvalidEntry)?;
        let (anchor, focus) = (self.anchor as usize, self.focus as usize);
        if !text.is_char_boundary(anchor) || !text.is_char_boundary(focus) {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let (body_return, return_focus) = self.body_return.restore(
            fingerprint.content, |paragraph| editor.paragraph(version, paragraph).ok(),
        )?;
        if body_return != return_focus {
            return Err(ViewPreferencesError::InvalidBodyPosition);
        }
        Ok(RestoredHeaderFooterSelection { page: self.page, owner, anchor, focus, body_return })
    }
}
