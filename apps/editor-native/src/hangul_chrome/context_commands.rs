//! The lists of the 차트 and 글맵시 tabs, and of the 차트 and 글맵시 buttons of 편집 and 입력. Each is
//! one ribbon button; it opens its commands as a menu with their titles, check marks and
//! availability. The 차트 스타일 gallery is in `gallery_tiles` of `window_ribbon.rs`.

use crate::document_menu::MenuCommand as M;

/// 입력 > 차트.
pub(crate) const CHART_INSERT: &[M] = &[M::InsertChart, M::InsertChartFromTable];
/// 차트 구성 추가: 제목, 축 제목, 값, 눈금선, 범례, 데이터 표, 추세선 and 오차 막대.
pub(crate) const CHART_PARTS: &[M] = &[M::ChartTitle, M::ChartAxisTitles, M::ChartLabels, M::ChartGridLines, M::ChartLegendNone, M::ChartLegendRight,
    M::ChartLegendLeft, M::ChartLegendTop, M::ChartLegendBottom, M::ChartDataTable, M::ChartSeries, M::ChartParts];
/// 차트 레이아웃.
pub(crate) const CHART_LAYOUTS: &[M] = &[M::ChartLayout1, M::ChartLayout2, M::ChartLayout3, M::ChartLayout4, M::ChartLayout5, M::ChartLayout6,
    M::ChartLayout7, M::ChartLayout8, M::ChartDesign];
/// 차트 계열색 바꾸기.
pub(crate) const CHART_COLOURS: &[M] = &[M::ChartColours1, M::ChartColours2, M::ChartColours3, M::ChartColours4, M::ChartColours5, M::ChartColours6,
    M::ChartColours7, M::ChartColours8, M::ChartColours9];
/// 차트 스타일, tile by tile.
pub(crate) const CHART_STYLES: [M; 8] = [M::ChartStyle1, M::ChartStyle2, M::ChartStyle3, M::ChartStyle4, M::ChartStyle5, M::ChartStyle6, M::ChartStyle7,
    M::ChartStyle8];

/// 글맵시's 문단 정렬.
pub(crate) const TEXT_ART_ALIGN: &[M] = &[M::TextArtLeft, M::TextArtCenter, M::TextArtRight, M::TextArtJustify, M::TextArtDistribute];
/// 글맵시's 그림자 모양.
pub(crate) const TEXT_ART_SHADOW: &[M] = &[M::TextArtShadowNone, M::TextArtShadowApart, M::TextArtShadowJoined];
