# NR-12 표 구조·계산 구현 기록 · N007 · N009 · N010

2026-12-01 · 브랜치 `claude/nr12-table-ops-2f2f62` (기준 `e9481b385`) · **구현만 반영, 빌드·실행 검증 전**

이 세션은 계획에 따라 Cargo 빌드·테스트와 Windows 실행을 하지 않았다. 아래 시험은 작성만 했고 합본 빌드에서 처음 실행한다. 체크리스트 상태는 바꾸지 않았다.

## 공통 기반: 병합 셀이 격자를 정확히 채운 표

새 엔진 모듈 `table_rows/span_grid.rs`가 표를 다음 조건으로 판정한다(`grid_tracks`).

- 한 구역·한 쪽 본문 표이고 앵커 문단에 다른 내용이 없다. 행 128·열 64 이하이다.
- 모든 열 너비와 행 높이를 병합되지 않은 셀이 하나의 값으로 증언하고, 그 합이 표 프레임 너비·높이와 같다.
- 병합 셀의 너비·높이가 걸친 트랙의 합과 같고, 셀들이 겹침 없이 격자 전체를 덮는다.
- 보호·양식·필드·머리 행·캡션·쪽 나눔·반복 제목·잠금·크기 보호·중첩 컨트롤이 없다.
- 렌더된 모든 셀이 저장 트랙 위에 정확히 놓인다(`rendered_grid_frame`).

높이·너비를 추측하지 않는다. 조건을 벗어나면 변경 없이 거절한다.

## N007 병합 포함 행/열 추가·삭제 — 부분 구현

커밋 `8a75fcc21`

### 사용자 동작

- **병합 표에 빈 행 추가.** 표 메뉴 위/아래 행 추가(`InsertRowAbove`/`InsertRowBelow`)와 AI 빈 행 추가(1645, `RowInsertion::BelowSelection`)가 기존 단순 포트에서 거절되면, 위 조건의 병합 표에서 빈 행을 넣는다. 삽입 위치를 지나는 세로 병합은 한 행 늘어나고 내용을 유지한다. 가로 병합 제목 행 아래·위·맨 끝 삽입도 지원한다. HWP·HWPX 모두 된다.
- **병합 표의 빈 행 삭제.** AI 빈 행 삭제(1651, `RowDeletion::Empty`)가 같은 방식으로 병합 표의 빈 행을 지운다. 삭제 행을 지나는 세로 병합은 한 행 줄고 내용을 유지한다. 맨 아래 행과 내용 있는 행은 거절한다. 엔진·공개 API에는 내용 있는 행 삭제(`empty_only: false`)도 있으며 병합 대표 셀의 문단은 남는다.
- **HWP 병합 표의 열 추가·삭제.** 표 메뉴 왼쪽/오른쪽 열 추가가 단순 포트에서 거절되면 HWP 병합 표에 빈 열을 넣는다. 삽입 위치를 지나는 가로 병합은 한 열 넓어진다. 공개 API에 빈 열 삭제가 있다.
- AI 승인 화면에 "병합 셀 구조 유지 · 세로 병합 한 행 늘어남/줄어듦"을 덧붙인다.

### 검증 방식(코드)

변경 전에 독립적으로 기대 모델을 계산한다(행·열 이동, 병합 span·크기 증감, 새 빈 셀의 서식 원본). 엔진 편집 결과의 셀 레코드 다이제스트, 표 메타데이터, 표 밖 구역 다이제스트·다른 구역·자원이 기대와 같아야 한다. 표 원점·너비 또는 높이 이외 배치가 바뀌면 거절한다. HWP는 저장본을 다시 열어 같은 트랙과 프레임, 쪽 투영을 비교하고, HWPX는 기존 `verify_hwpx_table_geometry`로 재열기 대조한다. 실패하면 원자 편집이 원복한다. 기존 단순·반복 제목·정확 세로 병합 경로는 그대로 먼저 시도한다.

### 바꾼 파일

- 엔진: `engine/rhwp-wrap/src/rhwp/table_rows/span_grid.rs`(신규), `engine/rhwp-wrap/src/rhwp/table_columns/span_grid.rs`(신규), `table_rows.rs`·`table_columns.rs`(모듈 선언 한 줄씩), `engine/rhwp-wrap/src/lib.rs`(`SpanGridEdit`, `Document::edit_span_grid`)
- 앱 계층: `domain/model.rs`(`MergedTableEdit`), `lib.rs`(내보내기), `contracts.rs`, `adapters/rhwp_wrap.rs`, `domain/services/editing.rs`, `host.rs`, `jueony.rs`(`Jueony::edit_merged_table_grid`)
- 연결: `agent_simple_row.rs`, `agent_empty_row_delete.rs`, `preview.rs`(`insert_table_row`, `insert_table_column`)

### 합본 실행 표적

- 래퍼 `table_rows::span_grid::tests`: `n007_span_grid_row_insert_extends_crossing_merge_and_reverses_in_both_formats`, `n007_span_grid_row_insert_below_horizontal_title_and_append_keep_merges`, `n007_span_grid_row_delete_shrinks_merge_and_keeps_its_text`, `n007_span_grid_rejections_leave_the_document_unchanged`
- 래퍼 `table_columns::span_grid::tests`: `n007_span_grid_hwp_column_insert_extends_title_merge_and_reverses`, `n007_span_grid_column_edits_reject_hwpx_and_keep_its_bytes`
- 편집기 통합 `tests/native_merged_table_grid.rs`: `n007_title_merge_survives_row_insert_and_blank_row_delete_in_both_formats`, `n007_vertical_merge_grows_and_shrinks_with_a_crossing_row_in_both_formats`, `n007_hwp_column_insert_extends_title_merge_and_hwpx_is_refused_unchanged`
- 회귀: 기존 `native_openai_n007_*`, `agent_simple_column::n007_a036_hwp_no_trailing_body_strict_preflight`, `native_table_spans`, `table_rows::tests` 전체

### 남은 것과 이유

- **HWPX 병합 표의 일반 열 편집**은 거절을 유지한다. 저장 시 생존 셀 문단 ID를 보존해야 하는데 고정 엔진의 ID 보존 저장 함수(`serialize_hwpx_with_bound_disjoint_column_ids`)는 2×2·2×3 왼쪽 세로 병합만 받는다. 엔진 패치가 필요하다. HWP5 출처 표시가 있는 변환 HWPX의 기존 거절도 그대로다.
- **병합 표 행·열의 전용 AI 메뉴와 실제 Win32 시험**은 만들지 않았다. 기존 1645·1651 메뉴가 병합 표에서도 동작하게만 연결했다. 열 추가 AI(1646)·빈 열 삭제 AI(1652)는 병합 표용 연결을 하지 않았다.
- 다쪽 병합 표, 반복 제목과 병합이 함께 있는 표, 병합 셀 안쪽에 행을 넣어 병합을 쪼개는 동작은 범위 밖이다.
- 앱 통합 시험은 `set_table_cell_size`로 행 높이를 한 줄보다 크게 맞춰 저장 트랙과 렌더 트랙을 일치시킨다. 이 전제가 고정 엔진에서 성립하는지는 합본 실행에서 확인해야 한다.
- 한글 2024 대조(쪽 경계·셀 간격): **외부 환경 필요**.

## N009 표 계산식 Agent 편집·갱신 — 부분 구현

커밋 `69d8b9c15`, 메뉴 문구 `96a49e188`

### 사용자 동작

- AI 저장 합계 갱신(1845)이 HWPX에서 **선택한 수식 셀 자체**의 저장 수식을 갱신한다. 이전에는 선택 셀 왼쪽의 수식만 대상으로 했다. 선택 셀에 수식이 없으면 기존처럼 왼쪽 셀을 쓴다.
- 대상 수식이 **직접 참조 AVERAGE**여도 같은 승인·사본 검증 경로로 갱신한다. 사본 검증과 재열기 대조를 SUM 전용 조회에서 직접 수식 조회(`preview_stored_direct_formula_refresh`)로 바꿨다. 적용은 기존 `apply_stored_sum_refresh`가 수식 ID·식·저장값·계산값 일치를 다시 확인한다.
- HWP는 기존 왼쪽 셀 SUM 갱신 사본 저장을 그대로 쓴다.
- 메뉴 1845의 이름을 "OpenAI 선택 또는 왼쪽 셀의 저장 수식 갱신 제안…"으로 바꿨다.

### 바꾼 파일

`apps/editor-native/src/preview_table_calculation.rs`, `document_menu.rs`(문구 한 줄)

### 합본 실행 표적

- 편집기 통합 `tests/native_stored_formula_refresh.rs`: `n009_direct_average_refresh_matches_a_disposable_copy_and_reopens`
- 회귀: `native_openai_n009_stored_sum_refresh_uses_a_local_plan`(기존 왼쪽 셀 경로), `native_table_overflow_keeps_calculation_and_formula_dialogs_open`

### 남은 것과 이유

- AI가 **새 수식 식이나 표시 형식을 제안해 바꾸는 편집**(1918의 AI 판)은 만들지 않았다. 응답 슬롯에 식·형식 문자열을 받는 새 OpenAI 도구 스키마와 메뉴가 필요하다.
- 선택 셀 갱신과 AVERAGE에 대한 Win32 와이어 시나리오는 추가하지 않았다.
- 일반 HWP 수식 갱신과 여러 쪽 분할 표는 기존 보호를 유지한다. 한글 2024 계산 결과 대조: **외부 환경 필요**.

## N010 날짜·수식 자동 채우기 — 부분 구현

커밋 `cd296fb58`(병합 표 옆 채우기), `3a8ee4589`(같은 값 채우기)

### 사용자 동작

- 병합 셀이 있는 표에서 **병합되지 않은 셀만으로 이루어진 직사각형**에 날짜 채우기(하루·한 주·한 달·1년·사용자 간격)와 정수 채우기를 한 번의 편집으로 적용한다. 수동 메뉴와 AI 날짜 채우기(1824·1841) 모두 해당한다. 기준 셀이나 대상이 병합 셀이면 변경 없이 거절한다.
- 일직선 날짜·정수 채우기는 병합 표에서도 엔진이 이미 받았으나 AI 날짜 채우기가 병합 표를 일괄 거절했다. 이제 같은 쪽·같은 표이면 받는다.
- AI 날짜 채우기 사본 검증에 병합 셀 영역의 위치·크기 불변 대조를 더했다.
- **같은 값(고정값) 채우기.** 표 편집 메뉴와 셀 블록 빠른 메뉴에 "같은 값 채우기…"(메뉴 ID 2240)를 추가했다. 행·열 선택은 시작 셀의 글자를 나머지 셀에, 직사각형은 각 행 왼쪽 셀의 글자를 그 행의 나머지 셀에 한 번의 편집으로 복사한다. 미리보기 확인 창, 단일 Undo, 같은 값이면 변경 없음을 기존 채우기 흐름과 같이 쓴다. 기준 셀은 한 문단·제어 문자 없는 1–1000자 글자여야 하고 보호된 대상·병합 셀·잠긴 표는 거절한다. 병합 표에서도 병합되지 않은 셀에는 적용된다. 공개 API는 `Jueony::preview_table_copies`와 `TableValueEdit::FillCopies`(결과 `TableValueOutcome::CopiesFilled`)다.

### 검증 방식(코드)

`fill_grid_page`는 평면 표에는 기존 검사를, 병합 표에는 위 격자 조건과 렌더 트랙 대조를 쓴다. 채운 뒤 쪽 수, 표 쪽 위치, 저장 트랙과 렌더 트랙이 그대로여야 한다. 수식 채우기(저장 수식·계산값)는 병합 표에서 참조 해석이 달라 기존 평면 표 제한을 유지한다.

### 바꾼 파일

- 엔진: `engine/rhwp-wrap/src/rhwp/table_fill.rs`, `table_dates.rs`, `table_integers.rs`, `table_rows/span_grid.rs`(시험), `engine/rhwp-wrap/src/lib.rs`(`preview_table_copies`, `fill_table_copies`)
- 앱: `preview_month_fill_agent.rs`, `preview.rs`(`TableFillKind::Copies`), `domain/model.rs`, `contracts.rs`, `adapters/rhwp_wrap.rs`, `domain/services/editing.rs`, `host.rs`, `jueony.rs`
- 메뉴: `document_menu.rs`(명령·항목·사용 가능 판정), `window.rs`(분기 한 줄, 기존 채우기 창의 제목·간격 분기), `window_quick_menu.rs`, `hangul_command_map.rs`(84행 표 자동 채우기 목록·설명)

### 합본 실행 표적

- 래퍼: `table_rows::span_grid::tests::n010_date_grid_fills_unmerged_cells_beside_merges_in_both_formats`
- 편집기 통합 `tests/native_merged_table_fill.rs`: `n010_date_grid_below_a_merged_title_fills_once_and_reopens_in_both_formats`, `n010_integer_grid_and_date_line_beside_a_merged_title_in_both_formats`
- 편집기 통합 `tests/native_table_copies.rs`: `n010_fixed_value_line_and_rectangle_copies_are_single_edits_in_both_formats`, `n010_fixed_value_copy_beside_a_merged_title_refuses_the_title_in_both_formats`
- 회귀: `native_openai_n010_*` 네 개, `native_n010_date_grid_menu_round_trips_both_formats`, `table_dates`·`table_fill`·`table_integers` 모듈 시험, `document_menu`의 메뉴 ID 중복 시험, `hangul_command_map::n019_*`, `window_hangul_shortcuts_test::n019_quick_menu_and_edit_menu_follow_body_cell_and_block_state_in_both_formats`

### 남은 것과 이유

- 같은 값 채우기의 실제 Win32 메뉴 시험과 AI 제안 경로는 만들지 않았다.
- **중첩 표**와 **병합 대표 셀 자체**를 대상으로 하는 채우기는 범위 밖이다.
- 병합 표 날짜 채우기의 AI Win32 와이어 시나리오는 추가하지 않았다. 기존 네 와이어 시험이 평면 표 회귀를 맡는다.
- 한글 2024 대조: **외부 환경 필요**.

## 통합 때 겹칠 수 있는 공유 파일

같은 값 채우기 전에 통합 브랜치 `claude/native-integration-20261201`(`449666f82`)를 합쳤고, 그 위에서 허브 파일을 최소한으로 고쳤다. 아래는 메서드·분기 하나를 추가하거나 한 함수 안을 고친 곳이다.

- `apps/editor-native/src/window.rs` — 메뉴 분기 한 줄, `run_table_fill_with_interval`의 두 `match`에 `Copies` 분기
- `apps/editor-native/src/document_menu.rs` — `FillTableCopies = 2240`, 메뉴 항목 한 줄, 사용 가능 판정 한 줄, 1845 문구
- `apps/editor-native/src/window_quick_menu.rs`, `hangul_command_map.rs` — 한 줄씩
- `apps/editor-native/src/jueony.rs`, `host.rs`, `contracts.rs`, `adapters/rhwp_wrap.rs`, `domain/services/editing.rs`, `domain/model.rs`, `lib.rs` — 각 한두 블록 추가
- `apps/editor-native/src/preview.rs` — `insert_table_row`, `insert_table_column` 본문과 `TableFillKind`·채우기 미리보기·적용 분기
- `apps/editor-native/src/agent_simple_row.rs`, `agent_empty_row_delete.rs`, `preview_month_fill_agent.rs`, `preview_table_calculation.rs`
- `engine/rhwp-wrap/src/lib.rs`(타입 하나, 메서드 세 개), `rhwp/table_rows.rs`·`table_columns.rs`(모듈 선언), `rhwp/table_fill.rs`, `table_dates.rs`, `table_integers.rs`
