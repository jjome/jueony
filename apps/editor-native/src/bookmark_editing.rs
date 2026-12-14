use crate::{DocumentVersion, Paragraph, TextPosition};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BodyBookmarkAddress {
    pub anchor: Paragraph,
    pub control: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BodyBookmark {
    pub address: BodyBookmarkAddress,
    pub position: TextPosition,
    pub name: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BodyBookmarkReceipt {
    pub version: DocumentVersion,
    pub address: BodyBookmarkAddress,
}

/// 하이퍼링크's 대상 종류 for each branch of its 한글 문서 tree (Hangul 2024, 12-15).
pub const LINK_TO_BOOKMARK: u32 = 0;
pub const LINK_TO_OUTLINE: u32 = 1;
pub const LINK_TO_TABLE: u32 = 2;
pub const LINK_TO_PICTURE: u32 = 3;
pub const LINK_TO_EQUATION: u32 = 4;

/// One place in 하이퍼링크's 한글 문서 tree.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinkPlace {
    /// What the tree shows: a bookmark's name, `1.첫 개요`, `표 1`.
    pub label: String,
    /// The outline level from 0 (개요 only).
    pub level: u8,
    /// What the link stores after `?`: the bookmark's name, or `#` and the paragraph's or
    /// object's ID. None when the place has none and cannot be given one (another file).
    pub target: Option<String>,
    pub position: TextPosition,
}

/// The tree's branches (책갈피, 개요, 표, 그림, 수식), each in document order.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LinkPlaces {
    pub bookmarks: Vec<LinkPlace>,
    pub outlines: Vec<LinkPlace>,
    pub tables: Vec<LinkPlace>,
    pub pictures: Vec<LinkPlace>,
    pub equations: Vec<LinkPlace>,
}

impl LinkPlaces {
    /// The branch for 대상 종류 `target_type`.
    pub fn of_type(&self, target_type: u32) -> &[LinkPlace] {
        match target_type {
            LINK_TO_BOOKMARK => &self.bookmarks,
            LINK_TO_OUTLINE => &self.outlines,
            LINK_TO_TABLE => &self.tables,
            LINK_TO_PICTURE => &self.pictures,
            LINK_TO_EQUATION => &self.equations,
            _ => &[],
        }
    }
}

#[cfg(all(test, windows))]
mod link_place_tests {
    use super::*;
    use crate::Paragraph;

    /// Hangul 2024 saved these after linking to each kind of place (12-15).
    const HWP: &[u8] = include_bytes!("../../../engine/rhwp-wrap/tests/fixtures/hangul-link-places.hwp");
    const HWPX: &[u8] = include_bytes!("../../../engine/rhwp-wrap/tests/fixtures/hangul-link-places.hwpx");

    fn at(index: usize, byte: usize) -> TextPosition {
        TextPosition { paragraph: Paragraph { section: 0, index }, byte }
    }

    /// The editor hands 하이퍼링크 the tree of an open document and of another file read as bytes,
    /// where each kind of link leads, and each link's 대상 종류.
    #[test]
    fn link_places_come_through_the_editor_for_open_documents_and_other_files() {
        let mut editor = crate::open();
        let version = editor.open_document(HWP).unwrap();
        let places = editor.link_places(version).unwrap();
        let labels = |target_type: u32| places.of_type(target_type).iter().map(|place| place.label.clone()).collect::<Vec<_>>();
        assert_eq!(labels(LINK_TO_BOOKMARK), ["책1"]);
        assert_eq!(labels(LINK_TO_OUTLINE), ["1.첫 개요", "가.둘째 개요"]);
        assert_eq!(labels(LINK_TO_TABLE), ["표 1", "표 2"]);
        assert_eq!((labels(LINK_TO_PICTURE), labels(LINK_TO_EQUATION)), (vec!["그림 1".to_owned()], vec!["수식 1".to_owned()]));
        assert_eq!(places.outlines[1].level, 1);
        // Another file is only read; it has every ID, so its tree is the same.
        assert_eq!(editor.link_places_in_file(HWPX).unwrap(), places);
        assert!(editor.link_places_in_file(b"not a Hangul document").is_err());
        for (target_type, mark, place) in [
            (LINK_TO_OUTLINE, "#199780100", at(1, 0)), (LINK_TO_TABLE, "#1273521929", at(6, 0)),
            (LINK_TO_EQUATION, "#1273521930", at(8, "수식 앞 ".len())), (LINK_TO_BOOKMARK, "책1", at(0, "책갈피자리".len())),
        ] {
            assert_eq!(editor.link_place_position(version, target_type, mark).unwrap(), Some(place), "{mark}");
        }
        assert_eq!(editor.link_place_position(version, LINK_TO_PICTURE, "#1273521930").unwrap(), None, "an equation's ID is not a picture's");
        let kinds: Vec<u32> = (10..15).flat_map(|index| editor.body_hyperlink_target_types(version, Paragraph { section: 0, index }).unwrap())
            .map(|(_, target_type)| target_type).collect();
        assert_eq!(kinds, [LINK_TO_OUTLINE, LINK_TO_TABLE, LINK_TO_TABLE, LINK_TO_PICTURE, LINK_TO_EQUATION]);
    }
}
