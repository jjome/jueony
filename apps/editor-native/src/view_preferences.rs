use std::fmt;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::num::NonZeroU64;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf, Prefix};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;

use crate::workspaces::{CheckedDirectory, LinkedFolderError, WorkspaceId};
use crate::{Paragraph, TextPosition};

#[path = "cell_view_state.rs"]
mod cell_view_state;
#[path = "header_footer_view_state.rs"]
mod header_footer_view_state;
pub use header_footer_view_state::{RestoredHeaderFooterSelection, StoredHeaderFooterSelection};
pub use header_footer_view_state::{TwoParagraphStorySelection, TwoParagraphStorySnapshot};
pub use header_footer_view_state::{ParagraphStorySelection, ParagraphStorySnapshot, STORY_VIEW_PARAGRAPHS};
pub use crate::adapters::DocumentCellViewResolver;
pub use crate::adapters::DocumentCellViewResolver as EngineCellViewResolver;
pub(crate) use cell_view_state::validate_cell_view_location;
pub use cell_view_state::{
    CellCoordinate, CellDocumentFingerprint, CellTablePath, CellViewLocation, CellViewResolver,
    NestedTableOwner, StoredCellSelection,
};

const SCHEMA: u32 = 1;
const DOCUMENT_STATE_SCHEMA: u32 = 2;
const CELL_STATE_SCHEMA: u32 = 3;
const PICTURE_STATE_SCHEMA: u32 = 4;
const STORY_STATE_SCHEMA: u32 = 5;
const RECTANGLE_STATE_SCHEMA: u32 = 6;
const RECTANGLE_PAIR_STATE_SCHEMA: u32 = 7;
const RECTANGLE_TRIPLE_STATE_SCHEMA: u32 = 8;
const PICTURE_PAIR_STATE_SCHEMA: u32 = 9;
const EQUATION_STATE_SCHEMA: u32 = 10;
const MIXED_OBJECT_STATE_SCHEMA: u32 = 11;
const EQUATION_PAIR_STATE_SCHEMA: u32 = 12;
const DIRECT_TRIPLE_STATE_SCHEMA: u32 = 13;
const EQUATION_PICTURE_TRIPLE_STATE_SCHEMA: u32 = 14;
const FOUR_DIRECT_OBJECT_STATE_SCHEMA: u32 = 15;
const ORDERED_DIRECT_OBJECT_STATE_SCHEMA: u32 = 16;

pub fn equation_payload_fingerprint(script: &str, svg: &str) -> DocumentContentFingerprint {
    let mut digest = Sha256::new();
    digest.update((script.len() as u64).to_le_bytes());
    digest.update(script.as_bytes());
    digest.update(svg.as_bytes());
    DocumentContentFingerprint(digest.finalize().into())
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredEquationSelection {
    fingerprint: CellDocumentFingerprint,
    owner: BodyPictureAddress,
    page: u32,
    payload: DocumentContentFingerprint,
    bounds: [u64; 4],
}

impl StoredEquationSelection {
    pub fn capture(
        fingerprint: CellDocumentFingerprint, page: &crate::DocumentPage, owner: crate::BodyObjectAddress,
    ) -> Option<Self> {
        let mut matches = page.equations.iter().filter(|equation| equation.owner == owner);
        let equation = matches.next()?;
        let svg = equation.svg_content.as_ref()?;
        if matches.next().is_some() || equation.script.is_empty()
            || page.equations.iter().any(|other| other.owner != owner && other.script == equation.script)
        {
            return None;
        }
        let b = equation.bounds;
        if ![b.x, b.y, b.width, b.height].into_iter().all(f64::is_finite)
            || b.width <= 0.0 || b.height <= 0.0
        {
            return None;
        }
        Some(Self {
            fingerprint, page: page.index, payload: equation_payload_fingerprint(&equation.script, svg),
            owner: BodyPictureAddress {
                section: owner.anchor.section.try_into().ok()?,
                paragraph: owner.anchor.index.try_into().ok()?,
                control: owner.control.try_into().ok()?,
            },
            bounds: [b.x.to_bits(), b.y.to_bits(), b.width.to_bits(), b.height.to_bits()],
        })
    }

    pub fn page(self) -> u32 { self.page }

    pub fn restore(self, fingerprint: CellDocumentFingerprint, page: &crate::DocumentPage) -> Option<crate::BodyObjectAddress> {
        let owner = crate::BodyObjectAddress {
            anchor: crate::Paragraph { section: self.owner.section as usize, index: self.owner.paragraph as usize },
            control: self.owner.control as usize,
        };
        (Self::capture(fingerprint, page, owner)? == self).then_some(owner)
    }
}

/// A direct body paragraph and the index of its inline picture control.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BodyPictureAddress {
    pub section: u32,
    pub paragraph: u32,
    pub control: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredPictureSelection {
    fingerprint: CellDocumentFingerprint,
    owner: BodyPictureAddress,
    asset: DocumentContentFingerprint,
    width: u32,
    height: u32,
}

impl StoredPictureSelection {
    pub fn capture(
        fingerprint: CellDocumentFingerprint, editor: &crate::Jueony, version: crate::DocumentVersion,
        owner: BodyPictureAddress,
    ) -> Result<Self, ViewPreferencesError> {
        let address = crate::BodyObjectAddress {
            anchor: crate::Paragraph { section: owner.section as usize, index: owner.paragraph as usize },
            control: owner.control as usize,
        };
        let (asset, width, height) = editor.inline_png_view_stamp(version, address)
            .map_err(|_| ViewPreferencesError::DocumentChanged)?
            .ok_or(ViewPreferencesError::InvalidEntry)?;
        Ok(Self { fingerprint, owner, asset, width: width.0, height: height.0 })
    }

    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, editor: &crate::Jueony, version: crate::DocumentVersion,
    ) -> Result<BodyPictureAddress, ViewPreferencesError> {
        if self.fingerprint != fingerprint {
            return Err(ViewPreferencesError::DocumentChanged);
        }
        let current = Self::capture(fingerprint, editor, version, self.owner)?;
        if current != self {
            return Err(ViewPreferencesError::DocumentChanged);
        }
        Ok(self.owner)
    }
}

/// A selected direct equation and embedded inline PNG on the same page.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredMixedObjectSelection {
    equation: StoredEquationSelection,
    picture: StoredPictureSelection,
    generation: ViewSourceGeneration,
    picture_bounds: [u64; 4],
    equation_first: bool,
}

impl StoredMixedObjectSelection {
    pub fn capture(
        fingerprint: CellDocumentFingerprint, editor: &crate::Jueony, version: crate::DocumentVersion,
        page: &crate::DocumentPage, equation: crate::BodyObjectAddress, picture: crate::BodyObjectAddress,
        equation_first: bool, generation: ViewSourceGeneration,
    ) -> Option<Self> {
        if equation == picture { return None; }
        let narrow = |owner: crate::BodyObjectAddress| Some(BodyPictureAddress {
            section: owner.anchor.section.try_into().ok()?,
            paragraph: owner.anchor.index.try_into().ok()?,
            control: owner.control.try_into().ok()?,
        });
        if let [first, last] = page.pictures.as_slice() {
            let paired = StoredDirectObjectTriple::capture(fingerprint, editor, version, page, equation,
                [narrow(first.owner?)?, narrow(last.owner?)?], 2, generation)?;
            let owner = narrow(picture)?;
            let (picture, picture_bounds) = paired.pictures.order.into_iter().zip(paired.picture_bounds)
                .find(|(candidate, _)| candidate.owner == owner)?;
            return Some(Self { equation: paired.equation, picture, generation, picture_bounds, equation_first });
        }
        let [image] = page.pictures.as_slice() else { return None; };
        if !image.inline || image.owner != Some(picture) { return None; }
        let bounds = image.bounds;
        let eq = page.equations.iter().find(|item| item.owner == equation)?.bounds;
        if ![bounds.x, bounds.y, bounds.width, bounds.height].into_iter().all(f64::is_finite)
            || bounds.width <= 0.0 || bounds.height <= 0.0
            || (eq.x < bounds.x + bounds.width && bounds.x < eq.x + eq.width
                && eq.y < bounds.y + bounds.height && bounds.y < eq.y + eq.height)
        {
            return None;
        }
        let equation = StoredEquationSelection::capture(fingerprint, page, equation)?;
        let picture = StoredPictureSelection::capture(fingerprint, editor, version, narrow(picture)?).ok()?;
        Some(Self { equation, picture, equation_first, generation,
            picture_bounds: [bounds.x.to_bits(), bounds.y.to_bits(), bounds.width.to_bits(), bounds.height.to_bits()],
        })
    }

    pub fn page(self) -> u32 { self.equation.page() }

    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, editor: &crate::Jueony, version: crate::DocumentVersion,
        page: &crate::DocumentPage, generation: ViewSourceGeneration,
    ) -> Option<(crate::BodyObjectAddress, crate::BodyObjectAddress, bool)> {
        if generation != self.generation { return None; }
        let equation = self.equation.restore(fingerprint, page)?;
        let picture = self.picture.restore(fingerprint, editor, version).ok()?;
        let picture = crate::BodyObjectAddress {
            anchor: crate::Paragraph { section: picture.section as usize, index: picture.paragraph as usize },
            control: picture.control as usize,
        };
        (Self::capture(fingerprint, editor, version, page, equation, picture, self.equation_first, generation)? == self)
            .then_some((equation, picture, self.equation_first))
    }

    fn is_valid(self) -> bool {
        self.picture.fingerprint == self.equation.fingerprint && self.picture.owner != self.equation.owner
    }
}

/// Two direct equations in click order. The last owner is active.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredEquationPair {
    order: [StoredEquationSelection; 2],
    generation: ViewSourceGeneration,
}

// v12 can remain the two-object selection on a v14-capable page.
#[doc(hidden)]
pub fn equation_pair_companion(page: &crate::DocumentPage) -> Option<Option<&crate::PagePicture>> {
    let [first, last] = page.equations.as_slice() else { return None; };
    let picture = match page.pictures.as_slice() {
        [] => return Some(None),
        [picture] if picture.inline && !picture.png.is_empty() => picture,
        _ => return None,
    };
    let owner = picture.owner?;
    let [a, b, c] = [first.bounds, last.bounds, picture.bounds];
    let valid = |r: crate::PageRect| [r.x, r.y, r.width, r.height].into_iter().all(f64::is_finite)
        && r.width > 0.0 && r.height > 0.0;
    let overlaps = |r: crate::PageRect, s: crate::PageRect|
        r.x < s.x + s.width && s.x < r.x + r.width && r.y < s.y + s.height && s.y < r.y + r.height;
    (owner != first.owner && owner != last.owner && [a, b, c].into_iter().all(valid)
        && !overlaps(a, c) && !overlaps(b, c)).then_some(Some(picture))
}

impl StoredEquationPair {
    pub fn capture(
        fingerprint: CellDocumentFingerprint, page: &crate::DocumentPage,
        owners: [crate::BodyObjectAddress; 2], generation: ViewSourceGeneration,
    ) -> Option<Self> {
        equation_pair_companion(page)?;
        let [first, last] = owners;
        let saved = Self {
            order: [StoredEquationSelection::capture(fingerprint, page, first)?,
                StoredEquationSelection::capture(fingerprint, page, last)?],
            generation,
        };
        saved.is_valid().then_some(saved)
    }

    pub fn page(self) -> u32 { self.order[0].page }

    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, page: &crate::DocumentPage,
        generation: ViewSourceGeneration,
    ) -> Option<[crate::BodyObjectAddress; 2]> {
        if generation != self.generation { return None; }
        let [first, last] = self.order;
        let owners = [first.restore(fingerprint, page)?, last.restore(fingerprint, page)?];
        (Self::capture(fingerprint, page, owners, generation)? == self).then_some(owners)
    }

    fn is_valid(self) -> bool {
        let [first, last] = self.order;
        let [x, y, w, h] = first.bounds.map(f64::from_bits);
        let [a, b, c, d] = last.bounds.map(f64::from_bits);
        first.fingerprint == last.fingerprint && first.page == last.page
            && first.owner != last.owner && first.payload != last.payload
            && [x, y, w, h, a, b, c, d].into_iter().all(f64::is_finite)
            && w > 0.0 && h > 0.0 && c > 0.0 && d > 0.0
            && !(x < a + c && a < x + w && y < b + d && b < y + h)
    }
}

/// One direct equation and two ordered inline pictures. The last object is active.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredDirectObjectTriple {
    equation: StoredEquationSelection,
    pictures: StoredPicturePair,
    picture_bounds: [[u64; 4]; 2],
    equation_at: u8,
    generation: ViewSourceGeneration,
}

impl StoredDirectObjectTriple {
    pub fn page(self) -> u32 { self.equation.page }

    pub fn capture(
        fingerprint: CellDocumentFingerprint, editor: &crate::Jueony, version: crate::DocumentVersion,
        page: &crate::DocumentPage, equation: crate::BodyObjectAddress, pictures: [BodyPictureAddress; 2],
        equation_at: u8, generation: ViewSourceGeneration,
    ) -> Option<Self> {
        let [_] = page.equations.as_slice() else { return None; };
        let [a, b] = page.pictures.as_slice() else { return None; };
        if a.png == b.png { return None; }
        let picture_bounds = pictures.map(|address| {
            let owner = crate::BodyObjectAddress {
                anchor: crate::Paragraph { section: address.section as usize, index: address.paragraph as usize },
                control: address.control as usize,
            };
            let item = page.pictures.iter().find(|item| item.inline && item.owner == Some(owner))?;
            let r = item.bounds;
            Some([r.x, r.y, r.width, r.height].map(f64::to_bits))
        });
        let [a, b] = picture_bounds;
        let saved = Self {
            equation: StoredEquationSelection::capture(fingerprint, page, equation)?,
            pictures: StoredPicturePair::capture(fingerprint, editor, version, page.index, pictures).ok()?,
            picture_bounds: [a?, b?], equation_at, generation,
        };
        saved.is_valid().then_some(saved)
    }

    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, editor: &crate::Jueony, version: crate::DocumentVersion,
        page: &crate::DocumentPage, generation: ViewSourceGeneration,
    ) -> Option<(crate::BodyObjectAddress, [BodyPictureAddress; 2], u8)> {
        if generation != self.generation || !self.is_valid() { return None; }
        let equation = self.equation.restore(fingerprint, page)?;
        let pictures = self.pictures.order.map(|picture| picture.owner);
        (Self::capture(fingerprint, editor, version, page, equation, pictures, self.equation_at, generation)? == self)
            .then_some((equation, pictures, self.equation_at))
    }

    fn is_valid(self) -> bool {
        let [a, b] = self.pictures.order;
        let [ea, pa, pb] = [self.equation.bounds, self.picture_bounds[0], self.picture_bounds[1]]
            .map(|bounds| bounds.map(f64::from_bits));
        let overlaps = |[x, y, w, h]: [f64; 4], [a, b, c, d]: [f64; 4]| {
            x < a + c && a < x + w && y < b + d && b < y + h
        };
        self.equation_at < 3 && self.pictures.is_valid() && self.pictures.page == self.equation.page
            && a.fingerprint == self.equation.fingerprint && a.asset != b.asset
            && self.equation.owner != a.owner && self.equation.owner != b.owner
            && [ea, pa, pb].iter().all(|r| r.iter().all(|v| v.is_finite()) && r[2] > 0.0 && r[3] > 0.0)
            && !overlaps(ea, pa) && !overlaps(ea, pb) && !overlaps(pa, pb)
    }
}

/// Two ordered direct equations and one inline PNG, with the PNG's click index.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredEquationPictureTriple {
    equations: [StoredEquationSelection; 2],
    picture: StoredPictureSelection,
    picture_bounds: [u64; 4],
    picture_at: u8,
    generation: ViewSourceGeneration,
}

impl StoredEquationPictureTriple {
    pub fn capture(
        fingerprint: CellDocumentFingerprint, editor: &crate::Jueony, version: crate::DocumentVersion,
        page: &crate::DocumentPage, equations: [crate::BodyObjectAddress; 2], picture: BodyPictureAddress,
        picture_at: u8, generation: ViewSourceGeneration,
    ) -> Option<Self> {
        let [_, _] = page.equations.as_slice() else { return None; };
        let [item] = page.pictures.as_slice() else { return None; };
        let owner = crate::BodyObjectAddress {
            anchor: crate::Paragraph { section: picture.section as usize, index: picture.paragraph as usize },
            control: picture.control as usize,
        };
        if !item.inline || item.owner != Some(owner) { return None; }
        let r = item.bounds;
        let [a, b] = equations;
        let saved = Self {
            equations: [StoredEquationSelection::capture(fingerprint, page, a)?,
                StoredEquationSelection::capture(fingerprint, page, b)?],
            picture: StoredPictureSelection::capture(fingerprint, editor, version, picture).ok()?,
            picture_bounds: [r.x, r.y, r.width, r.height].map(f64::to_bits),
            picture_at,
            generation,
        };
        saved.is_valid().then_some(saved)
    }

    pub fn page(self) -> u32 { self.equations[0].page }

    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, editor: &crate::Jueony, version: crate::DocumentVersion,
        page: &crate::DocumentPage, generation: ViewSourceGeneration,
    ) -> Option<([crate::BodyObjectAddress; 2], BodyPictureAddress, u8)> {
        if generation != self.generation || !self.is_valid() { return None; }
        let [a, b] = self.equations;
        let equations = [a.restore(fingerprint, page)?, b.restore(fingerprint, page)?];
        let picture = self.picture.owner;
        (Self::capture(fingerprint, editor, version, page, equations, picture, self.picture_at, generation)? == self)
            .then_some((equations, picture, self.picture_at))
    }

    fn is_valid(self) -> bool {
        let equation_pair = StoredEquationPair { order: self.equations, generation: self.generation };
        let [x, y, w, h] = self.picture_bounds.map(f64::from_bits);
        self.picture_at < 3 && equation_pair.is_valid()
            && self.picture.fingerprint == self.equations[0].fingerprint
            && [x, y, w, h].into_iter().all(f64::is_finite) && w > 0.0 && h > 0.0
            && self.equations.into_iter().all(|equation| {
                let [a, b, c, d] = equation.bounds.map(f64::from_bits);
                equation.owner != self.picture.owner && !(x < a + c && a < x + w && y < b + d && b < y + h)
            })
    }
}

/// Two PNGs and two equations, with each pair in click order and explicit equation positions.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredFourDirectObjects {
    ordered_pictures: [StoredPictureSelection; 2],
    ordered_equations: [StoredEquationSelection; 2],
    picture_bounds: [[u64; 4]; 2],
    #[serde(default = "png_first_equation_positions", skip_serializing_if = "is_png_first_equation_positions")]
    equation_positions: [u8; 2],
    generation: ViewSourceGeneration,
}

fn png_first_equation_positions() -> [u8; 2] { [2, 3] }

fn is_png_first_equation_positions(positions: &[u8; 2]) -> bool {
    *positions == png_first_equation_positions()
}

impl StoredFourDirectObjects {
    pub fn capture(
        fingerprint: CellDocumentFingerprint, editor: &crate::Jueony, version: crate::DocumentVersion,
        page: &crate::DocumentPage, pictures: [BodyPictureAddress; 2],
        equations: [crate::BodyObjectAddress; 2], equation_positions: [u8; 2], generation: ViewSourceGeneration,
    ) -> Option<Self> {
        if page.pictures.len() != 2 || page.equations.len() != 2 { return None; }
        let capture_picture = |owner: BodyPictureAddress| {
            let address = crate::BodyObjectAddress {
                anchor: crate::Paragraph { section: owner.section as usize, index: owner.paragraph as usize },
                control: owner.control as usize,
            };
            let mut candidates = page.pictures.iter().filter(|item| item.owner == Some(address));
            let picture = candidates.next()?;
            if !picture.inline || picture.png.is_empty() || candidates.next().is_some() { return None; }
            let r = picture.bounds;
            Some((StoredPictureSelection::capture(fingerprint, editor, version, owner).ok()?,
                [r.x, r.y, r.width, r.height].map(f64::to_bits)))
        };
        let (first, first_bounds) = capture_picture(pictures[0])?;
        let (second, second_bounds) = capture_picture(pictures[1])?;
        let saved = Self {
            ordered_pictures: [first, second],
            ordered_equations: [
                StoredEquationSelection::capture(fingerprint, page, equations[0])?,
                StoredEquationSelection::capture(fingerprint, page, equations[1])?,
            ],
            picture_bounds: [first_bounds, second_bounds],
            equation_positions,
            generation,
        };
        saved.is_valid().then_some(saved)
    }

    fn page(self) -> u32 { self.ordered_equations[0].page }

    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, editor: &crate::Jueony, version: crate::DocumentVersion,
        page: &crate::DocumentPage, generation: ViewSourceGeneration,
    ) -> Option<([BodyPictureAddress; 2], [crate::BodyObjectAddress; 2], [u8; 2])> {
        if generation != self.generation || !self.is_valid() { return None; }
        let [first, second] = self.ordered_equations;
        let equations = [first.restore(fingerprint, page)?, second.restore(fingerprint, page)?];
        let pictures = self.ordered_pictures.map(|item| item.owner);
        (Self::capture(fingerprint, editor, version, page, pictures, equations, self.equation_positions, generation)? == self)
            .then_some((pictures, equations, self.equation_positions))
    }

    fn is_valid(self) -> bool {
        let [a, b] = self.ordered_equations;
        let [c, d] = self.ordered_pictures;
        let [first, second] = self.equation_positions;
        if !(StoredEquationPair { order: [a, b], generation: self.generation }).is_valid()
            || first >= second || second >= 4
            || c.fingerprint != a.fingerprint || d.fingerprint != a.fingerprint || c.asset == d.asset
        {
            return false;
        }
        let owners = [a.owner, b.owner, c.owner, d.owner];
        let bounds = [a.bounds, b.bounds, self.picture_bounds[0], self.picture_bounds[1]].map(|rect| rect.map(f64::from_bits));
        bounds.iter().enumerate().all(|(index, &[x, y, w, h])| {
            [x, y, w, h].into_iter().all(f64::is_finite) && w > 0.0 && h > 0.0
                && !owners[..index].contains(&owners[index])
                && !bounds[..index].iter().any(|&[l, t, width, height]| {
                    x < l + width && l < x + w && y < t + height && t < y + h
                })
        })
    }
}

#[derive(Clone, Copy)]
pub enum OrderedDirectObjectAddress {
    Equation(crate::BodyObjectAddress),
    InlinePicture(BodyPictureAddress),
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum StoredOrderedDirectMember {
    Equation(StoredEquationSelection),
    InlinePicture { picture: StoredPictureSelection, bounds: [u64; 4] },
}

impl StoredOrderedDirectMember {
    fn owner(self) -> BodyPictureAddress {
        match self { Self::Equation(item) => item.owner, Self::InlinePicture { picture, .. } => picture.owner }
    }

    fn bounds(self) -> [f64; 4] {
        match self { Self::Equation(item) => item.bounds, Self::InlinePicture { bounds, .. } => bounds }.map(f64::from_bits)
    }
}

/// Click order on a single page. The final member is active.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredOrderedDirectObjects {
    ordered_members: Vec<StoredOrderedDirectMember>,
    page: u32,
    fingerprint: CellDocumentFingerprint,
    generation: ViewSourceGeneration,
}

impl StoredOrderedDirectObjects {
    pub fn capture(
        fingerprint: CellDocumentFingerprint, editor: &crate::Jueony, version: crate::DocumentVersion,
        page: &crate::DocumentPage, order: &[OrderedDirectObjectAddress], generation: ViewSourceGeneration,
    ) -> Option<Self> {
        let roster = (page.equations.len(), page.pictures.len());
        let count = roster.0.checked_add(roster.1)?;
        if !(2..=32).contains(&count) || !(2..=count).contains(&order.len())
            || (roster == (2, 2) && order.len() != count)
        {
            return None;
        }
        let ordered_members = order.iter().map(|address| match *address {
            OrderedDirectObjectAddress::Equation(owner) => StoredEquationSelection::capture(fingerprint, page, owner)
                .map(StoredOrderedDirectMember::Equation),
            OrderedDirectObjectAddress::InlinePicture(owner) => {
                let address = crate::BodyObjectAddress {
                    anchor: crate::Paragraph { section: owner.section as usize, index: owner.paragraph as usize },
                    control: owner.control as usize,
                };
                let mut candidates = page.pictures.iter().filter(|item| item.owner == Some(address));
                let item = candidates.next()?;
                if !item.inline || item.png.is_empty() || candidates.next().is_some() { return None; }
                let r = item.bounds;
                Some(StoredOrderedDirectMember::InlinePicture {
                    picture: StoredPictureSelection::capture(fingerprint, editor, version, owner).ok()?,
                    bounds: [r.x, r.y, r.width, r.height].map(f64::to_bits),
                })
            }
        }).collect::<Option<Vec<_>>>()?;
        let saved = Self { ordered_members, page: page.index, fingerprint, generation };
        saved.is_valid().then_some(saved)
    }

    pub fn restore(
        &self, fingerprint: CellDocumentFingerprint, editor: &crate::Jueony, version: crate::DocumentVersion,
        page: &crate::DocumentPage, generation: ViewSourceGeneration,
    ) -> Option<Vec<OrderedDirectObjectAddress>> {
        if generation != self.generation || fingerprint != self.fingerprint || page.index != self.page || !self.is_valid() {
            return None;
        }
        let order = self.ordered_members.iter().map(|member| match *member {
            StoredOrderedDirectMember::Equation(item) => item.restore(fingerprint, page).map(OrderedDirectObjectAddress::Equation),
            StoredOrderedDirectMember::InlinePicture { picture, .. } => Some(OrderedDirectObjectAddress::InlinePicture(picture.owner)),
        }).collect::<Option<Vec<_>>>()?;
        (Self::capture(fingerprint, editor, version, page, &order, generation)? == *self).then_some(order)
    }

    fn is_valid(&self) -> bool {
        (2..=32).contains(&self.ordered_members.len())
            && self.ordered_members.iter().copied().enumerate().all(|(index, item)| {
                let scope_matches = match item {
                    StoredOrderedDirectMember::Equation(equation) => equation.fingerprint == self.fingerprint && equation.page == self.page,
                    StoredOrderedDirectMember::InlinePicture { picture, .. } => picture.fingerprint == self.fingerprint,
                };
                let [x, y, w, h] = item.bounds();
                scope_matches && [x, y, w, h, x + w, y + h].into_iter().all(f64::is_finite) && w > 0.0 && h > 0.0
                    && self.ordered_members[..index].iter().copied().all(|prior| {
                        let [l, t, width, height] = prior.bounds();
                        let repeated_payload = match (item, prior) {
                            (StoredOrderedDirectMember::Equation(a), StoredOrderedDirectMember::Equation(b)) => a.payload == b.payload,
                            (StoredOrderedDirectMember::InlinePicture { picture: a, .. },
                                StoredOrderedDirectMember::InlinePicture { picture: b, .. }) => a.asset == b.asset,
                            _ => false,
                        };
                        item.owner() != prior.owner() && !repeated_payload
                            && !(x < l + width && l < x + w && y < t + height && t < y + h)
                    })
            })
    }
}

/// Bounded direct-object rosters supported by the document view.
#[derive(Clone)]
pub enum StoredDirectObjectView {
    TwoPictures(StoredDirectObjectTriple),
    TwoEquations(StoredEquationPictureTriple),
    Four(StoredFourDirectObjects),
    Ordered(StoredOrderedDirectObjects),
}

impl StoredDirectObjectView {
    pub fn page(&self) -> u32 {
        match self {
            Self::TwoPictures(view) => view.page(),
            Self::TwoEquations(view) => view.page(),
            Self::Four(view) => view.page(),
            Self::Ordered(view) => view.page,
        }
    }
}

// Each variant retains its own JSON shape.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(untagged)]
enum StoredEquationView {
    Single(StoredEquationSelection),
    Mixed(StoredMixedObjectSelection),
    Pair(StoredEquationPair),
    DirectTriple(StoredDirectObjectTriple),
    EquationPictureTriple(StoredEquationPictureTriple),
    Four(StoredFourDirectObjects),
    Ordered(StoredOrderedDirectObjects),
}

impl StoredEquationView {
    fn scope(&self) -> [u8; 32] {
        match self {
            Self::Single(equation) => equation.fingerprint.scope,
            Self::Mixed(selection) => selection.equation.fingerprint.scope,
            Self::Pair(selection) => selection.order[0].fingerprint.scope,
            Self::DirectTriple(selection) => selection.equation.fingerprint.scope,
            Self::EquationPictureTriple(selection) => selection.equations[0].fingerprint.scope,
            Self::Four(selection) => selection.ordered_equations[0].fingerprint.scope,
            Self::Ordered(selection) => selection.fingerprint.scope,
        }
    }
}

/// Two direct inline PNG owners from the same page in click order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredPicturePair {
    page: u32,
    order: [StoredPictureSelection; 2],
}

impl StoredPicturePair {
    pub fn page(self) -> u32 { self.page }

    /// Supply two eligible owners from the current projection of this page.
    pub fn capture(
        fingerprint: CellDocumentFingerprint, editor: &crate::Jueony, version: crate::DocumentVersion,
        page: u32, owners: [BodyPictureAddress; 2],
    ) -> Result<Self, ViewPreferencesError> {
        if owners[0] == owners[1] {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let [first, last] = owners;
        Ok(Self { page, order: [
            StoredPictureSelection::capture(fingerprint, editor, version, first)?,
            StoredPictureSelection::capture(fingerprint, editor, version, last)?,
        ] })
    }

    fn is_valid(self) -> bool {
        self.order[0].owner != self.order[1].owner && self.order[0].fingerprint == self.order[1].fingerprint
    }

    /// Resolve both stamps against the eligible current pair. The last address is active.
    pub fn restore(
        self, fingerprint: CellDocumentFingerprint, editor: &crate::Jueony, version: crate::DocumentVersion,
        page: u32, owners: [BodyPictureAddress; 2],
    ) -> Result<[BodyPictureAddress; 2], ViewPreferencesError> {
        let order = self.order.map(|selection| selection.owner);
        if !self.is_valid() || self.page != page
            || (order != owners && [order[1], order[0]] != owners)
        {
            return Err(ViewPreferencesError::DocumentChanged);
        }
        let [first, last] = self.order;
        Ok([first.restore(fingerprint, editor, version)?, last.restore(fingerprint, editor, version)?])
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(untagged)]
enum StoredPictureView {
    Single(StoredPictureSelection),
    Pair(StoredPicturePair),
}

impl StoredPictureView {
    fn scope(self) -> [u8; 32] {
        match self {
            Self::Single(selection) => selection.fingerprint.scope,
            Self::Pair(selection) => selection.order[0].fingerprint.scope,
        }
    }
}
const SNAPSHOT_FILE: &str = "view-preferences.json";
const LOCK_FILE: &str = "view-preferences.lock";
const MAX_BYTES: u64 = 512;
const MAX_DOCUMENT_BYTES: u64 = 768;
const MAX_CELL_DOCUMENT_BYTES: u64 = 2048;
const MAX_FOUR_OBJECT_DOCUMENT_BYTES: u64 = 3072;
const MAX_ORDERED_OBJECT_DOCUMENT_BYTES: u64 = 24 * 1024;
const REPARSE_POINT: u32 = 0x0400;
const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const BACKUP_SEMANTICS: u32 = 0x0200_0000;
const SHARE_READ: u32 = 1;
const SHARE_WRITE: u32 = 2;
const SHARE_DELETE: u32 = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "u16")]
pub struct ZoomPercent(u16);

impl ZoomPercent {
    pub const fn new(percent: u16) -> Option<Self> {
        if percent >= 15 && percent <= 300 { Some(Self(percent)) } else { None }
    }

    pub const fn get(self) -> u16 {
        self.0
    }
}

impl TryFrom<u16> for ZoomPercent {
    type Error = &'static str;

    fn try_from(percent: u16) -> Result<Self, Self::Error> {
        Self::new(percent).ok_or("zoom percent must be between 15 and 300")
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(from = "StoredView", into = "StoredView")]
pub enum ViewPreferences {
    FitPage,
    FitWidth,
    ActualSize,
    Percent(ZoomPercent),
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
enum StoredView {
    FitPage {},
    FitWidth {},
    ActualSize {},
    Percent { percent: ZoomPercent },
}

impl From<StoredView> for ViewPreferences {
    fn from(view: StoredView) -> Self {
        match view {
            StoredView::FitPage {} => Self::FitPage,
            StoredView::FitWidth {} => Self::FitWidth,
            StoredView::ActualSize {} => Self::ActualSize,
            StoredView::Percent { percent } => Self::Percent(percent),
        }
    }
}

impl From<ViewPreferences> for StoredView {
    fn from(view: ViewPreferences) -> Self {
        match view {
            ViewPreferences::FitPage => Self::FitPage {},
            ViewPreferences::FitWidth => Self::FitWidth {},
            ViewPreferences::ActualSize => Self::ActualSize {},
            ViewPreferences::Percent(percent) => Self::Percent { percent },
        }
    }
}

/// Absolute viewport offsets in device-independent pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "[f32; 2]", into = "[f32; 2]")]
pub struct DocumentScroll([f32; 2]);

impl DocumentScroll {
    pub fn new(x: f32, y: f32) -> Result<Self, ViewPreferencesError> {
        Self::try_from([x, y]).map_err(|_| ViewPreferencesError::InvalidScroll)
    }

    /// Call after layout, passing the maximum offsets for the current viewport.
    pub fn clamped(self, maximum: Self) -> (f32, f32) {
        (self.0[0].min(maximum.0[0]), self.0[1].min(maximum.0[1]))
    }
}

impl TryFrom<[f32; 2]> for DocumentScroll {
    type Error = &'static str;

    fn try_from(offsets: [f32; 2]) -> Result<Self, Self::Error> {
        if offsets.iter().all(|offset| offset.is_finite() && *offset >= 0.0) {
            Ok(Self(offsets))
        } else {
            Err("invalid scroll offsets")
        }
    }
}

impl From<DocumentScroll> for [f32; 2] {
    fn from(scroll: DocumentScroll) -> Self {
        scroll.0
    }
}

/// Exact bytes of the clean document or recovery checkpoint used to obtain the positions.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct DocumentContentFingerprint([u8; 32]);

/// Opaque digest of the verified file ID and exact file bytes.
/// Keep it in scoped records that require physical source continuity.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ViewSourceGeneration(pub(crate) [u8; 32]);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerifiedViewSource {
    pub path: PathBuf,
    pub content: DocumentContentFingerprint,
    pub generation: ViewSourceGeneration,
}

impl DocumentContentFingerprint {
    /// Fingerprint supplied as the SHA-256 digest of the exact document bytes.
    pub fn from_sha256(digest: [u8; 32]) -> Self {
        Self(digest)
    }

    pub fn of(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredBodyPosition {
    section: u32,
    paragraph: u32,
    byte: u32,
    paragraph_bytes: u32,
}

impl StoredBodyPosition {
    fn capture(position: TextPosition, text: Option<&str>) -> Result<Self, ViewPreferencesError> {
        let text = text.filter(|text| text.is_char_boundary(position.byte))
            .ok_or(ViewPreferencesError::InvalidBodyPosition)?;
        let narrow = |value| u32::try_from(value).map_err(|_| ViewPreferencesError::InvalidBodyPosition);
        Ok(Self {
            section: narrow(position.paragraph.section)?,
            paragraph: narrow(position.paragraph.index)?,
            byte: narrow(position.byte)?,
            paragraph_bytes: narrow(text.len())?,
        })
    }

    fn position(self) -> TextPosition {
        TextPosition {
            paragraph: Paragraph { section: self.section as usize, index: self.paragraph as usize },
            byte: self.byte as usize,
        }
    }
}

/// A caret or directed body selection. Offsets always refer to complete UTF-8 paragraph text.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoredBodySelection {
    fingerprint: DocumentContentFingerprint,
    anchor: StoredBodyPosition,
    focus: StoredBodyPosition,
}

impl StoredBodySelection {
    pub fn capture<'a>(
        fingerprint: DocumentContentFingerprint,
        anchor: TextPosition,
        focus: TextPosition,
        mut paragraph_text: impl FnMut(Paragraph) -> Option<&'a str>,
    ) -> Result<Self, ViewPreferencesError> {
        Ok(Self {
            fingerprint,
            anchor: StoredBodyPosition::capture(anchor, paragraph_text(anchor.paragraph))?,
            focus: StoredBodyPosition::capture(focus, paragraph_text(focus.paragraph))?,
        })
    }

    /// Returns anchor first and focus second, including for reversed selections and carets.
    pub fn restore<'a>(
        self,
        current: DocumentContentFingerprint,
        mut paragraph_text: impl FnMut(Paragraph) -> Option<&'a str>,
    ) -> Result<(TextPosition, TextPosition), ViewPreferencesError> {
        if self.fingerprint != current {
            return Err(ViewPreferencesError::DocumentChanged);
        }
        let anchor = self.anchor.position();
        let focus = self.focus.position();
        for (endpoint, stored) in [(anchor, self.anchor), (focus, self.focus)] {
            if !paragraph_text(endpoint.paragraph).is_some_and(|text| {
                text.len() == stored.paragraph_bytes as usize && text.is_char_boundary(endpoint.byte)
            }) {
                return Err(ViewPreferencesError::InvalidBodyPosition);
            }
        }
        Ok((anchor, focus))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentViewState {
    pub view: ViewPreferences,
    pub scroll: Option<DocumentScroll>,
    pub selection: Option<StoredBodySelection>,
}

#[derive(Clone)]
pub struct VersionedViewPreferences {
    target: PathBuf,
    current: Option<Snapshot>,
    bytes: Option<Vec<u8>>,
}

impl VersionedViewPreferences {
    pub fn value(&self) -> Option<ViewPreferences> {
        self.document_state().map(|snapshot| snapshot.view)
    }

    pub fn document_state(&self) -> Option<DocumentViewState> {
        self.current.as_ref().map(|snapshot| snapshot.state)
    }

    pub fn cell_selection(&self) -> Option<&StoredCellSelection> {
        self.current.as_ref()?.cell_selection.as_ref()
    }

    pub fn story_selection(&self) -> Option<StoredHeaderFooterSelection> {
        self.current.as_ref()?.story_selection
    }

    pub fn rectangle_selection(&self) -> Option<rectangle_view::StoredRectangleSelection> {
        match self.current.as_ref()?.rectangle_selection? {
            rectangle_view::StoredRectangleView::Single(selection) => Some(selection),
            _ => None,
        }
    }

    pub fn rectangle_pair(&self) -> Option<rectangle_view::StoredRectanglePair> {
        match self.current.as_ref()?.rectangle_selection? {
            rectangle_view::StoredRectangleView::Pair(selection) => Some(selection),
            _ => None,
        }
    }

    pub fn rectangle_triple(&self) -> Option<rectangle_view::StoredRectangleTriple> {
        match self.current.as_ref()?.rectangle_selection? {
            rectangle_view::StoredRectangleView::Triple(selection) => Some(selection),
            _ => None,
        }
    }

    pub fn picture_selection(&self) -> Option<StoredPictureSelection> {
        match self.current.as_ref()?.picture_selection? {
            StoredPictureView::Single(selection) => Some(selection),
            StoredPictureView::Pair(_) => None,
        }
    }

    pub fn picture_pair(&self) -> Option<StoredPicturePair> {
        match self.current.as_ref()?.picture_selection? {
            StoredPictureView::Pair(selection) => Some(selection),
            StoredPictureView::Single(_) => None,
        }
    }

    pub fn equation_selection(&self) -> Option<StoredEquationSelection> {
        let StoredEquationView::Single(selection) = self.current.as_ref()?.equation_selection.as_ref()? else { return None; };
        Some(*selection)
    }

    pub fn mixed_object_selection(&self) -> Option<StoredMixedObjectSelection> {
        let StoredEquationView::Mixed(selection) = self.current.as_ref()?.equation_selection.as_ref()? else { return None; };
        Some(*selection)
    }

    pub fn equation_pair(&self) -> Option<StoredEquationPair> {
        let StoredEquationView::Pair(selection) = self.current.as_ref()?.equation_selection.as_ref()? else { return None; };
        Some(*selection)
    }

    pub fn direct_object_triple(&self) -> Option<StoredDirectObjectTriple> {
        let StoredEquationView::DirectTriple(selection) = self.current.as_ref()?.equation_selection.as_ref()? else { return None; };
        Some(*selection)
    }

    pub fn direct_object_view(&self) -> Option<StoredDirectObjectView> {
        match self.current.as_ref()?.equation_selection.as_ref()? {
            StoredEquationView::DirectTriple(selection) => Some(StoredDirectObjectView::TwoPictures(*selection)),
            StoredEquationView::EquationPictureTriple(selection) => Some(StoredDirectObjectView::TwoEquations(*selection)),
            StoredEquationView::Four(selection) => Some(StoredDirectObjectView::Four(*selection)),
            StoredEquationView::Ordered(selection) => Some(StoredDirectObjectView::Ordered(selection.clone())),
            _ => None,
        }
    }
}

impl fmt::Debug for VersionedViewPreferences {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.debug_struct("VersionedViewPreferences").field("value", &self.value()).finish_non_exhaustive()
    }
}

#[derive(Debug)]
pub enum ViewPreferencesError {
    InvalidDirectory,
    InvalidEntry,
    InvalidScroll,
    InvalidBodyPosition,
    InvalidCellPath,
    DocumentChanged,
    UnsupportedSchema(u32),
    CorruptSnapshot,
    TooLarge,
    GenerationExhausted,
    Busy,
    Conflict,
    Publish(io::Error),
    Io(io::Error),
}

impl fmt::Display for ViewPreferencesError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        use ViewPreferencesError::*;
        output.write_str(match self {
            InvalidDirectory | InvalidEntry => "보기 설정을 저장할 로컬 폴더나 파일을 확인하세요.",
            InvalidScroll => "문서 스크롤 위치가 올바르지 않습니다.",
            InvalidBodyPosition => "본문 커서 또는 선택 위치를 확인할 수 없습니다.",
            InvalidCellPath => "표 셀의 소유 경로나 선택 위치를 확인할 수 없습니다.",
            DocumentChanged => "문서가 변경되어 저장한 본문 선택을 복원할 수 없습니다.",
            UnsupportedSchema(_) => "이 버전의 보기 설정 파일을 열 수 없습니다.",
            CorruptSnapshot | TooLarge => "보기 설정 파일을 읽을 수 없습니다.",
            GenerationExhausted => "보기 설정의 저장 한도에 도달했습니다.",
            Busy => "다른 창에서 보기 설정을 사용하고 있습니다.",
            Conflict => "다른 창의 보기 설정이 변경되었습니다.",
            Publish(_) => "보기 설정 파일을 게시할 수 없습니다.",
            Io(_) => "보기 설정을 읽거나 저장할 수 없습니다.",
        })
    }
}

impl std::error::Error for ViewPreferencesError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Publish(error) | Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for ViewPreferencesError {
    fn from(error: io::Error) -> Self {
        // ERROR_SHARING_VIOLATION and ERROR_LOCK_VIOLATION.
        match error.raw_os_error() {
            Some(32 | 33) => Self::Busy,
            _ => Self::Io(error),
        }
    }
}

#[derive(Deserialize)]
struct SnapshotHeader {
    schema: u32,
}

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct ZoomSnapshot {
    schema: u32,
    generation: NonZeroU64,
    view: ViewPreferences,
}

#[derive(Clone, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    schema: u32,
    generation: NonZeroU64,
    state: DocumentViewState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cell_selection: Option<StoredCellSelection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    picture_selection: Option<StoredPictureView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    story_selection: Option<StoredHeaderFooterSelection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rectangle_selection: Option<rectangle_view::StoredRectangleView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    equation_selection: Option<StoredEquationView>,
}

pub struct ViewPreferencesStore {
    directory: PathBuf,
    target: PathBuf,
    lock: PathBuf,
    document: bool,
}

const BACKUP_KIND: &str = "jueony-startup-view";
const NEW_DOCUMENT_DEFAULTS: &str = "new-document-defaults.json";
const DEFAULTS_BACKUP_KIND: &str = "jueony-new-document-defaults";
pub const NEW_DOCUMENT_DEFAULTS_BACKUP_LIMIT: u64 = 8 * 1024;

const CHAT_PANE_VIEW: &str = "chat-pane-view-v1.txt";

const CHAT_PANE_WIDTH: &str = "chat-pane-width-v1.txt";

#[derive(Default)]
pub struct ChatPaneWidthSnapshot(Option<Vec<u8>>);

impl ViewPreferencesStore {
    pub fn load_chat_pane_width_snapshot(&self) -> Result<ChatPaneWidthSnapshot, ViewPreferencesError> {
        if self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let bytes = snapshot_bytes(&self.directory.join(CHAT_PANE_WIDTH), MAX_BYTES)?;
        if bytes.as_deref().is_some_and(|bytes| {
            std::str::from_utf8(bytes).ok().and_then(|value| value.trim().parse::<i32>().ok()).is_none()
        }) {
            return Err(ViewPreferencesError::CorruptSnapshot);
        }
        Ok(ChatPaneWidthSnapshot(bytes))
    }

    pub fn save_chat_pane_width(
        &self, width: i32, expected: Option<&ChatPaneWidthSnapshot>,
    ) -> Result<(), ViewPreferencesError> {
        if self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let _lock = lock_writers(&self.directory.join("chat-pane-width-v1.lock"))?;
        let target = self.directory.join(CHAT_PANE_WIDTH);
        let observed = snapshot_bytes(&target, MAX_BYTES)?;
        if expected.is_some_and(|snapshot| snapshot.0 != observed) {
            return Err(ViewPreferencesError::Conflict);
        }
        let mut stage = NamedTempFile::new_in(&self.directory)?;
        writeln!(stage, "{width}")?;
        stage.as_file().sync_all()?;
        if snapshot_bytes(&target, MAX_BYTES)? != observed {
            return Err(ViewPreferencesError::Conflict);
        }
        if observed.is_some() {
            stage.persist(target)
        } else {
            stage.persist_noclobber(target)
        }.map_err(|error| ViewPreferencesError::Publish(error.error))?;
        Ok(())
    }
}

/// Exact persisted bytes (or observed absence) for the profile's pane view.
#[derive(Default)]
pub struct ChatPaneViewSnapshot(Option<Vec<u8>>);

impl ChatPaneViewSnapshot {
    pub fn value(&self) -> &str {
        self.0.as_deref().and_then(|bytes| std::str::from_utf8(bytes).ok())
            .map_or("hidden", str::trim)
    }
}

fn valid_chat_pane_view(value: &str) -> bool {
    matches!(value, "hidden" | "shown" | "focus" | "focus-and-restore")
}

impl ViewPreferencesStore {
    pub fn load_chat_pane_view(&self) -> Result<ChatPaneViewSnapshot, ViewPreferencesError> {
        if self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let snapshot = ChatPaneViewSnapshot(snapshot_bytes(&self.directory.join(CHAT_PANE_VIEW), MAX_BYTES)?);
        if snapshot.0.as_deref().is_some_and(|bytes| {
            !std::str::from_utf8(bytes).is_ok_and(|value| valid_chat_pane_view(value.trim()))
        }) {
            return Err(ViewPreferencesError::CorruptSnapshot);
        }
        Ok(snapshot)
    }

    pub fn save_chat_pane_view(
        &self, expected: &ChatPaneViewSnapshot, value: &str,
    ) -> Result<ChatPaneViewSnapshot, ViewPreferencesError> {
        if self.document || !valid_chat_pane_view(value) {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let _directory = checked_directory(&self.directory)?;
        let _lock = lock_writers(&self.directory.join("chat-pane-view-v1.lock"))?;
        let target = self.directory.join(CHAT_PANE_VIEW);
        if self.load_chat_pane_view()?.0 != expected.0 {
            return Err(ViewPreferencesError::Conflict);
        }
        let bytes = format!("{value}\n").into_bytes();
        if expected.0.as_ref() != Some(&bytes) {
            let mut stage = NamedTempFile::new_in(&self.directory)?;
            stage.write_all(&bytes)?;
            stage.as_file().sync_all()?;
            if snapshot_bytes(&target, MAX_BYTES)? != expected.0 {
                return Err(ViewPreferencesError::Conflict);
            }
            if expected.0.is_some() {
                stage.persist(target)
            } else {
                stage.persist_noclobber(target)
            }.map_err(|error| ViewPreferencesError::Publish(error.error))?;
        }
        Ok(ChatPaneViewSnapshot(Some(bytes)))
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewDocumentDefaults {
    pub paper: Option<crate::SectionPageSetup>,
    pub font_ids: Option<[u16; 7]>,
}

/// The profile and exact settings bytes observed before editing the defaults.
pub struct NewDocumentDefaultsSetting {
    profile: PathBuf,
    _profile_hold: CheckedDirectory,
    bytes: Option<Vec<u8>>,
    defaults: NewDocumentDefaults,
}

impl NewDocumentDefaultsSetting {
    pub fn value(&self) -> NewDocumentDefaults { self.defaults }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DefaultsSnapshot {
    schema: u32,
    defaults: NewDocumentDefaults,
}

fn decode_defaults(bytes: &[u8]) -> Result<NewDocumentDefaults, ViewPreferencesError> {
    let header: SnapshotHeader = serde_json::from_slice(bytes).map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
    if header.schema != 1 {
        return Err(ViewPreferencesError::UnsupportedSchema(header.schema));
    }
    let saved: DefaultsSnapshot = serde_json::from_slice(bytes).map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
    Ok(saved.defaults)
}

#[derive(Deserialize)]
struct SettingsBackupHeader {
    format: String,
    version: u32,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct StartupViewBackup {
    format: String,
    version: u32,
    view: ViewPreferences,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct NewDocumentDefaultsBackup {
    format: String,
    version: u32,
    #[serde(deserialize_with = "Option::deserialize")]
    paper: Option<crate::SectionPageSetup>,
    // The array uses the blank template's seven language slots in their native order.
    #[serde(deserialize_with = "Option::deserialize")]
    font_names: Option<[String; 7]>,
}

fn unique_defaults_font(fonts: &[(u16, String)], name: &str) -> Result<u16, ViewPreferencesError> {
    if name.trim().is_empty() || name.len() > 512 || name.chars().any(char::is_control) {
        return Err(ViewPreferencesError::InvalidEntry);
    }
    let mut matches = fonts.iter().filter(|(_, candidate)| candidate.as_str() == name);
    match (matches.next(), matches.next()) {
        (Some((id, _)), None) => Ok(*id),
        _ => Err(ViewPreferencesError::InvalidEntry),
    }
}

pub struct NewDocumentFontChoices {
    pub template: [u16; 7],
    pub by_language: [Vec<(u16, String)>; 7],
}

/// Provides the blank template's portable named faces in native language order.
pub fn new_document_font_choices() -> Result<NewDocumentFontChoices, ViewPreferencesError> {
    let blank = crate::adapters::engine_calls::BlankTemplate::new()
        .map_err(|_| ViewPreferencesError::InvalidEntry)?;
    let template = blank.body_font_ids().map_err(|_| ViewPreferencesError::InvalidEntry)?;
    let mut by_language = std::array::from_fn(|_| Vec::new());
    for (language, choices) in by_language.iter_mut().enumerate() {
        let declared = blank.font_declarations(language).map_err(|_| ViewPreferencesError::InvalidEntry)?;
        choices.extend(declared.iter().filter(|(_, name)| unique_defaults_font(&declared, name).is_ok()).cloned());
        if choices.is_empty() {
            return Err(ViewPreferencesError::InvalidEntry);
        }
    }
    Ok(NewDocumentFontChoices { template, by_language })
}

impl ViewPreferencesStore {
    pub fn load_new_document_defaults(&self) -> Result<NewDocumentDefaults, ViewPreferencesError> {
        Ok(self.load_new_document_defaults_setting()?.value())
    }

    pub fn load_new_document_defaults_setting(&self) -> Result<NewDocumentDefaultsSetting, ViewPreferencesError> {
        if self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let directory = checked_directory(&self.directory)?;
        let bytes = snapshot_bytes(&self.directory.join(NEW_DOCUMENT_DEFAULTS), MAX_BYTES)?;
        let defaults = bytes.as_deref().map(decode_defaults).transpose()?.unwrap_or_default();
        Ok(NewDocumentDefaultsSetting { profile: self.directory.clone(), _profile_hold: directory, bytes, defaults })
    }

    pub fn save_new_document_defaults(&self, defaults: NewDocumentDefaults) -> Result<(), ViewPreferencesError> {
        self.save_new_document_defaults_if_current(&self.load_new_document_defaults_setting()?, defaults)
    }

    pub fn save_new_document_defaults_if_current(
        &self, expected: &NewDocumentDefaultsSetting, defaults: NewDocumentDefaults,
    ) -> Result<(), ViewPreferencesError> {
        if self.document || expected.profile != self.directory {
            return Err(ViewPreferencesError::Conflict);
        }
        let _directory = checked_directory(&self.directory)?;
        crate::adapters::engine_calls::BlankTemplate::with_defaults(defaults.paper, defaults.font_ids)
            .map_err(|_| ViewPreferencesError::InvalidEntry)?;
        let _writer = lock_writers(&self.directory.join("new-document-defaults.lock"))?;
        let target = self.directory.join(NEW_DOCUMENT_DEFAULTS);
        let previous = snapshot_bytes(&target, MAX_BYTES)?;
        if previous != expected.bytes {
            return Err(ViewPreferencesError::Conflict);
        }
        if previous.is_some() && expected.defaults == defaults {
            return Ok(());
        }
        let bytes = serde_json::to_vec(&DefaultsSnapshot { schema: 1, defaults })
            .map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
        let mut stage = NamedTempFile::new_in(&self.directory)?;
        stage.write_all(&bytes)?;
        stage.as_file().sync_all()?;
        if snapshot_bytes(&target, MAX_BYTES)? != previous {
            return Err(ViewPreferencesError::Conflict);
        }
        if previous.is_some() {
            stage.persist(target)
        } else {
            stage.persist_noclobber(target)
        }.map_err(|error| error.error)?;
        Ok(())
    }
    /// Exports paper and named language defaults from the current blank template.
    pub fn export_new_document_defaults(&self) -> Result<Vec<u8>, ViewPreferencesError> {
        let NewDocumentDefaults { paper, font_ids } = self.load_new_document_defaults()?;
        let blank = crate::adapters::engine_calls::BlankTemplate::with_defaults(paper, font_ids)
            .map_err(|_| ViewPreferencesError::InvalidEntry)?;
        let font_names = font_ids.map(|ids| {
            let mut names: [String; 7] = std::array::from_fn(|_| String::new());
            for (language, (id, name)) in ids.into_iter().zip(&mut names).enumerate() {
                let fonts = blank.font_declarations(language).map_err(|_| ViewPreferencesError::InvalidEntry)?;
                let (_, candidate) = fonts.iter().find(|(candidate, _)| *candidate == id)
                    .ok_or(ViewPreferencesError::InvalidEntry)?;
                unique_defaults_font(&fonts, candidate)?;
                name.clone_from(candidate);
            }
            Ok::<_, ViewPreferencesError>(names)
        }).transpose()?;
        let backup = NewDocumentDefaultsBackup { format: DEFAULTS_BACKUP_KIND.into(), version: 1, paper, font_names };
        let bytes = serde_json::to_vec(&backup).map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
        if bytes.len() as u64 > NEW_DOCUMENT_DEFAULTS_BACKUP_LIMIT {
            return Err(ViewPreferencesError::TooLarge);
        }
        Ok(bytes)
    }

    /// Resolves named fonts in this version's blank template and publishes the new defaults together.
    pub fn import_new_document_defaults(
        &self, expected: &NewDocumentDefaultsSetting, bytes: &[u8],
    ) -> Result<(), ViewPreferencesError> {
        check_settings_backup(bytes, NEW_DOCUMENT_DEFAULTS_BACKUP_LIMIT, DEFAULTS_BACKUP_KIND)?;
        let backup: NewDocumentDefaultsBackup = serde_json::from_slice(bytes)
            .map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
        let font_ids = backup.font_names.map(|names| {
            let blank = crate::adapters::engine_calls::BlankTemplate::new().map_err(|_| ViewPreferencesError::InvalidEntry)?;
            let mut ids = [0; 7];
            for (language, (name, id)) in names.into_iter().zip(&mut ids).enumerate() {
                let fonts = blank.font_declarations(language).map_err(|_| ViewPreferencesError::InvalidEntry)?;
                *id = unique_defaults_font(&fonts, &name)?;
            }
            Ok::<_, ViewPreferencesError>(ids)
        }).transpose()?;
        self.save_new_document_defaults_if_current(expected, NewDocumentDefaults { paper: backup.paper, font_ids })
    }

    /// Exports the effective startup view without creating or modifying profile files.
    pub fn export_startup_view(&self) -> Result<Vec<u8>, ViewPreferencesError> {
        if self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let view = self.load()?.value().unwrap_or(ViewPreferences::FitPage);
        serde_json::to_vec(&StartupViewBackup { format: BACKUP_KIND.into(), version: 1, view })
            .map_err(|_| ViewPreferencesError::CorruptSnapshot)
    }

    /// Imports only the startup view, using the revision observed before approval.
    pub fn import_startup_view(
        &self, expected: &VersionedViewPreferences, bytes: &[u8],
    ) -> Result<VersionedViewPreferences, ViewPreferencesError> {
        if self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        check_settings_backup(bytes, MAX_BYTES, BACKUP_KIND)?;
        let backup: StartupViewBackup = serde_json::from_slice(bytes)
            .map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
        self.save(expected, backup.view)
    }

    /// Binds to an existing application-owned profile directory.
    pub fn open(directory: &Path) -> Result<Self, ViewPreferencesError> {
        let checked = checked_directory(directory)?;
        let directory = checked.canonical_path().map_err(directory_error)?;
        Ok(Self { target: directory.join(SNAPSHOT_FILE), lock: directory.join(LOCK_FILE), directory, document: false })
    }

    /// Uses a separate snapshot for a document in a workspace. The caller supplies
    /// the canonical document path used by the editor for that open document.
    pub fn open_document(
        directory: &Path,
        workspace: WorkspaceId,
        canonical_document: &Path,
    ) -> Result<Self, ViewPreferencesError> {
        use std::os::windows::ffi::OsStrExt;

        if !canonical_document.is_absolute() || canonical_document.file_name().is_none() {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let mut store = Self::open(directory)?;
        let mut digest = Sha256::new();
        digest.update(workspace.get().to_le_bytes());
        for unit in canonical_document.as_os_str().encode_wide() {
            digest.update(unit.to_le_bytes());
        }
        let key = format!("document-view-{:x}", digest.finalize());
        store.target = store.directory.join(format!("{key}.json"));
        store.lock = store.directory.join(format!("{key}.lock"));
        store.document = true;
        Ok(store)
    }

    /// Reads a preference and its revision without creating any files.
    pub fn load(&self) -> Result<VersionedViewPreferences, ViewPreferencesError> {
        let _directory = checked_directory(&self.directory)?;
        self.observe()
    }

    /// Saves the selected setting if the loaded revision is still current.
    pub fn save(
        &self,
        expected: &VersionedViewPreferences,
        value: ViewPreferences,
    ) -> Result<VersionedViewPreferences, ViewPreferencesError> {
        let mut state = expected.document_state().unwrap_or(DocumentViewState { view: value, scroll: None, selection: None });
        state.view = value;
        if let Some(equation) = expected.current.as_ref().and_then(|saved| saved.equation_selection.clone()) {
            return self.save_state_with_equation(expected, state, None, None, None, None, Some(equation));
        }
        self.save_state(expected, state, expected.cell_selection().cloned(),
            expected.current.as_ref().and_then(|saved| saved.picture_selection), expected.story_selection(),
            expected.current.as_ref().and_then(|saved| saved.rectangle_selection))
    }

    /// Saves zoom, scroll and selection together using the revision from this document store.
    pub fn save_document_state(
        &self,
        expected: &VersionedViewPreferences,
        state: DocumentViewState,
    ) -> Result<VersionedViewPreferences, ViewPreferencesError> {
        if !self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        self.save_state(expected, state, None, None, expected.story_selection(), None)
    }

    /// Replaces any body selection with a cell selection in the same revision.
    pub fn save_document_cell_state(
        &self,
        expected: &VersionedViewPreferences,
        view: ViewPreferences,
        scroll: Option<DocumentScroll>,
        selection: StoredCellSelection,
    ) -> Result<VersionedViewPreferences, ViewPreferencesError> {
        if !self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        if !selection.is_valid() {
            return Err(ViewPreferencesError::InvalidCellPath);
        }
        if selection.scope() != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_state(expected, DocumentViewState { view, scroll, selection: None }, Some(selection), None, None, None)
    }

    pub fn save_document_picture_state(
        &self, expected: &VersionedViewPreferences, view: ViewPreferences,
        scroll: Option<DocumentScroll>, selection: StoredPictureSelection,
    ) -> Result<VersionedViewPreferences, ViewPreferencesError> {
        if !self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        if selection.fingerprint.scope != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_state(expected, DocumentViewState { view, scroll, selection: None },
            None, Some(StoredPictureView::Single(selection)), None, None)
    }

    pub fn save_document_picture_pair(
        &self, expected: &VersionedViewPreferences, view: ViewPreferences,
        scroll: Option<DocumentScroll>, selection: StoredPicturePair,
    ) -> Result<VersionedViewPreferences, ViewPreferencesError> {
        if !self.document || !selection.is_valid() {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let selection = StoredPictureView::Pair(selection);
        if selection.scope() != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_state(expected, DocumentViewState { view, scroll, selection: None },
            None, Some(selection), None, None)
    }

    pub fn save_document_equation_state(
        &self, expected: &VersionedViewPreferences, view: ViewPreferences,
        scroll: Option<DocumentScroll>, equation: StoredEquationSelection,
    ) -> Result<VersionedViewPreferences, ViewPreferencesError> {
        if !self.document || equation.fingerprint.scope != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_state_with_equation(expected, DocumentViewState { view, scroll, selection: None },
            None, None, None, None, Some(StoredEquationView::Single(equation)))
    }

    pub fn save_document_mixed_object_state(
        &self, expected: &VersionedViewPreferences, view: ViewPreferences,
        scroll: Option<DocumentScroll>, selection: StoredMixedObjectSelection,
    ) -> Result<VersionedViewPreferences, ViewPreferencesError> {
        if !self.document || !selection.is_valid() || selection.equation.fingerprint.scope != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_state_with_equation(expected, DocumentViewState { view, scroll, selection: None },
            None, None, None, None, Some(StoredEquationView::Mixed(selection)))
    }

    pub fn cell_document_fingerprint(&self, bytes: &[u8]) -> Result<CellDocumentFingerprint, ViewPreferencesError> {
        self.cell_fingerprint_for_content(DocumentContentFingerprint::of(bytes))
    }

    pub fn save_document_direct_object_triple_state(
        &self, expected: &VersionedViewPreferences, view: ViewPreferences,
        scroll: Option<DocumentScroll>, selection: StoredDirectObjectTriple,
    ) -> Result<VersionedViewPreferences, ViewPreferencesError> {
        self.save_document_direct_object_view(expected, view, scroll, StoredDirectObjectView::TwoPictures(selection))
    }

    pub fn save_document_direct_object_view(
        &self, expected: &VersionedViewPreferences, view: ViewPreferences,
        scroll: Option<DocumentScroll>, selection: StoredDirectObjectView,
    ) -> Result<VersionedViewPreferences, ViewPreferencesError> {
        let record = match selection {
            StoredDirectObjectView::TwoPictures(selection) if selection.is_valid() => StoredEquationView::DirectTriple(selection),
            StoredDirectObjectView::TwoEquations(selection) if selection.is_valid() => StoredEquationView::EquationPictureTriple(selection),
            StoredDirectObjectView::Four(selection) if selection.is_valid() => StoredEquationView::Four(selection),
            StoredDirectObjectView::Ordered(selection) if selection.is_valid() => StoredEquationView::Ordered(selection),
            _ => return Err(ViewPreferencesError::Conflict),
        };
        if !self.document || record.scope() != self.cell_scope() { return Err(ViewPreferencesError::Conflict); }
        self.save_state_with_equation(expected, DocumentViewState { view, scroll, selection: None },
            None, None, None, None, Some(record))
    }

    pub fn save_document_equation_pair_state(
        &self, expected: &VersionedViewPreferences, view: ViewPreferences,
        scroll: Option<DocumentScroll>, selection: StoredEquationPair,
    ) -> Result<VersionedViewPreferences, ViewPreferencesError> {
        let record = StoredEquationView::Pair(selection);
        if !self.document || !selection.is_valid() || record.scope() != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_state_with_equation(expected, DocumentViewState { view, scroll, selection: None },
            None, None, None, None, Some(record))
    }

    pub fn cell_fingerprint_for_content(
        &self, content: DocumentContentFingerprint,
    ) -> Result<CellDocumentFingerprint, ViewPreferencesError> {
        if !self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        Ok(CellDocumentFingerprint { scope: self.cell_scope(), content })
    }

    pub fn save_document_story_selection(
        &self, expected: &VersionedViewPreferences, state: DocumentViewState,
        selection: StoredHeaderFooterSelection,
    ) -> Result<VersionedViewPreferences, ViewPreferencesError> {
        if !self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        if selection.scope() != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_state(expected, state, None, None, Some(selection), None)
    }

    pub fn save_document_rectangle_state(
        &self, expected: &VersionedViewPreferences, view: ViewPreferences,
        scroll: Option<DocumentScroll>, selection: rectangle_view::StoredRectangleSelection,
    ) -> Result<VersionedViewPreferences, ViewPreferencesError> {
        if !self.document {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        if selection.scope() != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_state(expected, DocumentViewState { view, scroll, selection: None }, None, None, None, Some(rectangle_view::StoredRectangleView::Single(selection)))
    }

    pub fn save_document_rectangle_pair(
        &self, expected: &VersionedViewPreferences, view: ViewPreferences,
        scroll: Option<DocumentScroll>, selection: rectangle_view::StoredRectanglePair,
    ) -> Result<VersionedViewPreferences, ViewPreferencesError> {
        if !self.document || !selection.has_distinct_owners() {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        if selection.scope() != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_state(expected, DocumentViewState { view, scroll, selection: None }, None, None, None,
            Some(rectangle_view::StoredRectangleView::Pair(selection)))
    }

    pub fn save_document_rectangle_triple(
        &self, expected: &VersionedViewPreferences, view: ViewPreferences,
        scroll: Option<DocumentScroll>, selection: rectangle_view::StoredRectangleTriple,
    ) -> Result<VersionedViewPreferences, ViewPreferencesError> {
        if !self.document || !selection.has_distinct_owners() {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        if selection.scope() != self.cell_scope() {
            return Err(ViewPreferencesError::Conflict);
        }
        self.save_state(expected, DocumentViewState { view, scroll, selection: None }, None, None, None,
            Some(rectangle_view::StoredRectangleView::Triple(selection)))
    }

    fn save_state(
        &self,
        expected: &VersionedViewPreferences,
        state: DocumentViewState,
        cell_selection: Option<StoredCellSelection>,
        picture_selection: Option<StoredPictureView>,
        story_selection: Option<StoredHeaderFooterSelection>,
        rectangle_selection: Option<rectangle_view::StoredRectangleView>,
    ) -> Result<VersionedViewPreferences, ViewPreferencesError> {
        self.save_state_with_equation(expected, state, cell_selection, picture_selection, story_selection, rectangle_selection, None)
    }

    fn save_state_with_equation(
        &self,
        expected: &VersionedViewPreferences,
        state: DocumentViewState,
        cell_selection: Option<StoredCellSelection>,
        picture_selection: Option<StoredPictureView>,
        story_selection: Option<StoredHeaderFooterSelection>,
        rectangle_selection: Option<rectangle_view::StoredRectangleView>,
        equation_selection: Option<StoredEquationView>,
    ) -> Result<VersionedViewPreferences, ViewPreferencesError> {
        if expected.target != self.target {
            return Err(ViewPreferencesError::Conflict);
        }
        let _directory = checked_directory(&self.directory)?;
        let target = &self.target;
        let observed = self.observe()?;
        if expected.bytes != observed.bytes {
            return Err(ViewPreferencesError::Conflict);
        }
        if observed.document_state() == Some(state) && observed.cell_selection() == cell_selection.as_ref()
            && observed.current.as_ref().and_then(|saved| saved.picture_selection) == picture_selection
            && observed.story_selection() == story_selection
            && observed.current.as_ref().and_then(|saved| saved.rectangle_selection) == rectangle_selection
            && observed.current.as_ref().and_then(|saved| saved.equation_selection.as_ref()) == equation_selection.as_ref()
        {
            return Ok(observed);
        }

        let generation = match observed.current.as_ref() {
            Some(snapshot) => snapshot.generation.checked_add(1).ok_or(ViewPreferencesError::GenerationExhausted)?,
            None => NonZeroU64::MIN,
        };
        let schema = if matches!(equation_selection, Some(StoredEquationView::Ordered(_))) {
            ORDERED_DIRECT_OBJECT_STATE_SCHEMA
        } else if matches!(equation_selection, Some(StoredEquationView::Four(_))) {
            FOUR_DIRECT_OBJECT_STATE_SCHEMA
        } else if matches!(equation_selection, Some(StoredEquationView::EquationPictureTriple(_))) {
            EQUATION_PICTURE_TRIPLE_STATE_SCHEMA
        } else if matches!(equation_selection, Some(StoredEquationView::DirectTriple(_))) {
            DIRECT_TRIPLE_STATE_SCHEMA
        } else if matches!(equation_selection, Some(StoredEquationView::Pair(_))) {
            EQUATION_PAIR_STATE_SCHEMA
        } else if matches!(equation_selection, Some(StoredEquationView::Mixed(_))) {
            MIXED_OBJECT_STATE_SCHEMA
        } else if equation_selection.is_some() {
            EQUATION_STATE_SCHEMA
        } else if matches!(rectangle_selection, Some(rectangle_view::StoredRectangleView::Triple(_))) {
            RECTANGLE_TRIPLE_STATE_SCHEMA
        } else if matches!(rectangle_selection, Some(rectangle_view::StoredRectangleView::Pair(_))) {
            RECTANGLE_PAIR_STATE_SCHEMA
        } else if rectangle_selection.is_some() {
            RECTANGLE_STATE_SCHEMA
        } else if story_selection.is_some() {
            STORY_STATE_SCHEMA
        } else if matches!(picture_selection, Some(StoredPictureView::Pair(_))) {
            PICTURE_PAIR_STATE_SCHEMA
        } else if picture_selection.is_some() {
            PICTURE_STATE_SCHEMA
        } else if cell_selection.is_some() {
            CELL_STATE_SCHEMA
        } else if state.scroll.is_some() || state.selection.is_some()
            || observed.current.as_ref().is_some_and(|snapshot| snapshot.schema >= DOCUMENT_STATE_SCHEMA)
        {
            DOCUMENT_STATE_SCHEMA
        } else {
            SCHEMA
        };
        let updated = Snapshot { schema, generation, state, cell_selection, picture_selection, story_selection, rectangle_selection, equation_selection };
        let bytes = if schema == SCHEMA {
            serde_json::to_vec(&ZoomSnapshot { schema, generation, view: state.view })
        } else {
            serde_json::to_vec(&updated)
        }.map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
        let max_bytes = self.max_bytes();
        if bytes.len() as u64 > max_bytes.min(document_snapshot_limit(schema)) {
            return Err(ViewPreferencesError::TooLarge);
        }
        let _writer = lock_writers(&self.lock)?;
        let mut stage = NamedTempFile::new_in(&self.directory)?;
        let file = stage.as_file_mut();
        file.write_all(&bytes)?;
        file.sync_all()?;
        file.seek(SeekFrom::Start(0))?;
        let staged = read_bounded(file, max_bytes)?;
        if staged != bytes || decode(&staged, self.document)? != updated {
            return Err(ViewPreferencesError::CorruptSnapshot);
        }

        if snapshot_bytes(target, max_bytes)? != observed.bytes {
            return Err(ViewPreferencesError::Conflict);
        }
        let publication_error = |error| {
            if rectangle_selection.is_some() || matches!(picture_selection, Some(StoredPictureView::Pair(_))) {
                ViewPreferencesError::Publish(error)
            } else {
                ViewPreferencesError::from(error)
            }
        };
        if observed.bytes.is_some() {
            stage.persist(target).map_err(|error| publication_error(error.error))?;
        } else {
            stage.persist_noclobber(target).map_err(|error| {
                match error.error.kind() {
                    io::ErrorKind::AlreadyExists => ViewPreferencesError::Conflict,
                    _ => publication_error(error.error),
                }
            })?;
        }
        Ok(VersionedViewPreferences { target: self.target.clone(), current: Some(updated), bytes: Some(bytes) })
    }

    fn observe(&self) -> Result<VersionedViewPreferences, ViewPreferencesError> {
        let bytes = snapshot_bytes(&self.target, self.max_bytes())?;
        let current = bytes.as_deref().map(|bytes| decode(bytes, self.document)).transpose()?;
        if current.as_ref().and_then(|snapshot| snapshot.cell_selection.as_ref())
            .is_some_and(|selection| selection.scope() != self.cell_scope())
            || current.as_ref().and_then(|snapshot| snapshot.picture_selection)
                .is_some_and(|selection| selection.scope() != self.cell_scope())
            || current.as_ref().and_then(|snapshot| snapshot.story_selection)
                .is_some_and(|selection| selection.scope() != self.cell_scope())
            || current.as_ref().and_then(|snapshot| snapshot.rectangle_selection)
                .is_some_and(|selection| selection.scope() != self.cell_scope())
            || current.as_ref().and_then(|snapshot| snapshot.equation_selection.as_ref())
                .is_some_and(|selection| selection.scope() != self.cell_scope())
        {
            return Err(ViewPreferencesError::Conflict);
        }
        Ok(VersionedViewPreferences { target: self.target.clone(), current, bytes })
    }

    fn cell_scope(&self) -> [u8; 32] {
        use std::os::windows::ffi::OsStrExt;
        let mut digest = Sha256::new();
        for unit in self.target.as_os_str().encode_wide() {
            digest.update(unit.to_le_bytes());
        }
        digest.finalize().into()
    }

    fn max_bytes(&self) -> u64 {
        if self.document { MAX_ORDERED_OBJECT_DOCUMENT_BYTES } else { MAX_BYTES }
    }
}

fn check_settings_backup(bytes: &[u8], max_bytes: u64, kind: &str) -> Result<(), ViewPreferencesError> {
    if bytes.len() as u64 > max_bytes {
        return Err(ViewPreferencesError::TooLarge);
    }
    if bytes.iter().copied().find(|byte| !byte.is_ascii_whitespace()) != Some(b'{') {
        return Err(ViewPreferencesError::CorruptSnapshot);
    }
    let header: SettingsBackupHeader = serde_json::from_slice(bytes).map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
    if header.format != kind {
        return Err(ViewPreferencesError::CorruptSnapshot);
    }
    if header.version != 1 {
        return Err(ViewPreferencesError::UnsupportedSchema(header.version));
    }
    Ok(())
}

fn checked_directory(path: &Path) -> Result<CheckedDirectory, ViewPreferencesError> {
    let (Some(Component::Prefix(prefix)), Some(_)) = (path.components().next(), path.parent()) else {
        return Err(ViewPreferencesError::InvalidDirectory);
    };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
        return Err(ViewPreferencesError::InvalidDirectory);
    };
    windows::core::link!("kernel32.dll" "system" fn GetDriveTypeW(root: *const u16) -> u32);
    let drive = [u16::from(letter), u16::from(b':'), u16::from(b'\\'), 0];
    if !matches!(unsafe { GetDriveTypeW(drive.as_ptr()) }, 2 | 3 | 5 | 6) {
        return Err(ViewPreferencesError::InvalidDirectory);
    }
    CheckedDirectory::open_for_store(path).map_err(directory_error)
}

fn directory_error(error: LinkedFolderError) -> ViewPreferencesError {
    match error {
        LinkedFolderError::Io(error) if error.kind() != io::ErrorKind::NotFound => error.into(),
        _ => ViewPreferencesError::InvalidDirectory,
    }
}

fn lock_writers(path: &Path) -> Result<File, ViewPreferencesError> {
    let file = OpenOptions::new().read(true).write(true).create(true).truncate(false)
        .share_mode(SHARE_READ | SHARE_WRITE).custom_flags(OPEN_REPARSE_POINT | BACKUP_SEMANTICS).open(path)?;
    if regular_length(&file)? != 0 {
        return Err(ViewPreferencesError::InvalidEntry);
    }
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(ViewPreferencesError::Busy),
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

fn regular_length(file: &File) -> Result<u64, ViewPreferencesError> {
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.file_attributes() & REPARSE_POINT != 0 {
        return Err(ViewPreferencesError::InvalidEntry);
    }
    Ok(metadata.len())
}

fn snapshot_bytes(path: &Path, max_bytes: u64) -> Result<Option<Vec<u8>>, ViewPreferencesError> {
    let file = match OpenOptions::new().read(true).share_mode(SHARE_READ | SHARE_DELETE)
        .custom_flags(OPEN_REPARSE_POINT | BACKUP_SEMANTICS).open(path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    if regular_length(&file)? > max_bytes {
        return Err(ViewPreferencesError::TooLarge);
    }
    read_bounded(file, max_bytes).map(Some)
}

fn read_bounded(file: impl Read, max_bytes: u64) -> Result<Vec<u8>, ViewPreferencesError> {
    let mut bytes = Vec::new();
    file.take(max_bytes + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max_bytes {
        return Err(ViewPreferencesError::TooLarge);
    }
    Ok(bytes)
}

fn document_snapshot_limit(schema: u32) -> u64 {
    match schema {
        ORDERED_DIRECT_OBJECT_STATE_SCHEMA => MAX_ORDERED_OBJECT_DOCUMENT_BYTES,
        FOUR_DIRECT_OBJECT_STATE_SCHEMA => MAX_FOUR_OBJECT_DOCUMENT_BYTES,
        _ => MAX_CELL_DOCUMENT_BYTES,
    }
}

fn decode(bytes: &[u8], document: bool) -> Result<Snapshot, ViewPreferencesError> {
    let invalid = |_| ViewPreferencesError::CorruptSnapshot;
    let header: SnapshotHeader = serde_json::from_slice(bytes).map_err(invalid)?;
    if document && bytes.len() as u64 > document_snapshot_limit(header.schema) {
        return Err(ViewPreferencesError::TooLarge);
    }
    match header.schema {
        SCHEMA => {
            if bytes.len() as u64 > MAX_DOCUMENT_BYTES {
                return Err(ViewPreferencesError::TooLarge);
            }
            let zoom: ZoomSnapshot = serde_json::from_slice(bytes).map_err(invalid)?;
            Ok(Snapshot {
                schema: zoom.schema,
                generation: zoom.generation,
                state: DocumentViewState { view: zoom.view, scroll: None, selection: None },
                cell_selection: None,
                picture_selection: None, story_selection: None, rectangle_selection: None,
                equation_selection: None,
            })
        }
        DOCUMENT_STATE_SCHEMA | CELL_STATE_SCHEMA | PICTURE_STATE_SCHEMA | PICTURE_PAIR_STATE_SCHEMA | STORY_STATE_SCHEMA
        | RECTANGLE_STATE_SCHEMA | RECTANGLE_PAIR_STATE_SCHEMA | RECTANGLE_TRIPLE_STATE_SCHEMA
        | EQUATION_STATE_SCHEMA | MIXED_OBJECT_STATE_SCHEMA | EQUATION_PAIR_STATE_SCHEMA | DIRECT_TRIPLE_STATE_SCHEMA
        | EQUATION_PICTURE_TRIPLE_STATE_SCHEMA | FOUR_DIRECT_OBJECT_STATE_SCHEMA | ORDERED_DIRECT_OBJECT_STATE_SCHEMA if document => {
            if header.schema == DOCUMENT_STATE_SCHEMA && bytes.len() as u64 > MAX_DOCUMENT_BYTES {
                return Err(ViewPreferencesError::TooLarge);
            }
            let snapshot: Snapshot = serde_json::from_slice(bytes).map_err(invalid)?;
            let equation_schema = match snapshot.equation_selection.as_ref() {
                Some(StoredEquationView::Single(_)) => Some(EQUATION_STATE_SCHEMA),
                Some(StoredEquationView::Mixed(selection)) if selection.is_valid() => Some(MIXED_OBJECT_STATE_SCHEMA),
                Some(StoredEquationView::Pair(selection)) if selection.is_valid() => Some(EQUATION_PAIR_STATE_SCHEMA),
                Some(StoredEquationView::DirectTriple(selection)) if selection.is_valid() => Some(DIRECT_TRIPLE_STATE_SCHEMA),
                Some(StoredEquationView::EquationPictureTriple(selection)) if selection.is_valid() => Some(EQUATION_PICTURE_TRIPLE_STATE_SCHEMA),
                Some(StoredEquationView::Four(selection)) if selection.is_valid() => Some(FOUR_DIRECT_OBJECT_STATE_SCHEMA),
                Some(StoredEquationView::Ordered(selection)) if selection.is_valid() => Some(ORDERED_DIRECT_OBJECT_STATE_SCHEMA),
                Some(_) => return Err(ViewPreferencesError::CorruptSnapshot),
                None => None,
            };
            if equation_schema != [EQUATION_STATE_SCHEMA, MIXED_OBJECT_STATE_SCHEMA, EQUATION_PAIR_STATE_SCHEMA, DIRECT_TRIPLE_STATE_SCHEMA,
                EQUATION_PICTURE_TRIPLE_STATE_SCHEMA, FOUR_DIRECT_OBJECT_STATE_SCHEMA, ORDERED_DIRECT_OBJECT_STATE_SCHEMA]
                .contains(&header.schema).then_some(header.schema)
            {
                return Err(ViewPreferencesError::CorruptSnapshot);
            }
            match (&snapshot.cell_selection, snapshot.picture_selection, snapshot.story_selection, snapshot.rectangle_selection, header.schema) {
                (Some(selection), None, None, None, CELL_STATE_SCHEMA) if snapshot.state.selection.is_none() && selection.is_valid() => {},
                (None, Some(StoredPictureView::Single(_)), None, None, PICTURE_STATE_SCHEMA)
                    if snapshot.state.selection.is_none() => {},
                (None, Some(StoredPictureView::Pair(selection)), None, None, PICTURE_PAIR_STATE_SCHEMA)
                    if snapshot.state.selection.is_none() && selection.is_valid() => {},
                (None, None, None, None, DOCUMENT_STATE_SCHEMA) => {},
                (None, None, None, None, EQUATION_STATE_SCHEMA) if snapshot.state.selection.is_none() => {},
                (None, None, None, None, MIXED_OBJECT_STATE_SCHEMA) if snapshot.state.selection.is_none() => {},
                (None, None, None, None, EQUATION_PAIR_STATE_SCHEMA) if snapshot.state.selection.is_none() => {},
                (None, None, None, None, DIRECT_TRIPLE_STATE_SCHEMA | EQUATION_PICTURE_TRIPLE_STATE_SCHEMA) if snapshot.state.selection.is_none() => {},
                (None, None, None, None, FOUR_DIRECT_OBJECT_STATE_SCHEMA | ORDERED_DIRECT_OBJECT_STATE_SCHEMA)
                    if snapshot.state.selection.is_none() => {},
                (None, None, Some(_), None, STORY_STATE_SCHEMA) => {},
                (None, None, None, Some(rectangle_view::StoredRectangleView::Single(_)), RECTANGLE_STATE_SCHEMA)
                    if snapshot.state.selection.is_none() => {},
                (None, None, None, Some(rectangle_view::StoredRectangleView::Pair(selection)), RECTANGLE_PAIR_STATE_SCHEMA)
                    if snapshot.state.selection.is_none() && selection.has_distinct_owners() => {},
                (None, None, None, Some(rectangle_view::StoredRectangleView::Triple(selection)), RECTANGLE_TRIPLE_STATE_SCHEMA)
                    if snapshot.state.selection.is_none() && selection.has_distinct_owners() => {},
                _ => return Err(ViewPreferencesError::CorruptSnapshot),
            }
            if snapshot.state.selection.is_some_and(|selection| {
                [selection.anchor, selection.focus].iter().any(|endpoint| endpoint.byte > endpoint.paragraph_bytes)
            }) {
                return Err(ViewPreferencesError::CorruptSnapshot);
            }
            Ok(snapshot)
        }
        schema => Err(ViewPreferencesError::UnsupportedSchema(schema)),
    }
}

#[cfg(test)]
#[path = "view_preferences_tests.rs"]
mod tests;

#[path = "view_preferences_recovery.rs"]
mod recovery;
pub use recovery::{AutoRecoverySchedule, AutoRecoverySetting};
#[path = "view_preferences_snippets.rs"]
mod snippets;
pub use snippets::{COMMON_SNIPPETS_BACKUP_LIMIT, CommonSnippet, CommonSnippetImport, CommonSnippetSetting};

#[path = "view_preferences_calendar.rs"]
mod calendar;
pub use calendar::{CalendarDateStyle, CalendarStampFormat};

#[path = "view_preferences_recent_fonts.rs"]
pub mod recent_fonts;

#[path = "view_preferences_representative_fonts.rs"]
pub mod representative_fonts;

#[path = "view_preferences_style_shortcuts.rs"]
pub mod style_shortcuts;

#[path = "footnote_view.rs"]
pub mod footnote_view;
#[path = "cell_endnote_selection.rs"]
pub mod cell_endnote_selection;

#[path = "input_field_view.rs"]
pub mod input_field_view;

#[path = "text_box_view.rs"]
pub mod text_box_view;

#[path = "rectangle_view.rs"]
pub mod rectangle_view;

#[path = "rectangle_set_view.rs"]
pub mod rectangle_set_view;

#[path = "rectangle_object_mix.rs"]
pub mod rectangle_object_mix;

#[path = "group_child_order.rs"]
pub mod group_child_order;

#[path = "cell_text_box_view.rs"]
pub mod cell_text_box_view;

#[path = "deep_group_text_box_view.rs"]
pub mod deep_group_text_box_view;
#[path = "view_record_recovery.rs"]
pub mod view_record_recovery;
