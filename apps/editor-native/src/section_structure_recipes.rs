//! NR-23 G088 2차: 쪽 번호 위치, 쪽 감추기, 구역 그러데이션·첫 쪽 PNG 배경, 구역 나누기·합치기 반복 작업.
//!
//! 기록은 대상(문단·쪽·구역·캐럿)과 바꾸기 전 값을 저장한다. 구역 나누기·합치기는 엔진의 기존 승인
//! 지문을 함께 저장한다. 재생은 같은 대상과 기준값·지문을 다시 읽어 같을 때만 적용한다. 검토 단계는
//! 같은 형식 사본에 적용·저장·재열기해 결과가 유지되는지 확인한다. 기록은 엔진 체크포인트 안에서
//! 업무 기록을 먼저 게시하고, 게시가 실패하면 편집을 되돌린다.
use super::{BTreeMap, Command, DocumentMacro, ReplayError, check_approval, document_error};
use crate::{
    BackgroundParity, DocumentError, DocumentFormat, DocumentVersion, Jueony, PageGradient, PageHideFlags, Paragraph,
    SectionPageSetup, TableAddress, TextPosition,
};
use sha2::{Digest, Sha256};
use std::sync::Arc;

const MAX_RECIPE_PNG_BYTES: usize = 512 * 1024;
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const MAX_SECTIONS: usize = 4096;

fn recipe_error(error: DocumentError) -> ReplayError {
    ReplayError::Recipe(document_error(error))
}

/// The target a stored structure or nested-object command was recorded on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecordedTarget {
    /// A body paragraph: the page number owner, or the anchor of a nested table or equation.
    Paragraph(Paragraph),
    /// A section, or the section that holds a physical page.
    Section(usize),
    /// A body caret.
    Position(TextPosition),
    /// A direct body table.
    Table(TableAddress),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct StoredGradient {
    start: [u8; 3],
    end: [u8; 3],
    angle: u16,
}

impl StoredGradient {
    fn encode(gradient: PageGradient) -> Self {
        Self { start: gradient.start, end: gradient.end, angle: gradient.angle }
    }

    fn decode(self) -> PageGradient {
        PageGradient { start: self.start, end: self.end, angle: self.angle }
    }
}

fn encode_parity(parity: Option<BackgroundParity>) -> u8 {
    match parity {
        None => 0,
        Some(BackgroundParity::Odd) => 1,
        Some(BackgroundParity::Even) => 2,
    }
}

fn decode_parity(code: u8) -> Option<Option<BackgroundParity>> {
    match code {
        0 => Some(None),
        1 => Some(Some(BackgroundParity::Odd)),
        2 => Some(Some(BackgroundParity::Even)),
        _ => None,
    }
}

fn encode_flags(flags: PageHideFlags) -> u8 {
    [flags.header, flags.footer, flags.master_page, flags.border, flags.fill, flags.page_number].iter().enumerate()
        .fold(0, |bits, (index, hidden)| bits | (u8::from(*hidden) << index))
}

fn decode_flags(bits: u8) -> Option<PageHideFlags> {
    (bits < 1 << 6).then(|| {
        let bit = |index: u8| bits & (1 << index) != 0;
        PageHideFlags { header: bit(0), footer: bit(1), master_page: bit(2), border: bit(3), fill: bit(4), page_number: bit(5) }
    })
}

fn flags_label(bits: u8) -> String {
    let names = ["머리말", "꼬리말", "바탕쪽", "테두리", "채우기", "쪽 번호"];
    let hidden: Vec<_> = names.iter().enumerate().filter(|(index, _)| bits & (1 << index) != 0).map(|(_, name)| *name).collect();
    if hidden.is_empty() { "감춘 항목 없음".to_owned() } else { format!("감춤: {}", hidden.join(", ")) }
}

fn location_code(location: crate::PageNumberLocation) -> u8 {
    location as u8
}

fn location_from_code(code: u8) -> Option<crate::PageNumberLocation> {
    crate::PageNumberLocation::from_code(code)
}

fn location_label(code: u8) -> &'static str {
    match code {
        1 => "위쪽 왼쪽",
        2 => "위쪽 가운데",
        3 => "위쪽 오른쪽",
        4 => "아래쪽 왼쪽",
        5 => "아래쪽 가운데",
        6 => "아래쪽 오른쪽",
        _ => "지원하지 않는 위치",
    }
}

fn gradient_label(gradient: Option<StoredGradient>) -> String {
    gradient.map_or_else(|| "그러데이션 없음".to_owned(), |StoredGradient { start: [r1, g1, b1], end: [r2, g2, b2], angle }| {
        format!("#{r1:02X}{g1:02X}{b1:02X} → #{r2:02X}{g2:02X}{b2:02X} · {angle}°")
    })
}

fn parity_label(code: u8) -> &'static str {
    match code {
        1 => "홀수 쪽",
        2 => "짝수 쪽",
        _ => "모든 쪽",
    }
}

fn section_count(editor: &Jueony, version: DocumentVersion) -> usize {
    (0..MAX_SECTIONS).take_while(|section| editor.section_page_setup(version, *section).is_ok()).count()
}

fn sha_label(sha: Option<[u8; 32]>) -> String {
    sha.map_or_else(|| "PNG 배경 없음".to_owned(), |sha| {
        let hex: String = sha[..6].iter().map(|byte| format!("{byte:02x}")).collect();
        format!("PNG SHA-256 {hex}…")
    })
}

#[cfg(windows)]
fn read_page_number(editor: &Jueony, version: DocumentVersion) -> Result<Option<(Paragraph, u8)>, ReplayError> {
    Ok(editor.page_number_placement(version).map_err(recipe_error)?
        .map(|placement| (placement.owner, location_code(placement.location))))
}

#[cfg(not(windows))]
fn read_page_number(_: &Jueony, _: DocumentVersion) -> Result<Option<(Paragraph, u8)>, ReplayError> {
    Err(ReplayError::ChangedPageNumber)
}

#[cfg(windows)]
fn check_first_page_number(editor: &Jueony, version: DocumentVersion, anchor: Paragraph) -> Result<(), ReplayError> {
    editor.check_first_hwpx_page_number(version, anchor).map_err(recipe_error)
}

#[cfg(not(windows))]
fn check_first_page_number(_: &Jueony, _: DocumentVersion, _: Paragraph) -> Result<(), ReplayError> {
    Err(ReplayError::ChangedPageNumber)
}

fn previous_placement(previous: Option<(Paragraph, u8)>) -> Result<Option<crate::PageNumberPlacement>, ReplayError> {
    previous.map(|(owner, code)| {
        location_from_code(code).map(|location| crate::PageNumberPlacement { owner, location })
            .ok_or(ReplayError::ChangedPageNumber)
    }).transpose()
}

/// A centered page number placed on or moved to the recorded body paragraph.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct PageNumberChange {
    anchor: Paragraph,
    anchor_text: String,
    hwpx: bool,
    previous: Option<(Paragraph, u8)>,
    after: u8,
}

/// Hide flags of one physical page and the body paragraph that owns them.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct PageHideChange {
    page: u32,
    paragraph: Paragraph,
    text: String,
    paper: SectionPageSetup,
    before: u8,
    after: u8,
}

/// A two-color linear page gradient for all, odd or even pages of one section.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct SectionGradientChange {
    section: usize,
    parity: u8,
    paper: SectionPageSetup,
    before: Option<StoredGradient>,
    after: StoredGradient,
}

/// A small PNG centered on the first page of one section.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct SectionPngChange {
    section: usize,
    paper: SectionPageSetup,
    before: Option<[u8; 32]>,
    png: Vec<u8>,
    sha256: [u8; 32],
}

/// A section split at a body caret, bound to the engine's reviewed split fingerprint.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct SectionBreakChange {
    paragraph: Paragraph,
    byte: usize,
    text: String,
    fingerprint: [u8; 32],
}

/// A merge of one section into the preceding section, bound to the engine's merge fingerprint.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct SectionMergeChange {
    right: usize,
    fingerprint: [u8; 32],
}

/// The value a section, page or master-page structure command will set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionStructureRequest<'a> {
    PageNumber { anchor: Paragraph, location: crate::PageNumberLocation },
    PageHide { page: u32, flags: PageHideFlags },
    Gradient { section: usize, parity: Option<BackgroundParity>, gradient: PageGradient },
    PngBackground { section: usize, png: &'a [u8] },
    SectionBreak { at: TextPosition },
    SectionMerge { right: usize },
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum StructureChange {
    PageNumber(PageNumberChange),
    PageHide(PageHideChange),
    Gradient(SectionGradientChange),
    Png(SectionPngChange),
    Break(SectionBreakChange),
    Merge(SectionMergeChange),
}

impl StructureChange {
    fn from_command(command: &Command) -> Option<Self> {
        Some(match command {
            Command::SetPageNumberPosition(change) => Self::PageNumber(change.clone()),
            Command::SetPageHide(change) => Self::PageHide(change.clone()),
            Command::SetSectionGradient(change) => Self::Gradient(change.clone()),
            Command::SetSectionPngBackground(change) => Self::Png(change.clone()),
            Command::InsertSectionBreak(change) => Self::Break(change.clone()),
            Command::MergeSections(change) => Self::Merge(change.clone()),
            _ => return None,
        })
    }

    fn into_command(self) -> Command {
        match self {
            Self::PageNumber(change) => Command::SetPageNumberPosition(change),
            Self::PageHide(change) => Command::SetPageHide(change),
            Self::Gradient(change) => Command::SetSectionGradient(change),
            Self::Png(change) => Command::SetSectionPngBackground(change),
            Self::Break(change) => Command::InsertSectionBreak(change),
            Self::Merge(change) => Command::MergeSections(change),
        }
    }

    fn error(&self) -> ReplayError {
        match self {
            Self::PageNumber(_) => ReplayError::ChangedPageNumber,
            Self::PageHide(_) => ReplayError::ChangedPageHide,
            Self::Gradient(_) | Self::Png(_) => ReplayError::ChangedSectionBackground,
            Self::Break(_) | Self::Merge(_) => ReplayError::ChangedSectionStructure,
        }
    }

    fn label(&self) -> &'static str {
        match self {
            Self::PageNumber(_) => "쪽 번호 위치",
            Self::PageHide(_) => "현재 쪽 감추기",
            Self::Gradient(_) => "구역 그러데이션 배경",
            Self::Png(_) => "구역 첫 쪽 PNG 배경",
            Self::Break(_) => "구역 나누기",
            Self::Merge(_) => "앞 구역과 합치기",
        }
    }

    fn target(&self) -> RecordedTarget {
        match self {
            Self::PageNumber(change) => RecordedTarget::Paragraph(change.anchor),
            Self::PageHide(change) => RecordedTarget::Section(change.paragraph.section),
            Self::Gradient(change) => RecordedTarget::Section(change.section),
            Self::Png(change) => RecordedTarget::Section(change.section),
            Self::Break(change) => RecordedTarget::Position(TextPosition { paragraph: change.paragraph, byte: change.byte }),
            Self::Merge(change) => RecordedTarget::Section(change.right),
        }
    }

    fn format_bound(&self) -> Option<bool> {
        match self {
            Self::PageNumber(change) => Some(change.hwpx),
            _ => None,
        }
    }

    fn request(&self) -> SectionStructureRequest<'_> {
        match self {
            Self::PageNumber(change) => SectionStructureRequest::PageNumber {
                anchor: change.anchor,
                location: location_from_code(change.after).unwrap_or(crate::PageNumberLocation::BottomCenter),
            },
            Self::PageHide(change) => SectionStructureRequest::PageHide {
                page: change.page, flags: decode_flags(change.after).unwrap_or_default(),
            },
            Self::Gradient(change) => SectionStructureRequest::Gradient {
                section: change.section, parity: decode_parity(change.parity).flatten(), gradient: change.after.decode(),
            },
            Self::Png(change) => SectionStructureRequest::PngBackground { section: change.section, png: &change.png },
            Self::Break(change) => SectionStructureRequest::SectionBreak {
                at: TextPosition { paragraph: change.paragraph, byte: change.byte },
            },
            Self::Merge(change) => SectionStructureRequest::SectionMerge { right: change.right },
        }
    }

    fn valid(&self) -> bool {
        match self {
            Self::PageNumber(change) => location_from_code(change.after).is_some()
                && change.previous.is_none_or(|(_, code)| location_from_code(code).is_some())
                && change.previous != Some((change.anchor, change.after)),
            Self::PageHide(change) => change.before != change.after
                && decode_flags(change.before).is_some() && decode_flags(change.after).is_some(),
            Self::Gradient(change) => decode_parity(change.parity).is_some() && change.after.angle < 360
                && change.before != Some(change.after),
            Self::Png(change) => {
                let digest: [u8; 32] = Sha256::digest(&change.png).into();
                !change.png.is_empty() && change.png.len() <= MAX_RECIPE_PNG_BYTES
                    && change.png.starts_with(PNG_SIGNATURE) && digest == change.sha256
                    && change.before != Some(change.sha256)
            }
            Self::Break(change) => change.byte <= change.text.len() && change.text.is_char_boundary(change.byte)
                && change.paragraph.section.checked_add(1).is_some(),
            Self::Merge(change) => change.right > 0,
        }
    }

    fn capture(
        editor: &Jueony, version: DocumentVersion, format: DocumentFormat, request: &SectionStructureRequest<'_>,
    ) -> Result<Self, ReplayError> {
        let change = match *request {
            SectionStructureRequest::PageNumber { anchor, location } => {
                let hwpx = format == DocumentFormat::Hwpx;
                let previous = read_page_number(editor, version)?;
                if previous.is_none() && hwpx {
                    check_first_page_number(editor, version, anchor)?;
                }
                Self::PageNumber(PageNumberChange {
                    anchor,
                    anchor_text: editor.paragraph(version, anchor).map_err(recipe_error)?.to_owned(),
                    hwpx,
                    previous,
                    after: location_code(location),
                })
            }
            SectionStructureRequest::PageHide { page, flags } => {
                let plan = editor.preview_page_hide(version, page).map_err(recipe_error)?;
                let paragraph = plan.paragraph();
                Self::PageHide(PageHideChange {
                    page,
                    paragraph,
                    text: editor.paragraph(version, paragraph).map_err(recipe_error)?.to_owned(),
                    paper: editor.section_page_setup(version, paragraph.section).map_err(recipe_error)?,
                    before: encode_flags(plan.flags()),
                    after: encode_flags(flags),
                })
            }
            SectionStructureRequest::Gradient { section, parity, gradient } => Self::Gradient(SectionGradientChange {
                section,
                parity: encode_parity(parity),
                paper: editor.section_page_setup(version, section).map_err(recipe_error)?,
                before: editor.section_page_gradient(version, section, parity).map_err(recipe_error)?.map(StoredGradient::encode),
                after: StoredGradient::encode(gradient),
            }),
            SectionStructureRequest::PngBackground { section, png } => Self::Png(SectionPngChange {
                section,
                paper: editor.section_page_setup(version, section).map_err(recipe_error)?,
                before: editor.section_png_background_sha256(version, section).map_err(recipe_error)?,
                png: png.to_vec(),
                sha256: Sha256::digest(png).into(),
            }),
            SectionStructureRequest::SectionBreak { at } => Self::Break(SectionBreakChange {
                paragraph: at.paragraph,
                byte: at.byte,
                text: editor.paragraph(version, at.paragraph).map_err(recipe_error)?.to_owned(),
                fingerprint: editor.section_break_fingerprint(version, at).map_err(recipe_error)?,
            }),
            SectionStructureRequest::SectionMerge { right } => Self::Merge(SectionMergeChange {
                right,
                fingerprint: editor.section_merge_fingerprint(version, right).map_err(recipe_error)?,
            }),
        };
        if !change.valid() {
            return Err(change.error());
        }
        Ok(change)
    }

    fn format(&self, current: DocumentFormat) -> DocumentFormat {
        match self.format_bound() {
            Some(true) => DocumentFormat::Hwpx,
            Some(false) => DocumentFormat::Hwp,
            None => current,
        }
    }

    fn check(&self, editor: &Jueony, version: DocumentVersion, format: DocumentFormat) -> Result<(), ReplayError> {
        if self.format_bound().is_some_and(|hwpx| hwpx != (format == DocumentFormat::Hwpx))
            || Self::capture(editor, version, format, &self.request())? != *self
        {
            return Err(self.error());
        }
        Ok(())
    }

    /// The values a save and reopen must keep, compared as text.
    fn readback(&self, editor: &Jueony, version: DocumentVersion) -> Result<String, ReplayError> {
        Ok(match self {
            Self::PageNumber(_) => format!("{:?}", read_page_number(editor, version)?),
            Self::PageHide(change) => {
                let plan = editor.preview_page_hide(version, change.page).map_err(recipe_error)?;
                format!("{}", encode_flags(plan.flags()))
            }
            Self::Gradient(change) => {
                let parity = decode_parity(change.parity).flatten();
                format!("{:?}", editor.section_page_gradient(version, change.section, parity).map_err(recipe_error)?)
            }
            Self::Png(change) => format!("{:?}", editor.section_png_background_sha256(version, change.section).map_err(recipe_error)?),
            Self::Break(change) => {
                let next = Paragraph { section: change.paragraph.section + 1, index: 0 };
                format!("{}|{:?}", section_count(editor, version), editor.paragraph(version, next).ok())
            }
            Self::Merge(_) => format!("{}", section_count(editor, version)),
        })
    }

    fn edit(&self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        match self {
            Self::PageNumber(change) => set_page_number(editor, version, change),
            Self::PageHide(change) => {
                let plan = editor.preview_page_hide(version, change.page).map_err(recipe_error)?;
                let flags = decode_flags(change.after).ok_or(ReplayError::ChangedPageHide)?;
                editor.set_page_hide_flags(version, change.page, plan, flags).map_err(recipe_error)
            }
            Self::Gradient(change) => {
                let parity = decode_parity(change.parity).ok_or(ReplayError::ChangedSectionBackground)?;
                editor.set_section_page_gradient(version, change.section, parity, change.after.decode()).map_err(recipe_error)
            }
            Self::Png(change) => editor.set_section_png_background(version, change.section, &change.png, change.sha256)
                .map_err(recipe_error),
            Self::Break(change) => {
                let at = TextPosition { paragraph: change.paragraph, byte: change.byte };
                if editor.section_break_fingerprint(version, at).map_err(recipe_error)? != change.fingerprint {
                    return Err(ReplayError::ChangedSectionStructure);
                }
                editor.insert_section_break(version, at).map(|receipt| receipt.version).map_err(recipe_error)
            }
            Self::Merge(change) => {
                if editor.section_merge_fingerprint(version, change.right).map_err(recipe_error)? != change.fingerprint {
                    return Err(ReplayError::ChangedSectionStructure);
                }
                editor.merge_section_boundary(version, change.right).map(|receipt| receipt.version).map_err(recipe_error)
            }
        }
    }

    fn apply(&self, editor: &mut Jueony, version: DocumentVersion, format: DocumentFormat) -> Result<DocumentVersion, ReplayError> {
        self.check(editor, version, format)?;
        self.edit(editor, version)
    }

    /// Applies the change to a same-format copy and confirms the result survives a save and reopen.
    fn preflight(&self, editor: &Jueony, version: DocumentVersion, format: DocumentFormat) -> Result<(), ReplayError> {
        let bytes = editor.encode_document(version, format).map_err(recipe_error)?;
        let mut copy = crate::open();
        let source = copy.open_document(&bytes).map_err(recipe_error)?;
        let before = self.readback(&copy, source)?;
        let edited = self.edit(&mut copy, source)?;
        let after = self.readback(&copy, edited)?;
        if edited == source || after == before {
            return Err(self.error());
        }
        let saved = copy.encode_document(edited, format).map_err(recipe_error)?;
        let reopened = copy.open_document(&saved).map_err(recipe_error)?;
        if self.readback(&copy, reopened)? != after {
            return Err(self.error());
        }
        Ok(())
    }

    fn review_text(&self) -> (String, String) {
        match self {
            Self::PageNumber(change) => {
                let kind = if change.hwpx { "HWPX" } else { "HWP" };
                let label = format!("구역 {} · 문단 {} · {kind}\n{}", change.anchor.section + 1, change.anchor.index + 1, change.anchor_text);
                let before = match change.previous {
                    Some((owner, code)) => format!("쪽 번호 {} (구역 {} · 문단 {})", location_label(code), owner.section + 1, owner.index + 1),
                    None => "쪽 번호 없음".to_owned(),
                };
                (format!("{label}\n{before}"), format!("{label}\n쪽 번호 {}", location_label(change.after)))
            }
            Self::PageHide(change) => {
                let label = format!("{}쪽 · 구역 {} · 문단 {}", change.page + 1, change.paragraph.section + 1, change.paragraph.index + 1);
                (format!("{label}\n{}", flags_label(change.before)), format!("{label}\n{}", flags_label(change.after)))
            }
            Self::Gradient(change) => {
                let label = format!("구역 {} · {} 배경", change.section + 1, parity_label(change.parity));
                (format!("{label}\n{}", gradient_label(change.before)), format!("{label}\n{}", gradient_label(Some(change.after))))
            }
            Self::Png(change) => {
                let label = format!("구역 {} · 첫 쪽 가운데 배경", change.section + 1);
                (format!("{label}\n{}", sha_label(change.before)),
                    format!("{label}\n{} · {} 바이트", sha_label(Some(change.sha256)), change.png.len()))
            }
            Self::Break(change) => {
                let (head, tail) = change.text.split_at(change.byte);
                let label = format!("구역 {} · 문단 {} · {}바이트", change.paragraph.section + 1, change.paragraph.index + 1, change.byte);
                (format!("{label}\n{}", change.text), format!("{label}\n{head}\n── 새 구역 {} ──\n{tail}", change.paragraph.section + 2))
            }
            Self::Merge(change) => (
                format!("구역 {}과 구역 {}이 나뉘어 있음", change.right, change.right + 1),
                format!("구역 {}을 구역 {}에 합침", change.right + 1, change.right),
            ),
        }
    }

    fn record<P>(
        self, editor: &mut Jueony, version: DocumentVersion, publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        let recipe = DocumentMacro { variables: BTreeMap::new(), commands: vec![self.clone().into_command()] };
        let commit = || publish(&recipe);
        let receipt_version = |result: Result<Result<crate::EditReceipt, P>, DocumentError>| {
            result.map(|published| published.map(|receipt| receipt.version))
        };
        match &self {
            Self::PageNumber(change) => record_page_number(editor, version, change, commit),
            Self::PageHide(change) => {
                let plan = editor.preview_page_hide(version, change.page).map_err(recipe_error)?;
                let flags = decode_flags(change.after).ok_or(ReplayError::ChangedPageHide)?;
                editor.set_page_hide_flags_with_recording(version, change.page, plan, flags, commit).map_err(recipe_error)
            }
            Self::Gradient(change) => {
                let parity = decode_parity(change.parity).ok_or(ReplayError::ChangedSectionBackground)?;
                editor.set_section_page_gradient_with_recording(version, change.section, parity, change.after.decode(), commit)
                    .map_err(recipe_error)
            }
            Self::Png(change) => editor
                .set_section_png_background_with_recording(version, change.section, &change.png, change.sha256, commit)
                .map_err(recipe_error),
            Self::Break(change) => {
                let at = TextPosition { paragraph: change.paragraph, byte: change.byte };
                receipt_version(editor.insert_section_break_with_recording(version, at, change.fingerprint, commit))
                    .map_err(recipe_error)
            }
            Self::Merge(change) => receipt_version(
                editor.merge_section_boundary_with_recording(version, change.right, change.fingerprint, commit),
            ).map_err(recipe_error),
        }
    }
}

#[cfg(windows)]
fn set_page_number(editor: &mut Jueony, version: DocumentVersion, change: &PageNumberChange) -> Result<DocumentVersion, ReplayError> {
    let location = location_from_code(change.after).ok_or(ReplayError::ChangedPageNumber)?;
    editor.set_page_number_placement(version, change.anchor, previous_placement(change.previous)?, location)
        .map_err(recipe_error)
}

#[cfg(not(windows))]
fn set_page_number(_: &mut Jueony, _: DocumentVersion, _: &PageNumberChange) -> Result<DocumentVersion, ReplayError> {
    Err(ReplayError::ChangedPageNumber)
}

#[cfg(windows)]
fn record_page_number<P>(
    editor: &mut Jueony, version: DocumentVersion, change: &PageNumberChange, commit: impl FnOnce() -> Result<(), P>,
) -> Result<Result<DocumentVersion, P>, ReplayError> {
    let location = location_from_code(change.after).ok_or(ReplayError::ChangedPageNumber)?;
    editor.set_page_number_placement_with_recording(version, change.anchor, previous_placement(change.previous)?, location, commit)
        .map_err(recipe_error)
}

#[cfg(not(windows))]
fn record_page_number<P>(
    _: &mut Jueony, _: DocumentVersion, _: &PageNumberChange, _: impl FnOnce() -> Result<(), P>,
) -> Result<Result<DocumentVersion, P>, ReplayError> {
    Err(ReplayError::ChangedPageNumber)
}

pub struct SectionStructureProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    format: DocumentFormat,
    change: StructureChange,
}

impl SectionStructureProposal {
    /// Reviews the request on the current document and on a saved private copy in `format`.
    pub fn preview(
        editor: &Jueony, version: DocumentVersion, format: DocumentFormat, request: SectionStructureRequest<'_>,
    ) -> Result<Self, ReplayError> {
        let change = StructureChange::capture(editor, version, format, &request)?;
        change.preflight(editor, version, change.format(format))?;
        Ok(Self { owner: editor.host_identity(), version, format, change })
    }

    pub fn target(&self) -> RecordedTarget {
        self.change.target()
    }

    pub fn label(&self) -> &'static str {
        self.change.label()
    }

    /// The caret to show after a section split or merge, when the old caret may no longer exist.
    pub fn caret_after(&self) -> Option<TextPosition> {
        match &self.change {
            StructureChange::Break(change) => Some(TextPosition {
                paragraph: Paragraph { section: change.paragraph.section + 1, index: 0 }, byte: 0,
            }),
            StructureChange::Merge(change) => Some(TextPosition {
                paragraph: Paragraph { section: change.right - 1, index: 0 }, byte: 0,
            }),
            _ => None,
        }
    }

    pub fn review_text(&self) -> (String, String) {
        self.change.review_text()
    }

    pub fn approve(self) -> ApprovedSectionStructureEdit {
        ApprovedSectionStructureEdit(self)
    }
}

pub struct ApprovedSectionStructureEdit(SectionStructureProposal);

impl ApprovedSectionStructureEdit {
    fn check(&self, editor: &Jueony, version: DocumentVersion) -> Result<(), ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        crate::macro_recipe::check_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        self.0.change.check(editor, version, self.0.format)
    }

    pub fn apply(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        self.check(editor, version)?;
        self.0.change.edit(editor, version)
    }

    pub fn record<P>(
        self, editor: &mut Jueony, version: DocumentVersion, publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        self.check(editor, version)?;
        self.0.change.record(editor, version, publish)
    }
}

pub(super) fn valid_command(command: &Command) -> bool {
    StructureChange::from_command(command).is_some_and(|change| change.valid())
}

pub(super) fn exchange_label(command: &Command) -> Option<&'static str> {
    StructureChange::from_command(command).filter(StructureChange::valid).map(|change| change.label())
}

/// Replays a stored command in a private copy, such as a reviewed business-form copy.
pub(super) fn apply_command_to_copy(
    command: &Command, editor: &mut Jueony, version: DocumentVersion,
) -> Result<DocumentVersion, ReplayError> {
    let change = StructureChange::from_command(command).ok_or(ReplayError::ChangedSectionStructure)?;
    let format = change.format(DocumentFormat::Hwpx);
    change.apply(editor, version, format)
}

impl DocumentMacro {
    /// The Korean name of a single stored section, page or structure command, when this is one.
    pub fn section_structure_recording_label(&self) -> Option<&'static str> {
        let [command] = self.commands.as_slice() else { return None };
        if !self.variables.is_empty() {
            return None;
        }
        exchange_label(command)
    }

    /// The body caret after replaying a stored section split or merge, whose old caret paragraph may move.
    pub fn structure_caret_after(&self) -> Option<TextPosition> {
        let [command] = self.commands.as_slice() else { return None };
        let start = |section| TextPosition { paragraph: Paragraph { section, index: 0 }, byte: 0 };
        match command {
            Command::InsertSectionBreak(change) => change.paragraph.section.checked_add(1).map(start),
            Command::MergeSections(change) => change.right.checked_sub(1).map(start),
            _ => None,
        }
    }

    /// The recorded target of a single round-two structure or nested-object command.
    pub fn recorded_extension_target(&self) -> Option<RecordedTarget> {
        let [command] = self.commands.as_slice() else { return None };
        StructureChange::from_command(command).map(|change| change.target())
            .or_else(|| super::nested_object_recipes::recorded_target(command))
    }

    /// Prepares a fresh approval of the stored command on its recorded target.
    pub fn preview_recorded_section_structure(
        &self, editor: &Jueony, version: DocumentVersion, format: DocumentFormat,
    ) -> Result<SectionStructureProposal, ReplayError> {
        let [command] = self.commands.as_slice() else { return Err(ReplayError::ChangedSectionStructure) };
        let stored = StructureChange::from_command(command).ok_or(ReplayError::ChangedSectionStructure)?;
        if !self.variables.is_empty() || !stored.valid()
            || stored.format_bound().is_some_and(|hwpx| hwpx != (format == DocumentFormat::Hwpx))
        {
            return Err(stored.error());
        }
        let proposal = SectionStructureProposal::preview(editor, version, format, stored.request())?;
        if proposal.change != stored {
            return Err(stored.error());
        }
        Ok(proposal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::open;

    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

    thread_local! {
        /// Why each refused preview in this test was refused, for the "at least one format" message.
        static REFUSALS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    /// Three body pages, so page 1 is an interior page as page hiding requires.
    fn three_pages(format: DocumentFormat) -> Vec<u8> {
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let start = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let version = seed.paste_body(blank, start, start, "onetwothree").unwrap().version;
        let first = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 3 };
        let version = seed.insert_page_break(version, first).unwrap().version;
        let second = TextPosition { paragraph: Paragraph { section: 0, index: 1 }, byte: 3 };
        let version = seed.insert_page_break(version, second).unwrap().version;
        assert_eq!(seed.page_layout(version, 0..1).unwrap().total_pages, 3, "{format:?}: three pages");
        seed.encode_document(version, format).unwrap()
    }

    fn body(format: DocumentFormat, text: &str) -> Vec<u8> {
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let version = seed.paste_body(blank, at, at, text).unwrap().version;
        seed.encode_document(version, format).unwrap()
    }

    /// Records the request, checks the rollback of a failed publication, one undo step,
    /// the stored schema, a refused second replay and a replay on a separate copy.
    /// Returns `None` when this file format refuses the command before any edit.
    fn record_and_replay(
        format: DocumentFormat, bytes: &[u8], request: SectionStructureRequest<'_>,
    ) -> Option<DocumentMacro> {
        let mut editor = open();
        let version = editor.open_document(bytes).unwrap();
        let pristine = editor.encode_document(version, format).unwrap();
        let proposal = match SectionStructureProposal::preview(&editor, version, format, request) {
            Ok(proposal) => proposal,
            Err(error) => {
                REFUSALS.with(|list| list.borrow_mut().push(format!("{format:?}: {error:?}")));
                eprintln!("{format:?}: preview refused: {error:?}");
                assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{format:?}: untouched");
                assert_eq!(editor.encode_document(version, format).unwrap(), pristine, "{format:?}: untouched bytes");
                return None;
            }
        };
        let (before, after) = proposal.review_text();
        assert_ne!(before, after, "{format:?}");
        let rejected = proposal.approve().record(&mut editor, version, |_| Err::<(), &str>("publish")).unwrap();
        assert_eq!(rejected, Err("publish"), "{format:?}");
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{format:?}: rollback keeps history");
        assert_eq!(editor.encode_document(version, format).unwrap(), pristine, "{format:?}: rollback keeps bytes");

        let mut saved = None;
        let edited = SectionStructureProposal::preview(&editor, version, format, request).unwrap().approve()
            .record(&mut editor, version, |recipe| {
                saved = Some(recipe.clone());
                Ok::<(), ()>(())
            }).unwrap().unwrap();
        let recipe = saved.unwrap();
        assert!(recipe.section_structure_recording_label().is_some(), "{format:?}");
        assert!(recipe.recorded_extension_target().is_some(), "{format:?}");
        #[cfg(windows)]
        {
            assert!(recipe.is_valid_recording());
            assert_eq!(recipe.recording_schema(), 40);
            assert!(recipe.manual_exchange_label().is_some());
            let json = serde_json::to_vec(&recipe).unwrap();
            assert_eq!(serde_json::from_slice::<DocumentMacro>(&json).unwrap(), recipe);
        }
        assert!(recipe.preview_recorded_section_structure(&editor, edited, format).is_err(),
            "{format:?}: an already changed target is refused");
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable), "{format:?}: one undo step");
        assert!(recipe.preview_recorded_section_structure(&editor, undone, format).is_ok(),
            "{format:?}: the restored target accepts the recipe again");

        let mut copy = open();
        let source = copy.open_document(bytes).unwrap();
        let stale = recipe.preview_recorded_section_structure(&copy, source, format).unwrap().approve();
        let replayed = recipe.preview_recorded_section_structure(&copy, source, format).unwrap().approve()
            .apply(&mut copy, source).unwrap();
        assert!(stale.apply(&mut copy, replayed).is_err(), "{format:?}: stale approval");
        let reopened = copy.encode_document(replayed, format).unwrap();
        let reopened = copy.open_document(&reopened).unwrap();
        assert!(recipe.preview_recorded_section_structure(&copy, reopened, format).is_err(),
            "{format:?}: the reopened copy keeps the replayed result");
        let (staged, staged_version) = recipe.stage(bytes, &BTreeMap::new()).unwrap();
        assert_ne!(staged.encode_document(staged_version, format).unwrap(), pristine, "{format:?}: staged copy");
        Some(recipe)
    }

    fn require_one(recorded: usize, name: &str) {
        let refused = REFUSALS.with(|list| list.borrow().join("; "));
        assert!(recorded > 0, "{name} must be recordable in at least one file format; refused: {refused}");
    }

    #[test]
    fn g088_page_hide_recipe_records_replays_and_rolls_back() {
        let mut recorded = 0;
        for format in FORMATS {
            // The wrapper hides only an interior page (not the first or last) of an HWPX document.
            let bytes = three_pages(format);
            let flags = PageHideFlags { header: true, page_number: true, ..PageHideFlags::default() };
            let mut probe = open();
            let version = probe.open_document(&bytes).unwrap();
            if probe.preview_page_hide(version, 1).is_ok_and(|plan| plan.flags() == flags) {
                continue;
            }
            let request = SectionStructureRequest::PageHide { page: 1, flags };
            if let Some(recipe) = record_and_replay(format, &bytes, request) {
                recorded += 1;
                assert_eq!(recipe.section_structure_recording_label(), Some("현재 쪽 감추기"));
            }
        }
        require_one(recorded, "page hide");
    }

    #[test]
    fn g088_gradient_recipe_records_replays_and_rolls_back() {
        let mut recorded = 0;
        for format in FORMATS {
            for parity in [None, Some(BackgroundParity::Odd)] {
                let bytes = body(format, "그러데이션 구역");
                let gradient = PageGradient { start: [0xFF, 0xFF, 0xFF], end: [0xDD, 0xEB, 0xF7], angle: 90 };
                let request = SectionStructureRequest::Gradient { section: 0, parity, gradient };
                if let Some(recipe) = record_and_replay(format, &bytes, request) {
                    recorded += 1;
                    assert_eq!(recipe.section_structure_recording_label(), Some("구역 그러데이션 배경"));
                }
            }
            let bytes = body(format, "각도");
            let mut probe = open();
            let version = probe.open_document(&bytes).unwrap();
            let wide = SectionStructureRequest::Gradient {
                section: 0, parity: None, gradient: PageGradient { start: [0; 3], end: [255; 3], angle: 360 },
            };
            assert!(matches!(SectionStructureProposal::preview(&probe, version, format, wide),
                Err(ReplayError::ChangedSectionBackground) | Err(ReplayError::Recipe(_))), "{format:?}: angle 360");
        }
        require_one(recorded, "section gradient");
    }

    #[test]
    fn g088_png_background_recipe_records_replays_and_rolls_back() {
        // The section background takes only an 8-bit RGB PNG; the caption fixture's picture is grayscale.
        let png = include_bytes!("../tests/fixtures/rgb-4x3.png").to_vec();
        let mut recorded = 0;
        for format in FORMATS {
            let bytes = body(format, "배경 그림");
            let request = SectionStructureRequest::PngBackground { section: 0, png: &png };
            if let Some(recipe) = record_and_replay(format, &bytes, request) {
                recorded += 1;
                assert_eq!(recipe.section_structure_recording_label(), Some("구역 첫 쪽 PNG 배경"));
            }
            let mut probe = open();
            let version = probe.open_document(&bytes).unwrap();
            let not_png = SectionStructureRequest::PngBackground { section: 0, png: b"GIF89a" };
            assert!(SectionStructureProposal::preview(&probe, version, format, not_png).is_err(), "{format:?}: not a PNG");
        }
        require_one(recorded, "section PNG background");
    }

    #[test]
    fn g088_section_break_and_merge_recipes_record_replay_and_roll_back() {
        let (mut split_count, mut merge_count) = (0, 0);
        for format in FORMATS {
            let bytes = body(format, "앞 구역 본문뒤 구역 본문");
            let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: "앞 구역 본문".len() };
            let Some(split) = record_and_replay(format, &bytes, SectionStructureRequest::SectionBreak { at }) else { continue };
            split_count += 1;
            assert_eq!(split.recorded_extension_target(), Some(RecordedTarget::Position(at)));
            let next = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
            assert_eq!(split.structure_caret_after(), Some(next), "{format:?}: the caret moves to the new section");

            // A different paragraph text changes the split fingerprint, so the recipe is refused.
            let other = body(format, "다른 본문 내용입니다");
            let mut copy = open();
            let version = copy.open_document(&other).unwrap();
            assert!(split.preview_recorded_section_structure(&copy, version, format).is_err(), "{format:?}");

            let (mut staged, staged_version) = split.stage(&bytes, &BTreeMap::new()).unwrap();
            let two = staged.encode_document(staged_version, format).unwrap();
            if let Some(merged) = record_and_replay(format, &two, SectionStructureRequest::SectionMerge { right: 1 }) {
                merge_count += 1;
                assert_eq!(merged.section_structure_recording_label(), Some("앞 구역과 합치기"));
                let first = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
                assert_eq!(merged.structure_caret_after(), Some(first), "{format:?}: the caret moves to the kept section");
            }
            let first = SectionStructureRequest::SectionMerge { right: 0 };
            let probe = staged.open_document(&two).unwrap();
            assert!(SectionStructureProposal::preview(&staged, probe, format, first).is_err(), "{format:?}: no section before the first");
        }
        require_one(split_count, "section split");
        require_one(merge_count, "section merge");
    }

    #[test]
    fn g088_page_number_recipe_records_replays_and_rolls_back() {
        let mut recorded = 0;
        for format in FORMATS {
            let bytes = body(format, "쪽 번호를 넣을 문단");
            let anchor = Paragraph { section: 0, index: 0 };
            let request = SectionStructureRequest::PageNumber { anchor, location: crate::PageNumberLocation::BottomCenter };
            let Some(recipe) = record_and_replay(format, &bytes, request) else { continue };
            recorded += 1;
            let other = if format == DocumentFormat::Hwp { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
            let mut copy = open();
            let version = copy.open_document(&bytes).unwrap();
            assert!(matches!(recipe.preview_recorded_section_structure(&copy, version, other),
                Err(ReplayError::ChangedPageNumber)), "{format:?}: the other file format needs its own recording");
        }
        require_one(recorded, "page number position");
    }

    #[test]
    fn g088_structure_codes_round_trip() {
        for bits in 0..64 {
            assert_eq!(decode_flags(bits).map(encode_flags), Some(bits));
        }
        assert_eq!(decode_flags(64), None);
        for parity in [None, Some(BackgroundParity::Odd), Some(BackgroundParity::Even)] {
            assert_eq!(decode_parity(encode_parity(parity)), Some(parity));
        }
        assert_eq!(decode_parity(3), None);
        for location in [crate::PageNumberLocation::TopCenter, crate::PageNumberLocation::BottomCenter] {
            assert_eq!(location_from_code(location_code(location)), Some(location));
        }
        assert_eq!(location_from_code(0), None);
        assert_eq!(location_from_code(11), None);
    }
}
