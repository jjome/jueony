//! NR-23 2차: 쪽 번호·쪽 감추기·그러데이션·PNG 배경·구역 나누기와 합치기(G088),
//! 표 셀 병합·나누기·중첩 표 셀 문구·수식(N038) 반복 작업의 입력 해석과 검토.
//!
//! 기록은 현재 캐럿의 문단·쪽·구역·표 셀과 입력한 값을 대상으로 한다. 재생은 기록된 대상과 기준값을
//! 다시 확인하므로 캐럿 위치와 관계없이 같은 문서 상태에서만 검토가 만들어진다.
use super::*;
use jueony_editor_native::macro_replay::{NestedObjectRequest, SectionStructureRequest};
use jueony_editor_native::{PageEquation, PageGradient, PageHideFlags, PageNumberLocation, TableSpanEdit};

const INVALID: Refusal = "입력 형식을 확인하세요.";
const REFUSED: Refusal = "현재 대상에서 이 명령을 기록할 수 없습니다. 값이 이미 같거나 지원하지 않는 대상입니다.";
const CHANGED: Refusal = "기록한 대상과 현재 문서가 다릅니다. 기록 당시의 문단·구역·표와 값을 확인하세요.";

const HIDE_WORDS: [&str; 6] = ["머리말", "꼬리말", "바탕쪽", "테두리", "채우기", "쪽번호"];

/// `위` or `아래` selects the centered top or bottom page number.
pub(super) fn parse_page_number(input: &str) -> Option<PageNumberLocation> {
    match input.trim() {
        "위" => Some(PageNumberLocation::TopCenter),
        "아래" => Some(PageNumberLocation::BottomCenter),
        _ => None,
    }
}

/// The listed decorations are hidden on the page. `없음` shows them all.
pub(super) fn parse_hide_flags(input: &str) -> Option<PageHideFlags> {
    let mut flags = PageHideFlags::default();
    if input.trim() == "없음" {
        return Some(flags);
    }
    let mut any = false;
    for token in tokens(input) {
        any = true;
        let slot = match token {
            "머리말" => &mut flags.header,
            "꼬리말" => &mut flags.footer,
            "바탕쪽" => &mut flags.master_page,
            "테두리" => &mut flags.border,
            "채우기" => &mut flags.fill,
            "쪽번호" => &mut flags.page_number,
            _ => return None,
        };
        *slot = true;
    }
    any.then_some(flags)
}

fn format_hide_flags(flags: PageHideFlags) -> String {
    let hidden = [flags.header, flags.footer, flags.master_page, flags.border, flags.fill, flags.page_number];
    let words: Vec<_> = HIDE_WORDS.iter().zip(hidden).filter(|(_, hidden)| *hidden).map(|(word, _)| *word).collect();
    if words.is_empty() { "없음".to_owned() } else { words.join(" ") }
}

/// `#시작색 #끝색 각도`, optionally followed by `홀수` or `짝수`.
pub(super) fn parse_gradient(input: &str) -> Option<(Option<BackgroundParity>, PageGradient)> {
    let mut parts = tokens(input);
    let start = parse_recipe_color(parts.next()?)??;
    let end = parse_recipe_color(parts.next()?)??;
    let angle = parts.next()?.parse::<u16>().ok().filter(|angle| *angle < 360)?;
    let parity = match parts.next() {
        None => None,
        Some("홀수") => Some(BackgroundParity::Odd),
        Some("짝수") => Some(BackgroundParity::Even),
        Some(_) => return None,
    };
    parts.next().is_none().then_some((parity, PageGradient { start, end, angle }))
}

fn format_gradient(gradient: PageGradient) -> String {
    format!("{} {} {}", format_recipe_color(Some(gradient.start)), format_recipe_color(Some(gradient.end)), gradient.angle)
}

/// `병합 시작행 시작열 끝행 끝열` or `나누기 행 열`, counted from 1.
pub(super) fn parse_span(input: &str) -> Option<TableSpanEdit> {
    let mut parts = tokens(input);
    let word = parts.next()?;
    let mut number = || parts.next()?.parse::<u16>().ok()?.checked_sub(1);
    let edit = match word {
        "병합" => {
            let start = (number()?, number()?);
            let end = (number()?, number()?);
            TableSpanEdit::Merge { start, end }
        }
        "나누기" => TableSpanEdit::Split { cell: (number()?, number()?) },
        _ => return None,
    };
    parts.next().is_none().then_some(edit)
}

/// `찾을 문구 => 바꿀 문구`. Both sides are trimmed and must differ.
pub(super) fn parse_replacement(input: &str) -> Option<(&str, &str)> {
    let (needle, replacement) = input.split_once("=>")?;
    let (needle, replacement) = (needle.trim(), replacement.trim());
    (!needle.is_empty() && needle != replacement).then_some((needle, replacement))
}

impl Preview {
    fn current_page_index(&self) -> Result<u32, Refusal> {
        self.page().map(|page| page.index).ok_or("현재 쪽을 확인할 수 없습니다.")
    }

    fn single_equation(&self, version: DocumentVersion) -> Result<(u32, PageEquation), Refusal> {
        let page = self.current_page_index()?;
        let layout = self.editor.page_layout(version, page..page + 1).map_err(|_| REFUSED)?;
        let equations = layout.pages.into_iter().next().map(|page| page.equations).unwrap_or_default();
        match <[PageEquation; 1]>::try_from(equations) {
            Ok([equation]) => Ok((page, equation)),
            Err(_) => Err("현재 쪽에 본문 수식이 정확히 하나 있어야 합니다."),
        }
    }

    /// NR-23 3차: the rectangle a fill command targets. A clicked plain rectangle wins; otherwise
    /// the current page must paint exactly one plain rectangle or text box.
    fn recipe_rectangle(&self) -> Result<(DocumentVersion, u32, jueony_editor_native::BodyObjectAddress), Refusal> {
        let version = self.version;
        let page = self.current_page_index()?;
        if let Some((rectangle, _)) = self.selected_rectangle() {
            return Ok((version, page, rectangle.owner));
        }
        let layout = self.editor.page_layout(version, page..page + 1).map_err(|_| REFUSED)?;
        let shown = layout.pages.into_iter().next().ok_or(REFUSED)?;
        let mut owners: Vec<_> = shown.basic_rectangle.iter()
            .chain(shown.basic_rectangle_pair.iter().flatten())
            .chain(shown.basic_rectangle_triple.iter().flatten())
            .chain(shown.basic_rectangle_set.iter())
            .map(|rectangle| rectangle.owner)
            .chain(shown.text_boxes.iter().map(|text_box| text_box.owner))
            .collect();
        owners.dedup();
        match owners.as_slice() {
            [owner] => Ok((version, page, *owner)),
            [] => Err("현재 쪽에 채우기를 바꿀 사각형이나 글상자가 없습니다."),
            _ => Err("현재 쪽에 사각형이 여럿 있습니다. 바꿀 사각형을 클릭해 고르세요."),
        }
    }

    /// NR-23 3차: the only picture anchored in the body paragraph that holds the caret.
    fn recipe_picture(&self) -> Result<(DocumentVersion, jueony_editor_native::BodyObjectAddress), Refusal> {
        let (version, at) = self.body_insertion().map_err(|_| "인라인 그림이 있는 본문 문단에 선택 없이 커서를 두세요.")?;
        let pictures = self.editor.body_pictures(version, at.paragraph).map_err(|_| REFUSED)?;
        match pictures.as_slice() {
            [owner] => Ok((version, *owner)),
            [] => Err("커서가 있는 문단에 그림이 없습니다."),
            _ => Err("이 문단에 그림이 여러 개 있습니다. 그림이 하나인 문단에서 기록하세요."),
        }
    }

    fn structure_review(&self, version: DocumentVersion, request: SectionStructureRequest<'_>) -> Result<RecipeExtensionReview, Refusal> {
        SectionStructureProposal::preview(&self.editor, version, self.preferred_format(), request)
            .map(RecipeExtensionReview::Structure).map_err(|_| REFUSED)
    }

    fn nested_review(&self, version: DocumentVersion, request: NestedObjectRequest<'_>) -> Result<RecipeExtensionReview, Refusal> {
        NestedObjectProposal::preview(&self.editor, version, self.preferred_format(), request)
            .map(RecipeExtensionReview::NestedObject).map_err(|_| REFUSED)
    }

    /// The current value in the notation the recording prompt accepts, or an empty string.
    pub(super) fn round_two_initial(&self, kind: RecipeExtensionKind) -> String {
        use RecipeExtensionKind as Kind;
        let editor = &self.editor;
        let value = match kind {
            Kind::PageNumber => self.current_page_number_placement().ok().and_then(|(_, _, current)| current)
                .map(|placement| if placement.location == PageNumberLocation::TopCenter { "위" } else { "아래" }.to_owned()),
            Kind::PageHide => self.capture_page_hide().ok().map(|(_, plan)| format_hide_flags(plan.flags())),
            Kind::Gradient => self.recipe_section().ok()
                .and_then(|(version, section)| editor.section_page_gradient(version, section, None).ok().flatten())
                .map(format_gradient),
            Kind::TableSpan => self.recipe_cell().ok()
                .map(|(_, cell)| format!("나누기 {} {}", u32::from(cell.row) + 1, u32::from(cell.column) + 1)),
            Kind::EquationScript => self.recipe_section().ok()
                .and_then(|(version, _)| self.single_equation(version).ok())
                .map(|(_, equation)| equation.script),
            Kind::RectangleFill => self.recipe_rectangle().ok()
                .and_then(|(version, _, owner)| editor.body_rectangle_fill(version, owner).ok())
                .map(format_recipe_color),
            Kind::InlinePicture => self.recipe_picture().ok()
                .and_then(|(version, owner)| editor.inline_picture_size(version, owner).ok())
                .map(|(width, height)| format!("{} {}", width.0, height.0)),
            _ => None,
        };
        value.unwrap_or_default()
    }

    /// Reviews a new round-two command on the current target. Nothing is edited.
    pub(super) fn preview_round_two_record(
        &self, kind: RecipeExtensionKind, input: &str, png: Option<&[u8]>,
    ) -> Result<RecipeExtensionReview, Refusal> {
        use RecipeExtensionKind as Kind;
        const BODY: Refusal = "본문에 선택 없이 커서를 두세요.";
        match kind {
            Kind::PageNumber => {
                let (version, at) = self.body_insertion().map_err(|_| BODY)?;
                let location = parse_page_number(input).ok_or(INVALID)?;
                self.structure_review(version, SectionStructureRequest::PageNumber { anchor: at.paragraph, location })
            }
            Kind::PageHide => {
                let (version, plan) = self.capture_page_hide().map_err(|_| "감출 쪽의 본문에 선택 없이 커서를 두세요.")?;
                let flags = parse_hide_flags(input).ok_or(INVALID)?;
                self.structure_review(version, SectionStructureRequest::PageHide { page: plan.page(), flags })
            }
            Kind::Gradient => {
                let (version, section) = self.recipe_section()?;
                let (parity, gradient) = parse_gradient(input).ok_or(INVALID)?;
                self.structure_review(version, SectionStructureRequest::Gradient { section, parity, gradient })
            }
            Kind::PngBackground => {
                let (version, section) = self.recipe_section()?;
                let png = png.ok_or("배경으로 쓸 PNG 파일을 선택하세요.")?;
                self.structure_review(version, SectionStructureRequest::PngBackground { section, png })
            }
            Kind::SectionBreak => {
                let (version, at) = self.body_insertion().map_err(|_| BODY)?;
                self.structure_review(version, SectionStructureRequest::SectionBreak { at })
            }
            Kind::SectionMerge => {
                let (version, at) = self.body_insertion().map_err(|_| BODY)?;
                self.structure_review(version, SectionStructureRequest::SectionMerge { right: at.paragraph.section })
            }
            Kind::TableSpan => {
                let (version, cell) = self.recipe_cell()?;
                let edit = parse_span(input).ok_or(INVALID)?;
                self.nested_review(version, NestedObjectRequest::TableSpan { table: cell.table, edit })
            }
            Kind::NestedCellText => {
                let (version, _) = self.recipe_section()?;
                let (needle, replacement) = parse_replacement(input).ok_or(INVALID)?;
                let found = self.editor.find_nested_cell_text(version, needle).map_err(|_| REFUSED)?;
                let [found] = <[jueony_editor_native::NestedCellTextMatch; 1]>::try_from(found.matches)
                    .map_err(|_| "중첩 표 셀에서 찾을 문구가 정확히 한 곳에 있어야 합니다.")?;
                let bytes = found.bytes();
                self.nested_review(version, NestedObjectRequest::NestedCellText {
                    address: found.address(), bytes: (bytes.start, bytes.end), replacement,
                })
            }
            Kind::EquationScript => {
                let (version, _) = self.recipe_section()?;
                let (page, equation) = self.single_equation(version)?;
                self.nested_review(version, NestedObjectRequest::Equation { page, owner: equation.owner, script: input })
            }
            Kind::NestedTableSpan => {
                let split = match input.trim() {
                    "병합" => false,
                    "나누기" => true,
                    _ => return Err(INVALID),
                };
                let (path, edit) = self.nested_table_span_request(split)
                    .ok_or("중첩 표 셀 보기에서 병합할 같은 행의 셀 블록이나 나눌 셀을 고르세요.")?;
                let path = path.clone();
                self.nested_review(self.version, NestedObjectRequest::NestedTableSpan { path: &path, edit })
            }
            Kind::RectangleFill => {
                let fill = parse_recipe_color(input).ok_or(INVALID)?;
                let (version, page, owner) = self.recipe_rectangle()?;
                self.nested_review(version, NestedObjectRequest::RectangleFill { page, owner, fill })
            }
            Kind::InlinePicture => {
                let size = parse_recipe_size(input).ok_or(INVALID)?;
                let (version, owner) = self.recipe_picture()?;
                self.nested_review(version, NestedObjectRequest::InlinePicture { owner, size })
            }
            _ => Err(REFUSED),
        }
    }

    /// Reviews a stored round-two recording on its recorded target, or `None` for other recordings.
    pub(super) fn preview_round_two_replay(&self, recipe: &DocumentMacro) -> Option<Result<RecipeExtensionReview, Refusal>> {
        let format = self.preferred_format();
        if recipe.section_structure_recording_label().is_some() {
            return Some(self.body_insertion().map_err(|_| "본문에 선택 없이 커서를 두고 실행하세요.").and_then(|(version, _)| {
                recipe.preview_recorded_section_structure(&self.editor, version, format)
                    .map(RecipeExtensionReview::Structure).map_err(|_| CHANGED)
            }));
        }
        if recipe.nested_object_recording_label() == Some("사각형 채우기") {
            // The recorded page and rectangle are checked again; a clicked rectangle needs no body caret.
            return Some(recipe.preview_recorded_nested_object(&self.editor, self.version, format)
                .map(RecipeExtensionReview::NestedObject).map_err(|_| CHANGED));
        }
        if recipe.nested_object_recording_label().is_some() {
            return Some(self.recipe_section().and_then(|(version, _)| {
                recipe.preview_recorded_nested_object(&self.editor, version, format)
                    .map(RecipeExtensionReview::NestedObject).map_err(|_| CHANGED)
            }));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nr23_round_two_inputs_parse_only_the_documented_notation() {
        assert_eq!(parse_page_number(" 위 "), Some(PageNumberLocation::TopCenter));
        assert_eq!(parse_page_number("아래"), Some(PageNumberLocation::BottomCenter));
        assert_eq!(parse_page_number("가운데"), None);

        let hidden = parse_hide_flags("머리말, 쪽번호").unwrap();
        assert_eq!(hidden, PageHideFlags { header: true, page_number: true, ..PageHideFlags::default() });
        assert_eq!(format_hide_flags(hidden), "머리말 쪽번호");
        assert_eq!(parse_hide_flags(&format_hide_flags(hidden)), Some(hidden));
        assert_eq!(parse_hide_flags("없음"), Some(PageHideFlags::default()));
        assert_eq!(format_hide_flags(PageHideFlags::default()), "없음");
        assert_eq!(parse_hide_flags(""), None);
        assert_eq!(parse_hide_flags("머리말 각주"), None);

        let gradient = PageGradient { start: [0xFF, 0xFF, 0xFF], end: [0xDD, 0xEB, 0xF7], angle: 90 };
        assert_eq!(parse_gradient("#FFFFFF #DDEBF7 90"), Some((None, gradient)));
        assert_eq!(parse_gradient("#FFFFFF, #DDEBF7, 90, 짝수"), Some((Some(BackgroundParity::Even), gradient)));
        assert_eq!(parse_gradient(&format_gradient(gradient)), Some((None, gradient)));
        for invalid in ["#FFFFFF #DDEBF7", "#FFFFFF 없음 90", "#FFFFFF #DDEBF7 360", "#FFFFFF #DDEBF7 90 모두", "#FFFFFF #DDEBF7 90 홀수 1"] {
            assert_eq!(parse_gradient(invalid), None, "{invalid}");
        }

        assert_eq!(parse_span("병합 1 1 1 2"), Some(TableSpanEdit::Merge { start: (0, 0), end: (0, 1) }));
        assert_eq!(parse_span("나누기 2 3"), Some(TableSpanEdit::Split { cell: (1, 2) }));
        for invalid in ["병합 1 1 1", "나누기 0 1", "나누기 1 1 1", "합치기 1 1"] {
            assert_eq!(parse_span(invalid), None, "{invalid}");
        }

        assert_eq!(parse_replacement(" 한 => 漢 "), Some(("한", "漢")));
        assert_eq!(parse_replacement("한 => 한"), None);
        assert_eq!(parse_replacement(" => 漢"), None);
        assert_eq!(parse_replacement("한 漢"), None);
    }
}
