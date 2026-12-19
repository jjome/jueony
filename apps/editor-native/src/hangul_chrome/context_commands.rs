//! The commands of the 차트 and 글맵시 tabs, and of the 입력 tab's 차트 and 글맵시 buttons.
//!
//! Each list is one ribbon button. To fill a tab, put its commands (`MenuCommand`, titled in
//! `document_menu`) in the list: the button opens them as a menu with their titles, check marks
//! and availability. A button whose list is empty is left out of its tab, and greyed in 입력. The 차트
//! 스타일 gallery takes its tiles from `gallery_tiles` in `window_ribbon.rs` and runs the pressed one
//! in `run_tile` there. Both tabs show themselves while a chart or a text art object is chosen.

use crate::document_menu::MenuCommand as M;

/// 입력 > 차트.
pub(crate) const CHART_INSERT: &[M] = &[M::InsertChart];
/// 차트 종류 변경.
pub(crate) const CHART_KINDS: &[M] = &[];
/// 차트 구성 추가: 제목, 범례, 축, 눈금선, 자료점 이름.
pub(crate) const CHART_PARTS: &[M] = &[];
/// 차트 레이아웃.
pub(crate) const CHART_LAYOUTS: &[M] = &[];
/// 차트 계열색 바꾸기.
pub(crate) const CHART_COLOURS: &[M] = &[];
/// 차트 데이터 편집, 행/열 전환, 차트 변환.
pub(crate) const CHART_DATA: &[M] = &[];
/// 선택 영역 서식, 도형·글자 속성.
pub(crate) const CHART_FORMAT: &[M] = &[];

/// 입력 > 글맵시.
pub(crate) const TEXT_ART_INSERT: &[M] = &[];
/// 내용 편집, 글맵시 속성.
pub(crate) const TEXT_ART_EDIT: &[M] = &[];
/// 글맵시 모양.
pub(crate) const TEXT_ART_SHAPES: &[M] = &[];
/// 문단 정렬.
pub(crate) const TEXT_ART_ALIGN: &[M] = &[];
/// 글맵시 채우기와 윤곽선.
pub(crate) const TEXT_ART_FILL: &[M] = &[];
