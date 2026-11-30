//! NR-23 G088·N038: 활성 문서에서 구역·쪽·바탕쪽·표·개체 반복 작업을 검토하고 적용한다.
//!
//! 기록할 때는 현재 구역, 캐럿이 있는 표 셀 또는 캐럿 문단의 개체를 대상으로 삼는다.
//! 재생할 때는 저장된 기록이 같은 대상과 기록 당시의 값을 가리키는지 다시 확인한다.
use super::*;
use jueony_editor_native::macro_replay::{
    MasterLineCreationProposal, SectionPageBorderProposal, SectionParityBackgroundProposal, TableObjectProposal,
    TableObjectRequest, TableObjectTarget,
};
use jueony_editor_native::macro_replay::{NestedObjectProposal, SectionStructureProposal};
use jueony_editor_native::macro_store::MacroStoreError;
use jueony_editor_native::{
    BackgroundParity, BodyObjectAddress, BodyObjectStory, PageBorderPages, SectionPageBorderPolicy,
};

#[path = "preview_recipe_round_two.rs"]
mod round_two;

type Refusal = &'static str;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RecipeExtensionKind {
    PageBorder,
    OddBackground,
    EvenBackground,
    MasterLine,
    CellFill,
    CellPadding,
    CellSize,
    TableOuterMargin,
    TableDefaultPadding,
    TextBoxText,
    CaptionText,
    PageNumber,
    PageHide,
    Gradient,
    PngBackground,
    SectionBreak,
    SectionMerge,
    TableSpan,
    NestedCellText,
    EquationScript,
    NestedTableSpan,
    RectangleFill,
    InlinePicture,
}

/// The commands offered when a definition has no recording yet, in menu order.
pub(crate) const RECIPE_EXTENSION_KINDS: [(RecipeExtensionKind, &str); 23] = [
    (RecipeExtensionKind::PageBorder, "구역 쪽 테두리 표시 범위"),
    (RecipeExtensionKind::OddBackground, "구역 홀수 쪽 배경"),
    (RecipeExtensionKind::EvenBackground, "구역 짝수 쪽 배경"),
    (RecipeExtensionKind::Gradient, "구역 그러데이션 배경"),
    (RecipeExtensionKind::PngBackground, "구역 첫 쪽 PNG 배경"),
    (RecipeExtensionKind::MasterLine, "바탕쪽 한 줄 새로 만들기"),
    (RecipeExtensionKind::PageNumber, "쪽 번호 위치"),
    (RecipeExtensionKind::PageHide, "현재 쪽 감추기"),
    (RecipeExtensionKind::SectionBreak, "캐럿 위치에서 구역 나누기"),
    (RecipeExtensionKind::SectionMerge, "현재 구역을 앞 구역과 합치기"),
    (RecipeExtensionKind::CellFill, "표 셀 배경"),
    (RecipeExtensionKind::CellPadding, "표 셀 안 여백"),
    (RecipeExtensionKind::CellSize, "표 셀 크기"),
    (RecipeExtensionKind::TableOuterMargin, "표 바깥 여백"),
    (RecipeExtensionKind::TableDefaultPadding, "표 기본 안 여백"),
    (RecipeExtensionKind::TableSpan, "표 셀 병합·나누기"),
    (RecipeExtensionKind::NestedCellText, "중첩 표 셀 문구 바꾸기"),
    (RecipeExtensionKind::NestedTableSpan, "중첩 표 셀 병합·나누기"),
    (RecipeExtensionKind::TextBoxText, "글상자 문단"),
    (RecipeExtensionKind::CaptionText, "개체 캡션 문단"),
    (RecipeExtensionKind::EquationScript, "현재 쪽 수식 바꾸기"),
    (RecipeExtensionKind::RectangleFill, "사각형·글상자 채우기"),
    (RecipeExtensionKind::InlinePicture, "문단 그림 크기 (PNG·JPEG·BMP·TIFF)"),
];

impl RecipeExtensionKind {
    /// The input notation shown above the value box.
    pub(crate) fn prompt(self) -> &'static str {
        match self {
            Self::PageBorder => "모든쪽 · 첫쪽만 · 첫쪽제외 중 하나, 이어서 머리말포함/머리말제외, 꼬리말포함/꼬리말제외",
            Self::OddBackground | Self::EvenBackground | Self::CellFill => "#RRGGBB 또는 없음",
            Self::MasterLine => "현재 구역의 양쪽 공통 바탕쪽에 넣을 한 줄",
            Self::CellPadding => "왼쪽 오른쪽 위 아래 (HWPUNIT), 표 기본값은 기본",
            Self::CellSize => "너비 높이 (HWPUNIT)",
            Self::TableOuterMargin | Self::TableDefaultPadding => "왼쪽 오른쪽 위 아래 (HWPUNIT)",
            Self::TextBoxText | Self::CaptionText => "첫 문단을 바꿀 한 줄 (다른 문단은 '문단 2: 바꿀 한 줄'처럼 1부터 번호를 붙임)",
            Self::PageNumber => "위 또는 아래 (쪽 가운데)",
            Self::PageHide => "감출 항목: 머리말 꼬리말 바탕쪽 테두리 채우기 쪽번호 (없음은 모두 표시)",
            Self::Gradient => "#시작색 #끝색 각도(0–359), 홀수 또는 짝수를 덧붙이면 해당 쪽만",
            Self::TableSpan => "병합 시작행 시작열 끝행 끝열, 또는 나누기 행 열 (1부터)",
            Self::NestedCellText => "찾을 문구 => 바꿀 문구 (중첩 표 셀에서 한 곳만 일치해야 함)",
            Self::EquationScript => "현재 쪽의 수식 하나에 넣을 스크립트",
            Self::NestedTableSpan => "병합 또는 나누기 (중첩 표 셀 보기에서 같은 행의 셀 블록이나 나눌 셀을 먼저 고름)",
            Self::RectangleFill => "#RRGGBB 또는 없음 (클릭해 고른 사각형, 고르지 않으면 현재 쪽의 사각형·글상자 하나)",
            Self::InlinePicture => "너비 높이 (HWPUNIT, 커서가 있는 문단의 인라인 그림 하나)",
            Self::PngBackground | Self::SectionBreak | Self::SectionMerge => "",
        }
    }

    /// Whether the window asks for a typed value before the review.
    pub(crate) fn needs_input(self) -> bool {
        !matches!(self, Self::PngBackground | Self::SectionBreak | Self::SectionMerge)
    }

    /// Whether the window asks for a PNG file before the review.
    pub(crate) fn needs_png(self) -> bool {
        self == Self::PngBackground
    }

    fn is_round_two(self) -> bool {
        matches!(self, Self::PageNumber | Self::PageHide | Self::Gradient | Self::PngBackground | Self::SectionBreak
            | Self::SectionMerge | Self::TableSpan | Self::NestedCellText | Self::EquationScript | Self::NestedTableSpan
            | Self::RectangleFill | Self::InlinePicture)
    }
}

fn tokens(input: &str) -> impl Iterator<Item = &str> {
    input.split(|ch: char| ch == ',' || ch.is_whitespace()).filter(|token| !token.is_empty())
}

/// `#RRGGBB` is a solid color and `없음` removes it.
pub(crate) fn parse_recipe_color(input: &str) -> Option<Option<[u8; 3]>> {
    let text = input.trim();
    if text == "없음" {
        return Some(None);
    }
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |index: usize| u8::from_str_radix(&hex[index..index + 2], 16).ok();
    Some(Some([channel(0)?, channel(2)?, channel(4)?]))
}

fn format_recipe_color(color: Option<[u8; 3]>) -> String {
    color.map_or_else(|| "없음".to_owned(), |[red, green, blue]| format!("#{red:02X}{green:02X}{blue:02X}"))
}

/// Four HWPUNIT values ordered left, right, top, bottom.
pub(crate) fn parse_recipe_margins(input: &str) -> Option<[i16; 4]> {
    let mut values = [0i16; 4];
    let mut parts = tokens(input);
    for value in &mut values {
        *value = parts.next()?.parse().ok()?;
    }
    parts.next().is_none().then_some(values)
}

/// Four cell margins, or `기본` to inherit the table default again.
pub(crate) fn parse_recipe_padding(input: &str) -> Option<Option<[i16; 4]>> {
    if input.trim() == "기본" {
        return Some(None);
    }
    parse_recipe_margins(input).map(Some)
}

/// A cell width and height in HWPUNIT.
const MAX_OBJECT_PARAGRAPH: usize = 64;

/// NR-23 4차: `문단 N: 문구` targets the Nth paragraph (from 1) of a text box or caption.
/// Any other text replaces the first paragraph. A paragraph number out of range is refused.
pub(crate) fn parse_object_text(input: &str) -> Option<(usize, &str)> {
    if let Some((number, text)) = input.strip_prefix("문단 ").and_then(|rest| rest.split_once(':')) {
        if let Ok(number) = number.trim().parse::<usize>() {
            if !(1..=MAX_OBJECT_PARAGRAPH).contains(&number) {
                return None;
            }
            return Some((number - 1, text.strip_prefix(' ').unwrap_or(text)));
        }
    }
    Some((0, input))
}

pub(crate) fn parse_recipe_size(input: &str) -> Option<(PageLength, PageLength)> {
    let mut parts = input.split(|ch: char| matches!(ch, ',' | 'x' | 'X' | '×') || ch.is_whitespace())
        .filter(|token| !token.is_empty());
    let width = parts.next()?.parse::<u32>().ok()?;
    let height = parts.next()?.parse::<u32>().ok()?;
    parts.next().is_none().then_some((PageLength(width), PageLength(height)))
}

/// The displayed pages are required. Header and footer words apply to every parity slot.
pub(crate) fn parse_recipe_border(input: &str, current: SectionPageBorderPolicy) -> Option<SectionPageBorderPolicy> {
    let mut policy = current;
    let mut pages = None;
    for token in tokens(input) {
        match token {
            "모든쪽" => pages = Some(PageBorderPages::All),
            "첫쪽만" => pages = Some(PageBorderPages::FirstOnly),
            "첫쪽제외" => pages = Some(PageBorderPages::ExceptFirst),
            "머리말포함" | "머리말제외" => {
                let header = token == "머리말포함";
                policy.both.header = header;
                policy.odd.header = header;
                policy.even.header = header;
            }
            "꼬리말포함" | "꼬리말제외" => {
                let footer = token == "꼬리말포함";
                policy.both.footer = footer;
                policy.odd.footer = footer;
                policy.even.footer = footer;
            }
            _ => return None,
        }
    }
    policy.pages = pages?;
    Some(policy)
}

fn format_recipe_border(policy: SectionPageBorderPolicy) -> String {
    let pages = match policy.pages {
        PageBorderPages::All => "모든쪽",
        PageBorderPages::FirstOnly => "첫쪽만",
        PageBorderPages::ExceptFirst => "첫쪽제외",
    };
    format!(
        "{pages} {} {}",
        if policy.both.header { "머리말포함" } else { "머리말제외" },
        if policy.both.footer { "꼬리말포함" } else { "꼬리말제외" },
    )
}

/// A reviewed command that has not been applied yet.
pub(crate) enum RecipeExtensionReview {
    Border(SectionPageBorderProposal),
    Parity(SectionParityBackgroundProposal),
    Master(MasterLineCreationProposal),
    TableObject(TableObjectProposal),
    Structure(SectionStructureProposal),
    NestedObject(NestedObjectProposal),
}

impl RecipeExtensionReview {
    pub(crate) fn review_text(&self) -> (String, String) {
        match self {
            Self::Border(proposal) => proposal.review_text(),
            Self::Parity(proposal) => proposal.review_text(),
            Self::Master(proposal) => proposal.review_text(),
            Self::TableObject(proposal) => proposal.review_text(),
            Self::Structure(proposal) => proposal.review_text(),
            Self::NestedObject(proposal) => proposal.review_text(),
        }
    }
}

impl Preview {
    fn recipe_section(&self) -> Result<(DocumentVersion, usize), Refusal> {
        let (version, section, _) = self.current_page_setup()
            .map_err(|_| "구역을 확인할 수 있는 본문이나 표 셀에 커서를 두세요.")?;
        Ok((version, section))
    }

    fn recipe_cell(&self) -> Result<(DocumentVersion, CellParagraph), Refusal> {
        self.current_table_row_break_macro().map_err(|_| "편집할 표의 셀 첫 문단에 커서를 두세요.")
    }

    fn recipe_master_section(&self) -> Result<(DocumentVersion, usize), Refusal> {
        let (version, at) = self.body_insertion().map_err(|_| "바탕쪽을 만들 구역의 본문에 커서를 두세요.")?;
        Ok((version, at.paragraph.section))
    }

    /// Finds the object in the caret's paragraph. A recorded owner must still be there.
    fn recipe_object(
        &self, story: BodyObjectStory, recorded: Option<BodyObjectAddress>,
    ) -> Result<(DocumentVersion, BodyObjectAddress), Refusal> {
        let (version, at) = self.body_insertion().map_err(|_| "글상자나 캡션이 놓인 본문 문단에 커서를 두세요.")?;
        let owners = self.editor.body_object_owners(version, at.paragraph, story)
            .map_err(|_| "이 문단의 개체를 읽을 수 없습니다.")?;
        match (recorded, owners.as_slice()) {
            (Some(owner), _) if owners.contains(&owner) => Ok((version, owner)),
            (None, [owner]) => Ok((version, *owner)),
            (None, []) | (Some(_), _) => Err("커서가 있는 문단에서 대상 글상자나 캡션을 찾을 수 없습니다."),
            (None, _) => Err("이 문단에 대상 개체가 여러 개 있습니다. 개체가 하나인 문단에서 기록하세요."),
        }
    }

    /// The current value in the notation the recording prompt accepts, or an empty string.
    pub(crate) fn recipe_extension_initial(&self, kind: RecipeExtensionKind) -> String {
        use RecipeExtensionKind as Kind;
        if kind.is_round_two() {
            return self.round_two_initial(kind);
        }
        let editor = &self.editor;
        let units = |values: [i16; 4]| values.map(|value| value.to_string()).join(" ");
        let value = match kind {
            Kind::PageBorder => self.recipe_section().ok()
                .and_then(|(version, section)| editor.section_page_border_policy(version, section).ok())
                .map(format_recipe_border),
            Kind::OddBackground | Kind::EvenBackground => self.recipe_section().ok()
                .and_then(|(version, section)| {
                    let parity = if kind == Kind::OddBackground { BackgroundParity::Odd } else { BackgroundParity::Even };
                    editor.section_parity_background(version, section, parity).ok()
                })
                .map(format_recipe_color),
            Kind::MasterLine => None,
            Kind::CellFill => self.recipe_cell().ok()
                .and_then(|(version, cell)| editor.cell_fill(version, cell).ok())
                .map(format_recipe_color),
            Kind::CellPadding => self.recipe_cell().ok()
                .and_then(|(version, cell)| editor.table_cell_padding(version, cell).ok())
                .map(|padding| units(if padding.custom { padding.stored } else { padding.table_default })),
            Kind::CellSize => self.recipe_cell().ok()
                .and_then(|(version, cell)| editor.table_cell_size(version, cell).ok())
                .map(|(width, height)| format!("{} {}", width.0, height.0)),
            Kind::TableOuterMargin => self.recipe_cell().ok()
                .and_then(|(version, cell)| editor.table_outer_margin(version, cell.table).ok())
                .map(units),
            Kind::TableDefaultPadding => self.recipe_cell().ok()
                .and_then(|(version, cell)| editor.table_default_padding(version, cell.table).ok())
                .map(units),
            Kind::TextBoxText | Kind::CaptionText => {
                let story = if kind == Kind::TextBoxText { BodyObjectStory::TextBox } else { BodyObjectStory::Caption };
                self.recipe_object(story, None).ok().and_then(|(version, owner)| {
                    editor.body_object_text(version, owner, story, 0).ok().map(str::to_owned)
                })
            }
            _ => None,
        };
        value.unwrap_or_default()
    }

    /// Reviews a new command on the current target. Nothing is edited.
    /// `png` holds the approved file bytes for the PNG background command.
    pub(crate) fn preview_recipe_extension_record(
        &self, kind: RecipeExtensionKind, input: &str, png: Option<&[u8]>,
    ) -> Result<RecipeExtensionReview, Refusal> {
        use RecipeExtensionKind as Kind;
        const INVALID: Refusal = "입력 형식을 확인하세요.";
        const REFUSED: Refusal = "현재 대상에서 이 명령을 기록할 수 없습니다. 값이 이미 같거나 지원하지 않는 대상입니다.";
        if kind.is_round_two() {
            return self.preview_round_two_record(kind, input, png);
        }
        let format = self.preferred_format();
        let editor = &self.editor;
        Ok(match kind {
            Kind::PageBorder => {
                let (version, section) = self.recipe_section()?;
                let current = editor.section_page_border_policy(version, section).map_err(|_| REFUSED)?;
                let after = parse_recipe_border(input, current).ok_or(INVALID)?;
                RecipeExtensionReview::Border(
                    SectionPageBorderProposal::preview(editor, version, section, after).map_err(|_| REFUSED)?,
                )
            }
            Kind::OddBackground | Kind::EvenBackground => {
                let (version, section) = self.recipe_section()?;
                let parity = if kind == Kind::OddBackground { BackgroundParity::Odd } else { BackgroundParity::Even };
                let color = parse_recipe_color(input).ok_or(INVALID)?;
                RecipeExtensionReview::Parity(
                    SectionParityBackgroundProposal::preview(editor, version, section, parity, color).map_err(|_| REFUSED)?,
                )
            }
            Kind::MasterLine => {
                let (version, section) = self.recipe_master_section()?;
                RecipeExtensionReview::Master(
                    MasterLineCreationProposal::preview(editor, version, section, format, input).map_err(|_| REFUSED)?,
                )
            }
            Kind::CellFill | Kind::CellPadding | Kind::CellSize | Kind::TableOuterMargin | Kind::TableDefaultPadding => {
                let (version, cell) = self.recipe_cell()?;
                let request = match kind {
                    Kind::CellFill => TableObjectRequest::CellFill { cell, color: parse_recipe_color(input).ok_or(INVALID)? },
                    Kind::CellPadding =>
                        TableObjectRequest::CellPadding { cell, padding: parse_recipe_padding(input).ok_or(INVALID)? },
                    Kind::CellSize => TableObjectRequest::CellSize { cell, size: parse_recipe_size(input).ok_or(INVALID)? },
                    _ => TableObjectRequest::TableMargins {
                        cell, inner: kind == Kind::TableDefaultPadding,
                        margins: parse_recipe_margins(input).ok_or(INVALID)?,
                    },
                };
                RecipeExtensionReview::TableObject(
                    TableObjectProposal::preview(editor, version, format, request).map_err(|_| REFUSED)?,
                )
            }
            Kind::TextBoxText | Kind::CaptionText => {
                let story = if kind == Kind::TextBoxText { BodyObjectStory::TextBox } else { BodyObjectStory::Caption };
                let (paragraph, text) = parse_object_text(input).ok_or(INVALID)?;
                let (version, owner) = self.recipe_object(story, None)?;
                let request = TableObjectRequest::ObjectText { owner, story, paragraph, text };
                RecipeExtensionReview::TableObject(
                    TableObjectProposal::preview(editor, version, format, request).map_err(|_| REFUSED)?,
                )
            }
            _ => return Err(REFUSED),
        })
    }

    /// Reviews a stored recording on the current target. Nothing is edited.
    pub(crate) fn preview_recipe_extension_replay(&self, recipe: &DocumentMacro) -> Result<RecipeExtensionReview, Refusal> {
        const CHANGED: Refusal = "기록한 대상과 현재 대상이 다릅니다. 같은 구역·셀·개체와 기록 당시의 값을 확인하세요.";
        let format = self.preferred_format();
        let editor = &self.editor;
        if let Some(review) = self.preview_round_two_replay(recipe) {
            return review;
        }
        if recipe.is_section_page_border_recording() {
            let (version, section) = self.recipe_section()?;
            return recipe.preview_section_page_border_at_selected_section(editor, version, section)
                .map(RecipeExtensionReview::Border).map_err(|_| CHANGED);
        }
        if recipe.is_section_parity_background_recording() {
            let (version, section) = self.recipe_section()?;
            return recipe.preview_section_parity_background_at_selected_section(editor, version, section)
                .map(RecipeExtensionReview::Parity).map_err(|_| CHANGED);
        }
        if recipe.is_master_line_creation_recording() {
            let (version, section) = self.recipe_master_section()?;
            return recipe.preview_recorded_master_line_creation(editor, version, section, format)
                .map(RecipeExtensionReview::Master).map_err(|_| CHANGED);
        }
        if let Some((owner, story, _)) = recipe.recorded_object_text_target() {
            let (version, owner) = self.recipe_object(story, Some(owner))?;
            return recipe.preview_recorded_table_object(editor, version, format, TableObjectTarget::Object(owner))
                .map(RecipeExtensionReview::TableObject).map_err(|_| CHANGED);
        }
        if recipe.table_object_recording_label().is_some() {
            let (version, cell) = self.recipe_cell()?;
            return recipe.preview_recorded_table_object(editor, version, format, TableObjectTarget::Cell(cell))
                .map(RecipeExtensionReview::TableObject).map_err(|_| CHANGED);
        }
        Err("이 정의의 업무 기록은 구역·쪽·표·개체 명령이 아닙니다. 해당 기록의 실행 단추를 사용하세요.")
    }

    /// Applies the approved review. With `publish`, the recording is published in the same edit
    /// transaction and a failed publication leaves the document and its history unchanged.
    pub(crate) fn apply_recipe_extension(
        &mut self, review: RecipeExtensionReview,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), MacroStoreError>>,
    ) -> Result<Result<(), MacroStoreError>, ReplayError> {
        let version = self.version;
        let cell_caret = self.cell_focus.map(|focus| focus.caret);
        let cell_target = matches!(&review, RecipeExtensionReview::TableObject(proposal)
            if matches!(proposal.target(), TableObjectTarget::Cell(_)));
        // A split or merge can remove the old caret paragraph, and a span edit can remove the old cell.
        let body_caret = match &review {
            RecipeExtensionReview::Structure(proposal) => proposal.caret_after(),
            RecipeExtensionReview::NestedObject(proposal) => proposal.body_caret(),
            _ => None,
        };
        let span_caret = match &review {
            RecipeExtensionReview::NestedObject(proposal) => proposal.table_caret(),
            _ => None,
        };
        let editor = &mut self.editor;
        let outcome = match (review, publish) {
            (RecipeExtensionReview::Border(proposal), Some(publish)) => proposal.approve().record(editor, version, publish)?,
            (RecipeExtensionReview::Border(proposal), None) => Ok(proposal.approve().apply(editor, version)?),
            (RecipeExtensionReview::Parity(proposal), Some(publish)) => proposal.approve().record(editor, version, publish)?,
            (RecipeExtensionReview::Parity(proposal), None) => Ok(proposal.approve().apply(editor, version)?),
            (RecipeExtensionReview::Master(proposal), publish) => proposal.approve().apply(editor, version, publish)?,
            (RecipeExtensionReview::TableObject(proposal), Some(publish)) =>
                proposal.approve().record(editor, version, publish)?,
            (RecipeExtensionReview::TableObject(proposal), None) => Ok(proposal.approve().apply(editor, version)?),
            (RecipeExtensionReview::Structure(proposal), Some(publish)) => proposal.approve().record(editor, version, publish)?,
            (RecipeExtensionReview::Structure(proposal), None) => Ok(proposal.approve().apply(editor, version)?),
            (RecipeExtensionReview::NestedObject(proposal), Some(publish)) =>
                proposal.approve().record(editor, version, publish)?,
            (RecipeExtensionReview::NestedObject(proposal), None) => Ok(proposal.approve().apply(editor, version)?),
        };
        let updated = match outcome {
            Ok(updated) => updated,
            Err(error) => return Ok(Err(error)),
        };
        self.cancel_pending_input();
        match (body_caret, span_caret, cell_target, cell_caret) {
            // `publish_body_edit` leaves any table cell focus, so the new caret is always a body caret.
            (Some(caret), ..) => self.apply_edit(Ok(EditReceipt { version: updated, caret })),
            (_, Some(caret), _, Some(_)) => self.finish_table_structure(updated, caret, "승인한 표 명령을 적용했습니다."),
            (_, _, true, Some(caret)) => self.finish_table_structure(updated, caret, "승인한 표 명령을 적용했습니다."),
            _ => self.refresh_story_page(updated),
        }
        Ok(Ok(()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::PageBorderInclusion;

    #[test]
    fn nr23_object_text_input_chooses_a_paragraph_only_with_the_documented_prefix() {
        assert_eq!(parse_object_text("새 제목"), Some((0, "새 제목")));
        assert_eq!(parse_object_text("문단 2: 둘째 줄"), Some((1, "둘째 줄")));
        assert_eq!(parse_object_text("문단 3:셋째"), Some((2, "셋째")));
        assert_eq!(parse_object_text("문단 정리: 그대로"), Some((0, "문단 정리: 그대로")));
        assert_eq!(parse_object_text("문단 0: 없음"), None);
        assert_eq!(parse_object_text("문단 65: 너무 뒤"), None);
    }

    #[test]
    fn nr23_recipe_inputs_parse_only_the_documented_notation() {
        assert_eq!(parse_recipe_color(" #ffF2cc "), Some(Some([0xFF, 0xF2, 0xCC])));
        assert_eq!(parse_recipe_color("없음"), Some(None));
        for invalid in ["", "#FFF", "FFF2CC", "#GGF2CC", "#FFF2CC00", "없음 "] {
            let expected = if invalid == "없음 " { Some(None) } else { None };
            assert_eq!(parse_recipe_color(invalid), expected, "{invalid:?}");
        }
        assert_eq!(format_recipe_color(Some([0xFF, 0xF2, 0xCC])), "#FFF2CC");
        assert_eq!(parse_recipe_color(&format_recipe_color(None)), Some(None));

        assert_eq!(parse_recipe_margins("141, 141 0\t283"), Some([141, 141, 0, 283]));
        assert_eq!(parse_recipe_margins("141 141 0"), None);
        assert_eq!(parse_recipe_margins("141 141 0 283 5"), None);
        assert_eq!(parse_recipe_margins("141 141 0 넓게"), None);
        assert_eq!(parse_recipe_padding("기본"), Some(None));
        assert_eq!(parse_recipe_padding("400 500 100 200"), Some(Some([400, 500, 100, 200])));

        assert_eq!(parse_recipe_size("12000 × 3000"), Some((PageLength(12000), PageLength(3000))));
        assert_eq!(parse_recipe_size("12000"), None);
        assert_eq!(parse_recipe_size("-1 3000"), None);
        assert_eq!(parse_recipe_size("1 2 3"), None);
    }

    #[test]
    fn nr23_page_border_input_requires_pages_and_keeps_unspecified_bands() {
        let plain = PageBorderInclusion { header: false, footer: false };
        let current = SectionPageBorderPolicy {
            pages: PageBorderPages::All, both: plain, odd: PageBorderInclusion { header: true, footer: false }, even: plain,
        };
        assert_eq!(parse_recipe_border("첫쪽만", current), Some(SectionPageBorderPolicy { pages: PageBorderPages::FirstOnly, ..current }));
        let included = PageBorderInclusion { header: true, footer: true };
        assert_eq!(parse_recipe_border("첫쪽제외, 머리말포함 꼬리말포함", current), Some(SectionPageBorderPolicy {
            pages: PageBorderPages::ExceptFirst, both: included, odd: included, even: included,
        }));
        assert_eq!(parse_recipe_border("머리말포함", current), None, "the displayed pages are required");
        assert_eq!(parse_recipe_border("모든쪽 테두리", current), None);
        let shown = format_recipe_border(SectionPageBorderPolicy { both: included, ..current });
        assert_eq!(shown, "모든쪽 머리말포함 꼬리말포함");
        assert!(parse_recipe_border(&shown, current).is_some());
        assert_eq!(RECIPE_EXTENSION_KINDS.len(), 23);
        assert!(RECIPE_EXTENSION_KINDS.iter().all(|(kind, label)| !label.is_empty() && kind.prompt().is_empty() != kind.needs_input()));
        let mut kinds: Vec<_> = RECIPE_EXTENSION_KINDS.iter().map(|(kind, _)| format!("{kind:?}")).collect();
        kinds.sort();
        kinds.dedup();
        assert_eq!(kinds.len(), RECIPE_EXTENSION_KINDS.len(), "each command appears once in the menu");
    }
}
