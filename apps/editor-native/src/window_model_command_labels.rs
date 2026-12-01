//! The action each structured, OpenAI-only model command proposes, for the notices shown when
//! another provider or a model without strict tool support is selected. The match has no
//! wildcard, so a new command has to name its own action (or say it is not OpenAI-only) to
//! compile; it can no longer fall into another command's notice.

use super::*;

impl ModelCommand {
    /// The action of a structured edit that only the OpenAI strict tool path can propose, or
    /// `None` for the other commands.
    pub(super) fn openai_only_action(self) -> Option<&'static str> {
        Some(match self {
            Self::Prompt | Self::LocalPrompt | Self::LocalConnectionCheck | Self::ReadSeed | Self::ReadSeedParagraph
            | Self::ReviewReadParagraph | Self::EditReadParagraph | Self::EditLocalReadParagraph | Self::Rewrite
            | Self::BodyCandidates | Self::ReadSuggestion { .. } | Self::BodyDraft | Self::LayoutAudit
            | Self::LocalLayoutAudit | Self::LocalCombinedLayoutAudit | Self::LocalCellRead | Self::LocalBodyRead
            | Self::CombinedLayoutAudit | Self::WithReference | Self::CitationRewrite | Self::SimpleCellTextWithExcel => {
                return None;
            }
            Self::Bookmark => "점 책갈피",
            Self::BookmarkRename => "점 책갈피 이름 변경",
            Self::BookmarkDelete => "점 책갈피 삭제",
            Self::SplitPrimary => "병합 셀 분할",
            Self::RectangleMerge => "표 사각 범위 병합",
            Self::AssignTitles => "제목 행 지정",
            Self::RepeatTitles => "제목행 반복 변경",
            Self::TableGeometry(_) => "표 열 너비·행 높이",
            Self::TablePageBreak => "표 쪽 나눔 변경",
            Self::JoinTables => "다음 표 붙이기",
            Self::CellAlignment => "셀 문단 가로 정렬",
            Self::CellBold => "셀 글자 서식 변경",
            Self::CellPadding => "셀 안 여백 변경",
            Self::RowHeight => "행 높이 변경",
            Self::CellWidth => "열 너비",
            Self::InsertRepeatedBodyRow | Self::InsertVerticalMergeRow | Self::InsertFirstRepeatedTitleRow
            | Self::InsertLastRepeatedTitleRow | Self::InsertSimpleRow => "빈 행 추가",
            Self::DeleteRepeatedBodyRow => "첫 본문 행 삭제",
            Self::DeleteVerticalMergeRow => "세로 병합 표의 빈 행 삭제",
            Self::DeleteEmptyFirstTitleRow => "첫 빈 제목 행 삭제",
            Self::DeleteEmptyLastTitleRow => "마지막 빈 제목 행 삭제",
            Self::DeleteEmptyRow => "빈 행 삭제",
            Self::DeleteEmptyColumn => "빈 열 삭제",
            Self::InsertSimpleColumn => "빈 열 추가",
            Self::FormulaFill => "수식 채우기",
            Self::StoredSum => "저장 합계 갱신",
            Self::StoredFormulaEdit => "저장 수식 변경",
            Self::CopyFill => "복사 채우기",
            Self::MonthFill | Self::DateIntervalFill => "날짜 채우기",
            Self::SectionTabs => "구역 기본 탭",
            Self::SectionPaper => "구역 용지",
            Self::SectionLayout(_) => "구역 쪽 설정",
            Self::SectionMerge => "구역 합치기",
            Self::RemoveEmptySection => "빈 구역 삭제",
            Self::PageHide => "쪽 감추기",
            Self::SectionBreak => "구역 나누기",
            Self::SectionColumns => "구역 다단",
            Self::PositionedNestedCaption(_) => "중첩 표 캡션",
            Self::NestedCellText => "중첩 표 셀 문구 교체",
            Self::NestedSpan(true) => "중첩 표 병합 셀 나누기",
            Self::NestedSpan(false) => "중첩 표 셀 병합",
            Self::TableRowSplit => "표 행 나누기",
            Self::LineNumbers => "줄 번호",
            Self::SolidBackground => "단색 배경",
            Self::MasterLine { .. } => "바탕쪽",
            Self::HeaderFooterAlignment => "머리말·꼬리말 정렬",
            Self::HeaderFooterBold => "머리말·꼬리말 굵게",
            Self::HeaderFooterCreation(HeaderFooterKind::Header) => "머리말 만들기",
            Self::HeaderFooterCreation(HeaderFooterKind::Footer) => "꼬리말 만들기",
            Self::HeaderFooterDeletion(HeaderFooterKind::Header) => "머리말 삭제",
            Self::HeaderFooterDeletion(HeaderFooterKind::Footer) => "꼬리말 삭제",
            Self::HeaderFooterText => "머리말·꼬리말 치환",
            Self::StyleRename => "스타일 이름 변경",
            Self::StyleCreate => "문단 스타일 생성",
            Self::BlankTable => "빈 표 만들기",
            Self::BodyParagraphInsert => "본문 여러 문단 삽입",
            Self::NextStyle => "다음 문단 스타일",
            Self::ApplyStyle => "기존 문단 스타일 적용",
            Self::BasicListCreate { .. } | Self::ChangeStoredList => "문단 목록",
            Self::BodyWeight => "본문 글자 서식",
            Self::BodyParagraphFormat => "본문 문단 서식",
            Self::ParagraphOutline => "문단 개요 수준",
            Self::NumberingClone => "문단 번호 복제",
            Self::Subdivision { .. } | Self::BoundedSubdivision | Self::ChosenSubdivision => "비병합 셀 분할",
            Self::ReplacePrimary | Self::ReplacePrimaryChar => "병합 셀 문구 교체",
            Self::SimpleCellText => "선택 셀 문구 교체",
        })
    }

    /// The notice when another provider than OpenAI is selected.
    pub(super) fn openai_provider_notice(self) -> String {
        format!("{} 제안에는 OpenAI 모델을 선택하세요.", self.openai_only_action().unwrap_or("이 AI"))
    }

    /// The notice when the OpenAI model lacks strict tool support.
    pub(super) fn openai_strict_model_notice(self) -> String {
        format!("{} 제안에는 OpenAI gpt-4.1-mini 설정이 필요합니다.", self.openai_only_action().unwrap_or("이 AI"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_review::{agent_table_geometry::TableGeometryKind, section_layout::SectionLayoutKind};
    use crate::preview::nested_table_read::NestedCaptionCommand;

    #[test]
    fn every_openai_only_command_names_its_own_action_in_both_notices() {
        type C = ModelCommand;
        use HeaderFooterKind as Kind;
        // Every OpenAI-only structured command, with the words its notices must start with. The
        // commands that used to fall into the point bookmark notice come first.
        let cases = [
            (C::PositionedNestedCaption(NestedCaptionCommand::Replace(None)), "중첩 표 캡션"),
            (C::NestedCellText, "중첩 표 셀 문구 교체"),
            (C::NestedSpan(true), "중첩 표 병합 셀 나누기"),
            (C::NestedSpan(false), "중첩 표 셀 병합"),
            (C::TableRowSplit, "표 행 나누기"),
            (C::SectionPaper, "구역 용지"),
            (C::SectionColumns, "구역 다단"),
            (C::ParagraphOutline, "문단 개요 수준"),
            (C::NumberingClone, "문단 번호 복제"),
            (C::BlankTable, "빈 표 만들기"),
            (C::HeaderFooterCreation(Kind::Header), "머리말 만들기"),
            (C::HeaderFooterCreation(Kind::Footer), "꼬리말 만들기"),
            (C::HeaderFooterDeletion(Kind::Header), "머리말 삭제"),
            (C::HeaderFooterDeletion(Kind::Footer), "꼬리말 삭제"),
            (C::RectangleMerge, "표 사각 범위 병합"),
            (C::AssignTitles, "제목 행 지정"),
            (C::BookmarkRename, "점 책갈피 이름 변경"),
            (C::BookmarkDelete, "점 책갈피 삭제"),
            (C::CopyFill, "복사 채우기"),
            (C::StoredFormulaEdit, "저장 수식 변경"),
            (C::Bookmark, "점 책갈피"),
            (C::SplitPrimary, "병합 셀 분할"),
            (C::RepeatTitles, "제목행 반복 변경"),
            (C::TableGeometry(TableGeometryKind::EqualColumns), "표 열 너비·행 높이"),
            (C::TablePageBreak, "표 쪽 나눔 변경"),
            (C::JoinTables, "다음 표 붙이기"),
            (C::CellAlignment, "셀 문단 가로 정렬"),
            (C::CellBold, "셀 글자 서식 변경"),
            (C::CellPadding, "셀 안 여백 변경"),
            (C::RowHeight, "행 높이 변경"),
            (C::CellWidth, "열 너비"),
            (C::InsertSimpleRow, "빈 행 추가"),
            (C::InsertRepeatedBodyRow, "빈 행 추가"),
            (C::InsertVerticalMergeRow, "빈 행 추가"),
            (C::InsertFirstRepeatedTitleRow, "빈 행 추가"),
            (C::InsertLastRepeatedTitleRow, "빈 행 추가"),
            (C::DeleteRepeatedBodyRow, "첫 본문 행 삭제"),
            (C::DeleteVerticalMergeRow, "세로 병합 표의 빈 행 삭제"),
            (C::DeleteEmptyFirstTitleRow, "첫 빈 제목 행 삭제"),
            (C::DeleteEmptyLastTitleRow, "마지막 빈 제목 행 삭제"),
            (C::DeleteEmptyRow, "빈 행 삭제"),
            (C::DeleteEmptyColumn, "빈 열 삭제"),
            (C::InsertSimpleColumn, "빈 열 추가"),
            (C::FormulaFill, "수식 채우기"),
            (C::StoredSum, "저장 합계 갱신"),
            (C::MonthFill, "날짜 채우기"),
            (C::DateIntervalFill, "날짜 채우기"),
            (C::SectionTabs, "구역 기본 탭"),
            (C::SectionLayout(SectionLayoutKind::PageBorder), "구역 쪽 설정"),
            (C::SectionMerge, "구역 합치기"),
            (C::RemoveEmptySection, "빈 구역 삭제"),
            (C::PageHide, "쪽 감추기"),
            (C::SectionBreak, "구역 나누기"),
            (C::LineNumbers, "줄 번호"),
            (C::SolidBackground, "단색 배경"),
            (C::MasterLine { delete: false }, "바탕쪽"),
            (C::HeaderFooterAlignment, "머리말·꼬리말 정렬"),
            (C::HeaderFooterBold, "머리말·꼬리말 굵게"),
            (C::HeaderFooterText, "머리말·꼬리말 치환"),
            (C::StyleRename, "스타일 이름 변경"),
            (C::StyleCreate, "문단 스타일 생성"),
            (C::BodyParagraphInsert, "본문 여러 문단 삽입"),
            (C::NextStyle, "다음 문단 스타일"),
            (C::ApplyStyle, "기존 문단 스타일 적용"),
            (C::BasicListCreate { bullet: true }, "문단 목록"),
            (C::ChangeStoredList, "문단 목록"),
            (C::BodyWeight, "본문 글자 서식"),
            (C::BodyParagraphFormat, "본문 문단 서식"),
            (C::Subdivision { rows: 1, columns: 3 }, "비병합 셀 분할"),
            (C::BoundedSubdivision, "비병합 셀 분할"),
            (C::ChosenSubdivision, "비병합 셀 분할"),
            (C::ReplacePrimary, "병합 셀 문구 교체"),
            (C::ReplacePrimaryChar, "병합 셀 문구 교체"),
            (C::SimpleCellText, "선택 셀 문구 교체"),
        ];
        for (command, action) in cases {
            assert_eq!(command.openai_only_action(), Some(action), "{command:?}");
            assert_eq!(command.openai_provider_notice(), format!("{action} 제안에는 OpenAI 모델을 선택하세요."));
            assert_eq!(command.openai_strict_model_notice(), format!("{action} 제안에는 OpenAI gpt-4.1-mini 설정이 필요합니다."));
            // Only the bookmark commands may speak of a bookmark.
            let bookmark = matches!(command, C::Bookmark | C::BookmarkRename | C::BookmarkDelete);
            assert_eq!(command.openai_provider_notice().contains("책갈피"), bookmark, "{command:?}");
        }
        // Reads, chats, rewrites and other free-text requests are not OpenAI-only structured edits.
        for command in [
            C::Prompt, C::LocalPrompt, C::LocalConnectionCheck, C::ReadSeed, C::ReadSeedParagraph, C::ReviewReadParagraph,
            C::EditReadParagraph, C::EditLocalReadParagraph, C::Rewrite, C::BodyCandidates, C::ReadSuggestion { retry: false },
            C::BodyDraft, C::LayoutAudit, C::LocalLayoutAudit, C::LocalCombinedLayoutAudit, C::LocalCellRead, C::LocalBodyRead,
            C::CombinedLayoutAudit, C::WithReference, C::CitationRewrite, C::SimpleCellTextWithExcel,
        ] {
            assert_eq!(command.openai_only_action(), None, "{command:?}");
        }
    }
}
