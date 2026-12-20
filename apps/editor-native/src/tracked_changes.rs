//! 변경 내용 추적, 문서 비교 and the versions 문서 이력 관리 keeps inside a document: the values the
//! engine and the windows share, and who is recorded as the author of changes.

use std::sync::Mutex;

/// What the chosen 변경 내용 보기 leaves out of the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrackView {
    pub hide_inserted: bool,
    pub hide_deleted: bool,
    /// 원본: formatting as it was before the changes.
    pub old_shapes: bool,
    /// 원본 and 최종본 point no change out.
    pub plain: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrackStatus {
    /// Edits are being recorded.
    pub recording: bool,
    /// The document holds tracked changes.
    pub tracked: bool,
    /// 변경 내용 보호 is on.
    pub protected: bool,
    pub view: TrackView,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackedKind {
    Inserted,
    Deleted,
    CharacterShape,
    ParagraphShape,
    /// Rows, columns or cells of a table, or the place, size or look of an object. It goes with
    /// the formatting.
    Object,
}

/// A line of text on a page: page, then left, top, right and height in page pixels.
pub type LineBox = (u32, [f32; 4]);

/// One stretch of a tracked change; a change over several paragraphs has one for each.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackedChange {
    pub id: u32,
    pub kind: TrackedKind,
    /// The view leaves it out of the page; its box has no width.
    pub hidden: bool,
    pub author: String,
    /// Local year, month, day, hour, minute.
    pub time: [u16; 5],
    pub text: String,
    /// What a shape change changed.
    pub note: String,
    /// Section, paragraph, then (control, list, paragraph) for each level inside it.
    pub place: Vec<usize>,
    /// Characters of that paragraph.
    pub start: usize,
    pub end: usize,
    pub boxes: Vec<LineBox>,
    /// Whether its lines run down the page (세로쓰기).
    pub turned: bool,
}

/// Which changes 적용 or 적용 안 함 takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrackChoice {
    /// 문서에서 변경 내용 모두.
    All,
    /// 표시된 변경 내용 모두: all but the kinds that are not shown.
    Except(Vec<TrackedKind>),
    Ids(Vec<u32>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DifferenceKind {
    Inserted,
    Deleted,
    Changed,
    CharacterShape,
    ParagraphShape,
    Object,
}

/// One difference 문서 비교 found, with its place in both documents.
#[derive(Clone, Debug, PartialEq)]
pub struct DocumentDifference {
    pub kind: DifferenceKind,
    /// 본문, 표, 각주, 머리말 and so on.
    pub part: &'static str,
    pub note: String,
    pub old_text: String,
    pub new_text: String,
    pub old_place: Vec<usize>,
    pub new_place: Vec<usize>,
    pub old_boxes: Vec<LineBox>,
    pub new_boxes: Vec<LineBox>,
}

/// A version kept inside the document.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeptVersion {
    pub number: u32,
    /// Local year, month, day of week, day, hour, minute, second, millisecond.
    pub time: [u16; 8],
    pub author: String,
    pub description: String,
    /// 버전 정보 잠그기.
    pub locked: bool,
    /// 저장할 때 자동 저장.
    pub auto_save: bool,
}

impl KeptVersion {
    /// The date and time the list shows.
    pub fn when(&self) -> String {
        let [year, month, _, day, hour, minute, second, _] = self.time;
        format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}")
    }
}

static SESSION: Mutex<(String, bool)> = Mutex::new((String::new(), true));

/// 사용자 이름 변경: whose changes are recorded from now on, and whether formatting is recorded.
pub fn set_track_author(name: &str, formats: bool) {
    if let Ok(mut session) = SESSION.lock() {
        *session = (name.to_owned(), formats);
    }
}

pub fn track_author() -> String {
    SESSION.lock().map(|session| session.0.clone()).unwrap_or_default()
}

pub(crate) fn track_session() -> (String, bool) {
    let (name, formats) = SESSION.lock().map(|session| session.clone()).unwrap_or_default();
    (if name.trim().is_empty() { "사용자".to_owned() } else { name }, formats)
}
