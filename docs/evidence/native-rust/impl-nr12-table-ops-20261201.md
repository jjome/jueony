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

## 2차 구현 (통합 담당 요청 목록)

각 항목 전에 `claude/native-integration-20261201`를 합쳤다. 빌드·테스트는 여전히 실행하지 않았다. 새 메뉴 ID는 2290·2291이다(2240은 1차의 같은 값 채우기). 엔진 패치 하나를 추가했으므로 통합 담당이 준비 엔진 소스를 다시 만들어야 한다.

### N007 — 부분 구현

| 커밋 | 사용자 동작 | 합본 실행 표적 |
| --- | --- | --- |
| `5a63c384e` | **HWPX 병합 표의 일반 열 추가·삭제.** 병합 셀이 격자를 정확히 채운 한 쪽 HWPX 표에서 빈 열을 넣고 지운다. 살아남는 모든 셀 문단의 XML ID를 그대로 두고, 새 빈 셀에는 기존 최대 ID 다음 값을 준다. 같은 형식 저장본을 다시 열어 구역 모델 전체와 배치가 같아야 적용한다. 이후 저장도 모델의 현재 ID로 저장하며, 나중 편집으로 ID가 없는 문단이 생기면 일반 HWPX 저장으로 돌아간다. 패키지에 바인딩되지 않은 부분(HWP5 출처 표시 포함)이 있으면 거절한다. | 래퍼 `table_columns::span_grid::tests::n007_span_grid_hwpx_column_keeps_surviving_paragraph_ids_and_reverses`, `n007_span_grid_hwpx_column_refuses_an_unbound_package_part`, 편집기 `tests/native_merged_table_grid.rs::n007_column_insert_extends_title_merge_and_reverses_in_both_formats` |
| `aad03e8b2` | **병합 표용 열 추가 AI(1646)·빈 열 삭제 AI(1652).** 병합 셀이 있는 표에서 병합되지 않은 셀을 선택하면 같은 승인·사본 검증 경로로 열을 넣거나 빈 열을 지운다. 승인 화면에 병합 유지 문구를 붙인다. 기존 A036·A038 HWP 2×2·2×3 경로가 먼저다. | Win32 `column_wire::native_openai_n007_merged_title_column_insert_and_delete`(양형식, 열 추가→빈 열 삭제→Undo 두 번), 회귀 `n007_a036_hwp_no_trailing_body_strict_preflight`, `native_openai_a038_*` |
| `04cbe13ec` | **반복 제목과 병합이 함께 있는 표.** 반복 제목 행의 병합이 제목/본문 경계를 넘지 않으면 본문 행을 넣고 지운다. 제목 행 편집은 기존 전용 경로에 남기고, 본문은 한 행 이상 남긴다. 반복 제목 설정과 셀 제목 표시는 그대로다. | 래퍼 `table_rows::span_grid::tests::n007_span_grid_repeated_title_table_edits_body_rows_only_in_both_formats` |

엔진 패치: `engine/patches/<z 175개>-n007-span-grid-cell-ids.patch`. `serializer/hwpx/mod.rs`에 `serialize_hwpx_with_bound_table_cell_ids`(셀 주소·문단 순번별 ID를 검사하고 기존 ID 고정 저장 경로를 쓰는 공개 함수)를 추가한다. 기존 함수는 건드리지 않았다. 고정 엔진 사본의 해당 파일에 `git apply --check`로만 적용 가능성을 확인했다.

남은 것과 이유:
- **다쪽 병합 표**: 병합 셀이 쪽 경계에서 잘린 조각의 배치 대조와 반복 제목 투영이 함께 필요하다. 현재 격자 판정은 한 쪽 렌더 트랙만 증명한다.
- **병합 셀 안쪽 행 삽입으로 병합 쪼개기**: 1차 노트에 적은 항목이지만 한글은 병합 셀 안쪽에 행을 넣으면 병합을 늘린다. 이 구현도 그렇게 동작한다. 쪼개는 동작은 한글과 달라 구현하지 않는다.
- 한글 2024 대조: **외부 환경 필요**.

### N009 — 부분 구현

| 커밋 | 사용자 동작 | 합본 실행 표적 |
| --- | --- | --- |
| `bbe1ea93e` | **AI가 저장 수식 식과 표시 형식을 제안(1918의 AI 판).** 새 메뉴 "OpenAI 선택 또는 왼쪽 셀의 저장 수식·표시 형식 변경 제안…"(2290). HWPX에서 선택 셀 또는 왼쪽 셀의 저장 수식을 잡고, 고정 문구와 **현재 수식·형식만** 보낸다. 셀 값은 보내지 않는다. 도구 `edit_stored_table_formula`는 `slot`, `expression`(40자 이하 `=SUM(`·`=AVERAGE(`), `format`(여섯 형식 중 하나)을 받는다. 응답은 문서에서 다시 계산해 승인 화면에 이전·새 수식, 형식, 값을 보이고, 사본 저장·재열기를 거쳐 한 번의 Undo로 적용한다. 같은 수식·형식이나 계산할 수 없는 식은 거절한다. 기존 갱신 AI(1845)와 같은 검토·적용 경로를 쓴다. | Win32 `stored_sum_winhttp_test::native_openai_n009_stored_sum_refresh_uses_a_local_plan`의 새 시나리오 `apply-selected`(수식 셀 자체 선택), `apply-average`(AVERAGE 갱신), `edit`(AI 제안 AVERAGE·소수 한 자리 → 21.0 저장·재열기·Undo/Redo) |

남은 것과 이유:
- 일반 HWP 저장 수식 편집과 여러 쪽 표는 기존 보호를 유지한다.
- 실제 OpenAI 응답 품질: **외부 환경 필요**(실계정).
- 한글 2024 계산 결과 대조: **외부 환경 필요**.

### N010 — 부분 구현

| 커밋 | 사용자 동작 | 합본 실행 표적 |
| --- | --- | --- |
| `d63493ed1` | **같은 값 채우기 AI.** 새 메뉴 "OpenAI 선택 표의 같은 값 채우기 제안…"(2291). 기준 셀 글자를 보내지 않고 고정 문구만 보낸다. 날짜 채우기 AI와 같은 검토 화면(간격 "같은 값 복사")·사본 검증·단일 Undo로 적용한다. **Win32 시험** 세 개를 추가했다. | Win32 `window_tabs_test::native_n010_fixed_value_fill_menu_cancels_applies_and_reopens_both_formats`(수동 메뉴 취소·적용·Undo/Redo·재열기·반복 무변경), `column_wire::native_openai_n010_copy_fill_applies_the_reviewed_values_in_both_formats`(AI 취소·적용·재열기), `column_wire::native_openai_n010_month_fill_beside_a_merged_title_in_both_formats`(병합 제목 아래 2×3 날짜 AI 채우기·병합 영역 불변·Undo) |

남은 것과 이유:
- **중첩 표 채우기**: 채우기 선택(`table_fill_selection`)과 엔진 계획이 최상위 본문 표만 다룬다. 중첩 표 주소(`NestedTableAddress`)로 날짜·정수·같은 값을 계획하고 쓰는 엔진 포트와 선택 경로가 새로 필요하다. 중첩 표 편집 영역은 N006 세션과 겹친다.
- **병합 대표 셀을 기준·대상으로 하는 채우기**: 한 줄 선택이 병합 셀의 여러 칸을 지날 때 값 배치 규칙(한 번만 쓸지, 칸 수만큼 건너뛸지)을 먼저 정해야 한다. 지금은 병합 셀이 끼면 바꾸지 않고 거절한다.
- 한글 2024 대조: **외부 환경 필요**.

### 2차에서 겹칠 수 있는 공유 파일

- `apps/editor-native/src/window.rs`(`ModelCommand`에 `StoredFormulaEdit`, `CopyFill`), `window_model_requests.rs`(명령 목록 세 곳과 요청 분기 두 곳), `window_menu_dispatch.rs`(두 줄), `document_menu.rs`(명령 두 개·항목 두 줄)
- `apps/editor-native/src/model_job.rs`(프롬프트·응답 분기), `model_runtime/openai_bookmark.rs`(도구 두 개), `agent_edit_controller.rs`(`prepare_stored_sum` 한 줄)
- `apps/editor-native/src/preview_table_calculation.rs`, `preview_month_fill_agent.rs`, `agent_simple_column.rs`, `agent_empty_column_delete.rs`
- 시험 파일: `window_agent_simple_column_wire_test.rs`, `window_agent_stored_sum_winhttp_test.rs`, `window_tabs_test.rs`(새 함수 하나)
- 엔진: `rhwp/table_columns.rs`(`HwpxColumnIds`의 `derived`), `rhwp/table_columns/span_grid.rs`, `rhwp/table_rows/span_grid.rs`, `rhwp/table_fill.rs`, `engine/patches/`의 새 패치

### 2차 수정: HWP 병합 표 열 삽입의 EditFailed

통합 담당이 `0a98896ef`에서 래퍼 `n007_span_grid_hwp_column_insert_extends_title_merge_and_reverses`가 `Err(EditFailed)`로 실패함을 알렸다. 새 엔진 패치와는 무관하다(HWP 경로는 일반 HWP 저장을 쓴다). 원인은 고정 엔진의 `insert_table_column_native`·`delete_table_column_native`가 너비가 바뀐 병합 대표 셀(이 시험의 제목 셀)의 문단을 새 너비로 다시 조판해 줄 기록(`line_segs`, `source_line_seg_vertical_pos`)을 바꾸는데, 독립 계획(`Table::insert_column`)에는 그 변경이 없어 셀 다이제스트가 달랐던 것이다. 이제 HWP·HWPX 두 경로 모두 편집 직후 너비가 바뀐 병합 대표 셀의 줄 기록만 실제 결과에서 계획으로 옮기고, 나머지 모든 필드는 그대로 대조한다. 기존 `apply_table_geometry`의 다시 조판한 셀 처리와 같은 규칙이다. 같은 시험과 HWPX 열 시험, 편집기 `n007_column_insert_extends_title_merge_and_reverses_in_both_formats`를 다시 실행하면 된다.

## 3차 구현: N010 중첩 표 채우기 — 부분 구현

커밋 `7c5f90189`. 통합 브랜치를 먼저 합쳤다. 빌드·테스트는 실행하지 않았다.

**엔진 원본 수정과 새 패치는 필요 없었다.** 래퍼가 이미 가진 중첩 경로 해석(`nested_cell::resolve`)과 고정 엔진의 경로별 셀 글자 편집(`insert_text_in_cell_by_path`, `delete_text_in_cell_by_path`)만 사용한다.

### 사용자 동작

- 한 단계 이상 중첩된 표 안에서 셀 블록(F5 블록)을 행·열 또는 직사각형으로 잡으면 편집 메뉴의 **정수 채우기, 날짜 채우기(하루·한 주·한 달·한 해), 같은 값 채우기**가 켜진다. 규칙은 최상위 표와 같다. 행·열은 시작 셀(정수는 앞 두 셀)부터, 직사각형은 각 행의 왼쪽 셀(정수는 왼쪽 두 셀)부터 채운다. 날짜 표기와 정수의 0 채움을 유지한다.
- 미리보기 확인, 한 번의 편집과 단일 Undo, 같은 값이면 무변경은 최상위 채우기와 같은 창 흐름이다. 적용 직전에 같은 문서 판본의 같은 중첩 블록이 그대로 선택돼 있어야 한다.
- 거절하는 경우는 다음과 같다. 병합되거나 보호된 셀이 기준이나 대상이면 거절한다. 문단이 둘 이상이거나 컨트롤이 든 셀도 거절한다. 중첩 표나 그 상위 표가 잠겨 있거나 중첩 표에 크기 보호가 걸려 있어도 거절한다. 200칸을 넘는 블록과 쪽 수가 바뀌는 채우기도 거절한다.

### 바꾼 파일

- 엔진 래퍼: `rhwp/table_fill/nested.rs`(신규, `table_fill.rs`에 모듈 한 줄), `rhwp/table_dates.rs`(`date_series`), `rhwp/table_integers.rs`(`integer_series`), `lib.rs`(`NestedTableFill`, `Document::preview_nested_table_fill`, `Document::fill_nested_table`)
- 앱: `domain/model.rs`(`NestedTableFill`, `TableValueEdit::FillNested`, `TableValueOutcome::NestedFilled`), `lib.rs`(내보내기), `contracts.rs`, `adapters/rhwp_wrap.rs`, `domain/services/editing.rs`, `host.rs`, `jueony.rs`(`Jueony::preview_nested_table_fill`)
- 화면: `preview/nested_table_fill.rs`(신규, `preview.rs`에 모듈 두 줄), `preview.rs`(`TableFillPreview.nested`, `can_fill_table`, `preview_manual_table_fill`, `apply_table_fill` 분기)

### 합본 실행 표적

- 래퍼 `table_fill::nested::tests::n010_nested_date_integer_and_copy_fills_round_trip_both_formats`(3×3 중첩 표에서 월 날짜·정수·같은 값, 반복 무변경, 양형식 재열기, 체크포인트 원복), `n010_nested_fill_rejections_keep_the_document`
- 편집기 `tests/native_nested_table_fill.rs::n010_nested_fixed_value_fill_is_one_edit_that_reopens_in_both_formats`(G132 중첩 표 같은 값 채우기, 날짜 거절, 양형식 재열기, Undo/Redo)
- 회귀: `native_table_fill_modals_cancel_and_apply_in_both_formats`, `native_n010_*`, `native_n010_fixed_value_fill_menu_cancels_applies_and_reopens_both_formats`

### 남은 것과 이유

- **중첩 표의 간격 지정 날짜 채우기(1909)**: 이 메뉴는 간격 입력 전에 최상위 블록만 잡는다(`window_table_commands.rs`). 고정 간격 메뉴 네 개는 중첩 표에서 동작한다.
- **셀 블록 빠른 메뉴**: 빠른 메뉴의 셀 블록 문맥은 최상위 블록만 인정한다(`direct_cell_block_for_size_shortcut`). 중첩 블록에서는 편집 메뉴로만 연다.
- **중첩 표 채우기의 AI 경로**: 날짜·같은 값 채우기 AI는 최상위 블록만 잡는다. 중첩 블록용 승인·사본 검증 대상은 아직 없다.
- **중첩 표 채우기의 Win32 실창 시험**: 중첩 셀 블록을 클릭과 F5로 잡는 시험 도우미가 없어 작성하지 않았다. 공개 API·래퍼 시험이 같은 편집 경로를 덮는다.
- **병합 대표 셀을 기준·대상으로 하는 채우기**: 값 배치 규칙 결정이 필요하다(2차와 같음).
- 한글 2024 대조: **외부 환경 필요**.

## 4차 수정: 통합 시험 실패 세 건

통합 브랜치 `f17014f43`의 래퍼 전체 시험에서 실패한 세 건을 고쳤다. 시험은 이 세션에서 돌리지 않았고 통합 담당이 다시 돌린다.

- **병합 표 열 시험 두 건의 `UnsupportedContent`** (`n007_span_grid_hwp_column_insert_extends_title_merge_and_reverses`, `n007_span_grid_hwpx_column_keeps_surviving_paragraph_ids_and_reverses`): 시험 표가 `create_table_native`로 본문 전체 너비를 차지했다. 같은 너비의 열을 하나 넣으면 표가 쪽 오른쪽 밖으로 나간다. 편집 뒤 배치 확인(`layout_state_for_owners`)이 이를 거절했다. 제품 동작은 맞고 시험 표가 잘못이었다. 시험 표를 6000·7000·8000 HWPUNIT 열로 만들어 열 하나를 더해도 본문 안에 들어가게 했다. 열 너비가 서로 달라서 삽입 열이 밀려난 열의 너비를 복사하는지도 함께 확인한다. 엔진 패치에는 의존하지 않는다.
- **`table_dates.rs`의 `invalid_date_and_out_of_range_series_are_rejected`**: 제품 결함이 아니라 낡은 시험이었다. `248aca21a`는 `2024년 1월 31일 (수)`처럼 한 자리 월·일 한국어 날짜를 일부러 허용했다. 각 값은 시작값의 월·일 자릿수를 이어받는다. 증거 노트 `nr-12-n010-korean-weekday-8ffb019.md`와 171차 실창 실행, 앱 시험(`n010_date_fill_retains_seed_separator_in_both_formats`, `window_tabs_test.rs`의 `2024년 2월 07일 (수)`)이 이 규칙을 요구한다. 그때 래퍼 통합 시험의 거절 목록만 바뀌지 않아 `2024년 2월 29일`과 `2024년 02월 9일`이 거절 대상으로 남았다. 두 값을 정상 계열 시험으로 옮기고 기대값을 적었다. 한 자리 표기에서도 거절해야 할 값(`2024년 2월 30일`, `2023년 2월 29일`, `2024년 002월 29일`, 요일이 틀린 `2024년 2월 9일 (목)`)을 거절 목록에 더했다.

## 5차 수정: HWPX 병합 표 열 시험의 `UnsupportedContent`

통합 `97759b045`에서 HWP 열 시험은 통과했다. HWPX 열 시험 `n007_span_grid_hwpx_column_keeps_surviving_paragraph_ids_and_reverses`만 `UnsupportedContent`로 실패했다.

- **원인**: 시험 문서가 HWP5 변환본이었다. `EngineDocument::create`는 빈 HWP 서식(`saved/blank2010.hwp`)에서 시작해 `source_format = Hwp`가 된다. 이 문서를 `encode(Hwpx)`로 저장하면 고정 엔진이 HWP5 출처 표시 `META-INF/rhwp-hwp5-origin`을 패키지에 넣는다. HWPX 병합 열 경로는 첫 확인(`supports_bound_hwpx_aux`)에서 이 표시를 거절한다. 그래서 ID 보존 저장(`n007-span-grid-cell-ids` 패치)까지 가지 못했다. 지난 수정 전에는 쪽 너비 넘침이 먼저 거절해 이 원인이 가려져 있었다.
- **적용 범위**: 거절은 의도한 동작이다. 이 표시가 있는 HWPX를 저장할 때 엔진은 문단 축 표시값을 쓰고, 빠진 줄 기록을 채우고, 표지를 낮추는 별도 경로를 탄다. 패치의 `serialize_hwpx_with_bound_table_cell_ids`는 그 경로를 거치지 않으므로 순수 XML HWPX만 맡는다. 한글에서 만든 HWPX가 여기에 해당한다.
- **수정**: 래퍼 시험은 `::rhwp::serializer::hwpx::serialize_hwpx`로 시험 표를 순수 XML HWPX로 만들어 연다. 같은 방식을 `n021_native_blank_hwpx_page_number_roundtrip`도 쓴다. 거절 시험은 알 수 없는 패키지 부분이 있는 순수 HWPX와 HWP5 변환 HWPX를 각각 거절하고 바이트를 유지하는지 확인한다. 편집기 시험은 빈 문서에서 만든 HWPX가 늘 변환본이라 HWPX 열 삽입 성공을 만들 수 없다. 그래서 `n007_column_insert_extends_title_merge_and_reverses_hwp_and_refuses_converted_hwpx`로 이름을 바꿨다. HWP는 기존 왕복을 그대로 확인하고, 변환 HWPX는 `Unsupported`와 바이트 유지를 확인한다. 순수 HWPX의 성공 경로는 래퍼 시험이 맡는다.
- **남은 것**: 편집기에서 새로 만들어 HWPX로 저장한 문서(HWP5 변환본)의 병합 표 열 편집은 지금 거절된다. 지원하려면 변환본 저장 경로에 ID 보존을 더하는 엔진 패치가 따로 필요하다. 이 경로의 실제 실행 확인은 통합 담당 시험이 처음이다(이 세션은 시험을 돌리지 않았다).

## 6차 수정: 채우기 메뉴 활성화 시험 두 건

통합 `cb8644793`의 편집기 시험에서 `preview::tests::integer_fill_menu_flow_refuses_rectangles_and_numeric_overflow`(8793행)와 `date_fill_menu_flow_rejects_dates_outside_the_calendar`(8851행)가 실패했다. 두 시험 모두 사각 블록에서 `can_fill_table`이 거짓이어야 한다.

- **원인**: 이 세션의 N010 변경 때문이 아니다. 중첩 표 채우기 선택은 중첩 경로에서만 값을 돌려주므로 최상위 표에는 영향이 없다. 사각 격자 채우기를 연 `d58cbe4cd`(11-29)가 `can_fill_table`에 격자 선택을 모양만으로 더했다. 그래서 11-24의 "사각 블록은 메뉴를 열지 않는다" 계약과 충돌했다. 기준 커밋 `e9481b385`의 `can_fill_table`·`table_fill_grid_selection`·`active_cell_view`·`CellViewResolver::block`과 두 시험 본문은 지금과 같다. 이 세션이 바꾼 것은 중첩 선택 한 줄뿐이다. 따라서 코드 읽기로는 기준에서도 실패했어야 한다. 실행으로는 확인하지 않았다.
- **수정**: 한 줄·한 열 블록은 그대로 모양만 보고 메뉴를 열고, 시작값 오류는 검토 단계에서 알린다. 사각 블록은 행마다 자기 시작값으로 이어 가므로, 사각 전체의 채우기 계획(`preview_manual_table_fill`)이 성공할 때만 메뉴를 연다. 빈 행, 넘치는 수, 달력 밖 날짜가 있는 사각 블록은 메뉴가 꺼진다. 실창 시험의 3×3 격자(행마다 시작값이 있음)는 계속 켜진다. 다른 메뉴 시험은 모두 한 줄 블록이다.
- **영향**: 메뉴를 새로 그릴 때 사각 선택이면 종류별로 엔진 계획을 한 번 읽는다(최대 200칸).

## 7차 수정: 편집기 병합 표 시험 다섯 건의 `Unsupported`

통합 `cb8644793`에서 `tests/native_merged_table_grid.rs` 세 건과 `tests/native_merged_table_fill.rs` 두 건이 첫 편집·미리보기에서 `Unsupported`로 실패했다. 래퍼 N007 시험은 통과했다.

- **원인**: 앱 계층의 사전 검사가 아니라 시험 시료였다. 앱 경로(`jueony` → `host` → `editing` → 어댑터)는 래퍼 결과를 그대로 돌려준다. 편집기로 만든 표는 셀 높이를 안 여백만큼(`pad`) 저장하고, 표 높이는 행마다 1000 HWPUNIT을 더 잡는다(`(pad + 1000) × 행 수`). 여러 행 표에서 `set_table_cell_size`로 행 높이를 바꿔도 엔진(`apply_cell_resize_updates`)은 이 여분을 보존한다. 그리는 쪽(`fit_row_heights_to_common_height`)은 그 여분을 마지막 행에 더한다. 그래서 저장된 행 높이 합과 표 높이가 다르다. 병합 격자 계약(`grid_tracks`)은 이를 크기가 모호한 표로 보고 거절한다. 래퍼 시험은 모델에서 표 높이를 행 합으로 직접 맞추므로 통과했다.
- **수정**: 공용 시료 도우미 `tests/support/merged_grid_fixture.rs::exact_row_heights`를 더했다. 기존 `cell_subdivision_fixture.rs`처럼 저장한 HWPX의 `section0.xml`을 고친다. 행 높이 2400·2600·2800과 병합 셀의 합, 그리고 표 높이를 그 합(7800)으로 적는다. 한글 파일처럼 저장 높이가 그려진 높이와 같게 된다. 두 시험 파일은 이 HWPX를 다시 열어 두 형식으로 저장한 것을 입력으로 쓴다. 단계마다 `unwrap`에 형식과 단계 이름을 남겼다(예: `Hwp insert row 2 under the title`).
- **남은 것(제품)**: 편집기에서 새로 만든 표는 병합 표 행·열 편집과 격자 채우기에서 지금도 거절된다. 표 높이 여분을 행에 확정하는 별도 변경이 필요하다. 한글에서 만든 표는 해당하지 않는다. 시료의 HWP 입력은 HWPX에서 변환한 저장본이다. 그 경로의 실제 통과 여부는 통합 담당 실행으로 확인해야 한다.

## 6차 작업: 편집기에서 새로 만든 병합 표의 행·열 편집과 채우기

7차 수정에서 남긴 제품 빈틈을 메웠다. 새 문서에서 표를 만들고 제목을 병합한 뒤 바로 행·열을 넣고 빼거나 채우기를 쓰는 기본 흐름이다.

### 무엇이 막았나

- 새 표는 셀 높이로 안 여백만 저장하고, 줄 높이는 표 높이에 따로 둔다(`(pad + 1000) × 행 수`). 그리는 쪽은 이 표 높이로 행을 늘린다. 저장된 행 높이가 그려진 행을 말하지 않아 병합 격자 계약(`grid_tracks`·`rendered_grid_frame`)이 거절했다.
- 저장하지 않은 새 문서는 `opened_format`이 없어서 병합 격자 편집이 시작부터 거절됐다.
- 새 표의 HWP 머리(`raw_ctrl_data`)는 아직 봉인(`raw_ctrl_seal`)이 없다. 열 편집의 `reseal_hwp_width`는 봉인을 요구했다.

### 바꾼 것 (`875ba9c3e`)

- **그려진 행 확정** (`table_rows/span_grid.rs::settled_rows`·`with_settled_rows`): 병합 표의 저장 행이 그려진 행과 다를 때만 동작한다. 행마다 병합되지 않은 셀이 그려진 높이를 HWPUNIT으로 읽는다. 행 안의 값이 모두 같아야 하고, 내용이 정한 소수 높이는 아래 정수로 둔다. 그 값을 셀 높이로, 합을 표 높이로 저장한다. 봉인된 HWP 머리는 새 높이로 다시 봉인한다. 저장 뒤 첫 쪽 배치(`layout`)가 이전과 완전히 같아야 한다.
- **한 Undo 단위**: `edit_span_grid`는 행 확정과 행·열 편집을 한 스냅샷 안에서 한다. 어느 단계든 실패하면 문서 전체와 HWPX ID 결속을 되돌린다. 앱의 `record_change`는 엔진 호출 하나를 한 기록으로 남기므로 Undo 한 번에 둘 다 돌아간다.
- **채우기**: 채우기는 글자만 쓰므로 크기를 바꾸지 않는다. `fill_grid_page`와 `apply_table_grid_fill`은 그려진 행으로 읽은 격자(`drawn_grid_tracks`)를 쓴다. 채운 뒤에도 같은 격자로 그려져야 한다. 미리보기도 문서를 바꾸지 않고 같은 판정을 쓴다.
- **새 문서의 증명 형식** (`span_grid_format`): 저장하지 않은 새 문서는 빈 HWP 서식에서 만들어지므로 HWP 같은 형식 저장·재열기로 편집을 증명한다.
- **봉인 없는 HWP 머리**: `reseal_hwp_width`는 봉인이 없는 새 표의 머리를 새 너비로만 맞추고 봉인 없이 둔다. 직렬화기는 봉인이 없으면 raw 머리를 그대로 쓴다. 열린 HWP의 봉인 규칙은 같다.

### 시험 (`da8f8ccdf`)

시료는 제품 명령만으로 만든다(`insert_table_with_width`, `replace_cell_text`, `merge_table_cells`·`edit_table_span`). 크기를 손대지 않는다. 앱 시험은 병합 제목, 삽입 위치, 채울 사각형을 제품의 쪽 배치(`merged_cells`, `table_cells`)에서 고른다.

| 표적 | 확인 |
|---|---|
| 래퍼 `tests/new_merged_table.rs::n007_new_document_merged_table_takes_row_and_column_edits_in_one_step` | 행 확정 뒤 거절된 편집이 확정까지 되돌림, 저장 전 새 문서의 행·열 삽입, 두 형식 재열기, 역삭제 뒤 처음 배치와 같음 |
| 래퍼 `n007_saved_new_table_takes_merged_row_edits_after_reopening_in_both_formats` | 저장한 새 표를 두 형식으로 다시 열어 행 삽입·삭제, HWP 열 삽입. 변환 HWPX의 열 삽입은 거절·바이트 유지 |
| 래퍼 `n010_new_document_merged_table_fills_through_its_drawn_rows` | 날짜·정수 격자 채우기, 셀 배치 유지, 두 형식 재열기 |
| 편집기 `tests/native_new_merged_table.rs` 두 건 | 앱 API로 같은 흐름. Undo 한 번이 행 확정과 삽입을 함께 되돌림, 채우기도 한 번의 Undo |

### 남은 것

- **변환 HWPX의 병합 열 편집**: 새 문서를 HWPX로 저장해 다시 연 파일은 HWP5 출처 표시가 있다. 이 파일의 병합 열 편집은 지금도 거절된다. 저장하지 않은 새 문서에서는 열 편집이 되고, 그 결과를 HWPX로 저장할 수 있다. 행 편집과 채우기는 다시 연 HWPX에서도 된다. 변환 HWPX의 열 편집을 열려면 변환본 저장 경로에 ID 보존을 더하는 엔진 패치가 필요하다.
- **실행 확인**: 이 세션은 빌드·시험을 돌리지 않았다. 저장하지 않은 새 문서를 HWP로 증명하는 경로(HWP 저장·재열기 비교)와 행 확정의 배치 동일성 판정은 통합 담당 실행이 처음이다.
- 한글 2024 대조: **외부 환경 필요**.

### 6차 추가 수정: 편집기 시험 두 건

- **`native_stored_formula_refresh.rs::n009_direct_average_refresh_matches_a_disposable_copy_and_reopens`의 `EngineFailure`** (`cc144ad47`): 고정 엔진의 `commit_formula_plan`은 계산식을 고칠 때뿐 아니라 결과만 갱신할 때도 필드의 매개변수 XML 캐시를 지우고(`raw_parameters_xml = None`) 결과를 다시 조판한다. 래퍼의 `apply_stored_sum_refresh`는 계산식 편집과 AVERAGE 갱신을 같은 형식 HWPX 저장·재열기로 증명한다. 그런데 기대 모델 보정(재열기에서 다시 생기는 캐시, 행 캐시가 없던 셀의 생성된 줄이 HWPX 저장에서 빠지는 것)은 편집에만 적용했다. 그래서 AVERAGE 갱신은 늘 구역 다이제스트 불일치(`EditFailed` → `EngineFailure`)로 끝났다. 이 경로를 실제로 지나는 시험은 이것 하나뿐이었다. 두 보정을 편집과 AVERAGE 갱신 모두에 적용했다. 생성된 줄을 빼는 보정은 기존처럼 두 쪽의 SVG가 같을 때만 받는다. 적용 단계마다 `unwrap`에 단계 이름을 남겼다.
- **`native_table_copies.rs::n010_fixed_value_copy_beside_a_merged_title_refuses_the_title_in_both_formats`의 `Unsupported`**: 시료 단계가 아니라 사각 채우기 자체가 거절됐다. 원인은 7차와 같다. 행 크기를 바꾼 새 표는 표 높이 여분을 지니고, 그리는 쪽은 그 여분을 마지막 행에 더한다. 격자 판정이 이를 거절했다. 6차 작업의 `875ba9c3e`(채우기를 그려진 행으로 읽음)가 이 경로를 고친다. 이 시험은 새 표 경로를 그대로 덮도록 시료를 바꾸지 않았고, 형식과 단계 이름만 남겼다(`a79a3273d`).

### 6차 추가 수정 2: 저장하지 않은 새 문서의 병합 행 삽입 `Unsupported`

통합 `08d01b63b`에서 `native_new_merged_table.rs::n007_new_document_merged_table_inserts_and_deletes_rows_and_columns_as_single_edits`가 첫 행 삽입에서 `Unsupported`로 실패했다. 같은 파일의 채우기 시험은 통과했으므로, 그려진 행 읽기(`settled_rows`)는 새 표에서 동작한다.

- **원인(코드 읽기)**: 새 문서의 증명 형식을 HWP로 두면서 열린 HWP와 같은 증명을 썼다. `reopen_hwp_table_geometry`는 메모리의 구역 모델 전체를 HWP 저장·재열기 모델과 다이제스트로 비교한다. 한 번도 저장하지 않은 새 문서의 모델은 저장본이 읽어 들이는 정규화된 모델이 아니다. 그래서 이 비교는 늘 실패해 `UnsupportedContent`를 냈다. 래퍼 병합 격자 시험은 시료를 먼저 저장·재열기해 이 차이를 만나지 않았다. 열 경로의 HWP 재열기 비교(`record_digest(saved)`, 표 밖 구역 다이제스트)도 같은 이유로 실패했을 것이다.
- **수정** (`d67848ae9`): `opened_format`이 없는 새 문서는 `verify_new_document_save`로 증명한다. HWP로 저장해 다시 열고 다음을 확인한다. 내용 손실 없음, 한 쪽, 모든 셀의 위치·병합·문단 글자가 같음, 저장 격자(`grid_tracks`)가 계획과 같음, 그려진 표 틀이 같음. 열 경로는 다시 연 저장본에서 열 배치 검사(`verify_column_layout`)도 한다. 열린 HWP·HWPX 파일의 증명은 바뀌지 않았다.
- 이 진단은 실행 없이 코드로만 내렸다. 행 확정 단계의 배치 동일성 판정에서 거절되는 경우는 이 수정으로 풀리지 않는다. 다음 실행에서 같은 메시지가 나오면 그 단계를 보면 된다.

## 7차 작업: 변환 HWPX의 병합 열 편집

새 문서를 HWPX로 저장해 다시 연 파일처럼 HWP5 출처 표시(`META-INF/rhwp-hwp5-origin`)가 있는 변환 HWPX에서 병합 열 넣기·빼기를 연다(`78fbf8f9c`).

- **근거**: 변환 패키지는 저장할 때마다 문단 번호를 새로 매긴다. 그래서 ID 보존 열 저장기가 지킬 문단 ID가 없다. 증명은 행 경로처럼 자기 형식 저장과 재열기로 한다. 해당 파일은 HWPX로 저장해 다시 열고 다음을 확인한다: 내용 손실 없음, 한 쪽, 모든 셀의 위치·병합·글자, 저장 격자, 그려진 표 틀, 열 배치. 메모리 쪽 검사(계획한 표와 같음, 표 밖 구역·자원 유지)는 HWP 경로와 같다. HWPX 표에는 HWP 머리가 없어서 너비 재봉인은 건너뛴다.
- **거절 유지**: 출처 표시 말고도 문단을 가리킬 수 있는 패키지 부분이 있으면 거절한다. 예를 들어 `Scripts/*`가 있거나 `settings.xml`·`content.hpf`가 순수 패키지 규칙에 맞지 않는 경우다. ID 결속(`bound_hwpx_body_ids`·`bound_hwpx_column_ids`)이 있는 문서, HWP3 출처 표시도 거절한다. 순수 HWPX는 기존 ID 보존 경로를 그대로 쓴다.
- **정리**: 저장 증명 함수를 `verify_grid_save(core, address, format, tracks, frame)`로 바꿔 새 문서(HWP)와 변환 HWPX(HWPX)가 함께 쓴다. 쓰이지 않게 된 `span_grid_format`은 지웠다. 열 경로는 `ColumnProof`(열린 HWP, 새 문서, 변환 HWPX)로 증명 방식을 고른다.
- **시험** (`44bac5d6d`): 래퍼 `n007_span_grid_converted_hwpx_column_is_proved_by_its_own_save`를 추가했다. 래퍼 거절 시험은 변환 패키지에 `Scripts/references.xml`을 더한 경우로 바꿨다. `tests/new_merged_table.rs`는 다시 연 HWPX의 열 넣기·빼기 성공으로 바꿨다. 편집기 `native_new_merged_table.rs`에 `n007_saved_new_document_merged_table_takes_column_edits_after_reopening_in_both_formats`를 추가했다(두 형식 저장, 재열기, 열 넣기, 같은 형식 저장·재열기, Undo 한 번, 열 빼기). `native_merged_table_grid.rs`의 열 시험은 `n007_column_insert_extends_title_merge_and_reverses_in_both_formats`로 되돌려 두 형식을 모두 편집한다. Win32 `native_n007_hwp_disjoint_column_manual_menu`는 `hwp5-origin.hwpx`의 열 넣기가 이제 한 번의 편집으로 되고 Undo로 돌아오는지 확인한다.
- 빌드·시험은 돌리지 않았다.

### 7차 추가 수정: 래퍼 16회차 실패 세 건

- **`tests/new_merged_table.rs` 두 건의 `ParagraphNotFound`** (`7341e8a0c`): 제품 결함이 아니라 시험 기대가 잘못됐다. `cell_paragraph_text`(`resolve_cell_paragraph` → `unmerged_cell`)는 병합되지 않은 셀만 읽는다. 기대 목록에 병합 제목 `(0, 0)`이 들어 있었다. 목록에서 빼고, 쪽 배치에서 병합 영역과 그 안에 그려진 글자(`일정표🙂`)를 함께 확인한다. 편집기 `native_new_merged_table.rs`의 같은 기대도 뺐다(`cell_paragraph`도 같은 읽기를 쓴다).
- **`n007_span_grid_rejections_leave_the_document_unchanged`의 `Hwp/ambiguous-height`** (`c11c07f16`): 열린 HWP 파일에서 한 셀의 저장 높이가 같은 행의 다른 셀과 1만큼 다른 경우다. 6차의 행 확정(`settled_rows`)은 그려진 높이를 믿고 그 행을 고르게 맞춘 뒤 편집을 받아들였다. 행 확정은 새 표만을 위한 것이다. 새 표는 저장된 셀들이 서로 맞고 표 틀 높이에만 여분이 있다. 그래서 행 확정을 그 경우로 좁혔다. 저장된 셀들이 모든 행·열과 병합 셀 크기에서 서로 맞아야 하고(`stored_tracks(…, exact_height: false)`), 표 높이가 행 합보다 커야 한다. 저장된 셀끼리 어긋나는 모호한 표와 여분이 없는 표는 전처럼 거절한다. 이 경우는 새 문서가 아니라 열린 파일이므로 `verify_new_document_save`와는 관계없다.

## 8차 작업: N009·N010의 병합 구조 범위

`native-rust-migration.csv`의 N009·N010 완료 조건은 셀 주소, 병합 구조, 행 높이, 쪽 경계, 실패 보존이다. 이전 편집기 기록(`docs/table-editing-2026-11-08.md`)은 다음을 요구한다.

- N009: 병합 셀의 가려진 좌표를 참조할 수 있고, 집계 범위 안에서 같은 셀은 한 번 계산한다.
- N010: 여러 행이 한 셀을 공유하면 같은 결과가 나와야 하고, 같은 셀에 대한 충돌은 거절한다. 병합 셀 일부만 선택한 쓰기도 거절한다.

네이티브에 없던 이 두 가지를 구현했다.

- **N010 병합 대상 채우기** (`4794019ac`): 같은 값·날짜·정수 채우기에서 병합 셀은 값을 하나만 받는다. 줄 채우기와 사각 채우기 모두 해당한다. 병합 셀 전체가 선택 안에 있고, 그 셀이 덮는 모든 칸이 같은 값을 계산할 때만 원점에 한 번 쓴다. 일부만 선택했거나 값이 서로 다르면 쓰기 전에 거절해 문서를 바꾸지 않는다(`merged_fill_plan`, `resolve_fill_target`). 시작값은 전처럼 병합되지 않은 셀이어야 한다. 래퍼 `tests/merged_cell_fill.rs` 세 건은 제품 명령으로 만든 3×4 표의 공유 열을 두 형식으로 다시 열어 확인한다. 같은 값 사각형, 날짜 사각형(행이 같으면 기록, 다르면 거절), 정수 사각형, 그리고 같은 값·날짜·정수 줄의 일부 선택 거절이다.
- **N009 병합 셀 참조 계산** (`1809acc4b`): 엔진의 소유 셀 인식 평가(`evaluate_stored_formula`)를 공개하는 패치 `…-n009-owners.patch`를 추가했다(z 234개, 마지막 순서). 병합 셀이 있는 표의 계산은 엔진 계산식 필드와 같은 규칙을 따른다. 가려진 좌표는 그 병합 셀 값을 읽고, 범위와 방향은 병합 셀을 한 번 센다. 전에는 가려진 좌표가 0으로 계산됐다. 평면 표는 기존 평가를 그대로 쓴다. 저장 계산식의 계획 계산도 같은 함수를 쓰므로 엔진의 필드 갱신과 맞는다. 래퍼 `tests/merged_cell_formula.rs`는 `=A3`, `=A3+B3`, `=SUM(A3:B3)`, `=SUM(A2:B3)`, `=AVERAGE(A2:A3)`, `=COUNT(A2:A3)`와 계산 적용·두 형식 재열기·되돌림을 확인한다.

### 남은 것

외부 환경이 필요하지 않지만 이번에 하지 않은 코드 작업이다.

- **화면 선택**: 셀 블록(F5)은 병합 셀이 덮는 칸에 초점을 둘 수 없다. 그래서 병합 셀 아래쪽에서 끝나는 사각형을 메뉴·Agent로 고를 수 없다. 엔진과 공개 API는 지원한다.
- **병합 시작값과 수식 채우기**: 병합 셀을 시작값으로 쓰는 채우기, 병합·중첩 표의 수식 채우기(`fill_table_formulas`는 평면 표만)는 거절을 유지한다.
- **쪽 경계**: 여러 쪽에 걸친 표의 채우기와 저장 계산식 갱신은 거절을 유지한다.
- **N009 저장 계산식**: 일반 HWP 저장 계산식 편집, 병합·중첩 표의 계산식 필드 만들기·편집은 거절을 유지한다.

외부 환경이 필요한 것: 한글 2024 계산 결과·채우기 대조, 실제 OpenAI 계정 응답.

엔진 패치를 하나 더했으므로 통합 담당이 준비된 엔진 원본과 패치 목록 고정값을 다시 만들어야 한다. 빌드·시험은 돌리지 않았다.

## 9차 작업: A051·G098·G122·G123 검증 시험

구현은 끝났지만 통합 실행에서 ID로 찾을 시험이 없던 네 항목에 ID로 시작하는 시험을 더했다. 각 시험은 완료 조건(셀 주소, 병합 구조, 행 높이, 쪽 경계, 실패 시 원본 보존)을 HWP·HWPX 두 형식에서 확인한다. 기존 시료와 도우미를 그대로 썼고 기존 시험 이름은 바꾸지 않았다. 제품 코드는 바꾸지 않았다.

| ID | 새 시험 | 위치 | 확인 |
|---|---|---|---|
| A051 | `a051_division_keeps_addresses_spans_row_height_page_and_source_in_both_formats` | 편집기 `tests/native_cell_subdivision.rs` | 1×3(두 형식)·2×2(HWPX) 분할 뒤 표 틀, 옮겨진 이웃 셀의 주소와 사각형, 새 트랙을 가로지르는 병합 이웃, 조각이 원래 셀을 채움(행 높이·너비), 한 쪽, 첫 조각의 내용, 저장·재열기, 거절(다른 표·1×1)의 무변경과 이력 없음, Undo, 원본 파일. HWP는 행 분할에 위 정렬 셀이 필요해 열 분할만 쓴다. |
| G098 | `g098_crossing_row_edits_follow_the_independent_row_heights_in_both_formats`, `g098_unknown_merged_height_is_refused_and_keeps_the_source_in_both_formats` | 래퍼 `src/rhwp/table_rows.rs` | 세로 병합 안 행 넣기와 역삭제에서 병합 높이가 병합되지 않은 열의 행 높이 합과 같음(독립 기대값), 가려진 칸의 소유 셀, 표 높이, 한 쪽과 표 원점·너비, 재열기, Undo·Redo. 병합 높이가 행 합과 다르면 넣기·지우기 모두 거절하고 바이트·배치를 유지한다. |
| G122 | `g122_display_settings_real_addresses_and_failures_keep_the_source_in_both_formats` | 편집기 `tests/native_table_values.rs` | 정수·소수 1·2자리 × 쉼표 여섯 조합의 미리보기와 적용, 적용마다 한 번의 개정과 Undo, 이웃 셀, 표 틀·셀 사각형·병합 행, 한 쪽, 재열기. `=SUM(ABOVE)`가 대상 셀의 실제 열을 읽음. 0 나누기, 표 밖 참조, 병합 대상의 무변경과 오래된 버전 거절. |
| G123 | `g123_cell_size_target_refuses_stale_selection_and_version_and_round_trips_both_formats` | 편집기 `src/preview.rs` 단위 시험 | 같은 크기 확인은 이력 없음. 대상을 잡은 뒤 다른 셀 선택이나 문서 변경이 있으면 쓰기 전에 `StaleVersion`. 원본 파일 보존. 정상 크기(약 40mm)는 열 전체에 한 번의 편집으로 적용되고, 다른 열과 행 높이는 그대로이며, 한 쪽 유지, Undo·Redo, 같은 형식 재열기. |

빌드·시험은 돌리지 않았다. 실제 Win32 모달·메뉴 시험(`native_table_cell_size_modal_*`, `native_g122_calculation_menu_*`, `native_g098_vertical_rows_*`, `native_openai_a051_*`)은 기존 이름 그대로 남는다.

## 10차 작업: N007·N009·N010·G043·G045·G051·G052 Agent 연결

일곱 항목의 Agent 경로를 연결된 NR-12 항목과 같은 네 단계로 맞췄다. ① 모델 포트 라우터가 넘기는 `StrictToolPort`로 엄격 도구 요청을 보내고 계약 밖 응답(다른 슬롯, 직접 SUM·AVERAGE가 아닌 식)과 다른 요청문을 거절, ② 로컬 캡처와 같은 형식 사본 드라이런(원본 그대로)과 검토 대기열의 구조 단위, ③ 승인 때 재확인(캡처 뒤 문서가 바뀌면 거절하고 바뀐 문서 유지), ④ 한 번의 개정으로 적용하고 Undo 한 번으로 되돌림.

제품 변경은 G045 하나다. Agent 셀 안 여백 요청에서 값을 비우면 선택한 HWPX 셀을 표 기본값으로 되돌리는 검토를 만든다(`prepare_agent_cell_padding_reset`, `CellPaddingReview::prepare_reset`). 사본에서 다른 셀 여백·셀 크기를 확인하고, 여백 방식(셀 지정→표 기본값 상속)과 바뀌는 방향을 구조 단위로 남긴다. 이미 표를 따르는 셀은 거절한다. 나머지 여섯 항목은 경로가 이미 있어 시험만 더했다. 시험은 모두 편집기 `src/preview/nr12_agent_tests.rs`에 있고, 제품 명령으로 만든 문서를 형식별로 저장한 뒤 파일로 열어 쓴다.

| ID | 새 시험 | 확인 |
|---|---|---|
| N007 | `n007_agent_rows_and_columns_beside_a_merged_title_are_reviewed_on_a_copy_and_applied_once_in_both_formats` | 행·열 넣기, 빈 행·열 삭제 도구 네 개. 병합 제목이 있는 표에서 본문 셀 아래 행·오른쪽 열을 넣고 빈 행·열을 다시 지움. 제목 병합 유지, 네 번 Undo로 원래 버전. |
| N009 | `n009_agent_stored_formula_refresh_and_edit_are_reviewed_on_a_copy_and_applied_once` | 저장 합계 갱신 도구와 수식 편집 도구. HWPX에서 원본 값이 바뀐 SUM 갱신(6.00→42.00), 모델 제안으로 `=AVERAGE(A1:A2)`·`%.1f` 변경(21.0). HWP는 기존 사본 저장 흐름이라 이 시험에 넣지 않았다. |
| N010 | `n010_agent_copy_and_month_fills_beside_a_merged_title_are_reviewed_on_a_copy_and_applied_once_in_both_formats` | 같은 값 채우기와 한 달 간격 날짜 채우기 도구. 병합 제목 아래 본문 행을 따라 채우고 제목 병합 유지. |
| G043 | `g043_agent_consecutive_title_rows_are_assigned_with_repeat_on_a_copy_and_applied_once_in_both_formats` | 제목행 지정 도구. 새 표에 연속 제목행 2개·반복·행 단위 나눔 지정. |
| G045 | `g045_agent_cell_padding_sets_four_sides_and_returns_to_the_table_default` | 셀 안 여백 도구. HWPX 네 방향 지정 뒤 표 기본값 복귀, 저장 뒤에도 기본값, HWP 거절. |
| G051 | `g051_agent_rectangle_merge_is_reviewed_on_a_copy_and_applied_once_in_both_formats` | 사각 병합 도구. 창처럼 첫 셀 표시 뒤 맞은편 셀 선택, 네 문단 행 순서, 뒤 본문 유지. |
| G052 | `g052_agent_merge_keeps_another_table_with_words_of_the_same_length_in_both_formats` | 같은 낱말을 가진 두 표에서 첫 표 병합 뒤 다른 표의 낱말·셀 영역·병합 상태 유지. 캡처 뒤 다른 표에 같은 길이 낱말을 쓰면 거절. |

도구 요청은 주입 포트로 확인했다(실제 OpenAI 계정 응답은 외부 환경). 빌드·시험은 돌리지 않았다. 시험용 `RepeatedRowWorkspace::unbound()`(test 전용)를 더했다.

## 11차 작업: Agent 연결 병합 확인과 창 시험

통합 222229d42를 병합한 뒤(빨리 감기) 10차에서 바꾼 것을 공유 파일과 다시 맞춰 봤다. `document_menu.rs`의 메뉴 번호는 겹치지 않고(열거 357개, 번호표 247개 중복 없음), 일곱 항목의 메뉴(`ModelInsertSimpleRow`·`ModelInsertSimpleColumn`·`ModelDeleteEmptyRow`·`ModelDeleteEmptyColumn`·`ModelStoredSum`·`ModelStoredFormulaEdit`·`ModelCopyFill`·`ModelMonthFill`·`ModelAssignTitles`·`ModelCellPadding`·`ModelRectangleMerge`)는 `window_menu_dispatch.rs`에서 그대로 `ModelCommand`로 이어진다. `window_model_requests.rs`의 셀 안 여백 요청·재확인 갈래, `model_job.rs`·`window_model_completion.rs`의 출력 갈래, `review_structure.rs`의 구조 단위 갈래도 G045 기본값 복귀(`prepare_agent_cell_padding_reset`)와 맞는다. 고칠 것은 없었다.

창 시험은 편집기 `src/window_agent_nr12_window_test.rs`(`window_agent_subdivision_test.rs` 아래, `model-loopback-tests`)에 있다. 각 시험은 격리 데스크톱(`on_worker_desktop`, 일반 함수)과 공유 감시(`ModalWatchdog`)를 쓰고, 메뉴 선택 → 전송 검토 → OpenAI 루프백의 엄격 도구 응답 → 창 검토에서 한 번 거절(변화 없음) → 한 번 승인(개정 하나, 쪽 화면에서 결과 확인) → 실행 취소 한 번(이전 버전)을 HWP·HWPX에서 확인하고 원본 파일이 그대로인지 본다.

| ID | 새 창 시험 | 확인 |
|---|---|---|
| N007 | `n007_agent_window_rows_and_columns_beside_a_merged_title_in_both_formats` | 4×4 병합 제목 표에서 아래 행 넣기, 빈 행 삭제, 오른쪽 열 넣기, 빈 열 삭제 네 메뉴. 제목은 한 병합 셀 유지. |
| N009 | `n009_agent_window_stored_formula_refresh_and_edit_in_hwpx_and_refused_in_hwp` | HWPX 저장 합계 갱신(6.00→42.00)과 루프백이 낸 `=AVERAGE(A1:A2)`·`%.1f` 변경(21.0). HWP 제자리 편집은 전송 전에 거절. HWP 갱신은 사본 저장이라 기존 창 시험(`native_openai_n009_stored_sum_refresh_uses_a_local_plan`)에 둔다. |
| N010 | `n010_agent_window_copy_and_month_fills_beside_a_merged_title_in_both_formats` | F5·화살표로 고른 본문 행의 같은 값 채우기와 한 달 간격 날짜 채우기. |
| G043 | `g043_agent_window_consecutive_title_rows_with_repeat_in_both_formats` | 로컬 제목행 대화상자에 2행·반복을 넣고 표 쪽 설정으로 확인. |
| G045 | `g045_agent_window_cell_padding_returns_to_the_table_default_in_hwpx_and_refused_in_hwp` | 여백 대화상자를 비워 HWPX 셀 지정 여백을 표 기본값으로 되돌림. HWP는 묻기 전에 거절. |
| G051 | `g051_agent_window_rectangle_merge_in_both_formats` | 병합 시작 명령과 맞은편 셀 선택, 병합 셀 하나와 뒤 본문 유지. |
| G052 | `g052_agent_window_merge_keeps_another_table_with_the_same_words_in_both_formats` | 같은 낱말의 두 표에서 첫 표 병합 뒤 다른 표의 셀 영역·낱말·병합 상태 유지. |

빌드·시험은 돌리지 않았다. 실제 OpenAI 계정 응답은 외부 환경이다.

### 11차 추가 수정: A038 HWP 역삭제 창 시험

통합 21회차의 `native_openai_a038_hwp_reverse_consent_and_replay`는 HWP 병합 문서에 열을 넣고 HWPX로 바꿔 저장한 파일(`merged-central-empty.hwpx`)에서 Agent 빈 열 삭제가 `ProtectedRange`로 거절된다고 기대했다. 7차에서 변환 HWPX의 병합 열 편집을 같은 형식 저장으로 증명하게 했으므로(78fbf8f9c 이후) 이 입력은 역삭제가 아니라 병합 격자 삭제 경로로 받아들여지는 것이 의도한 동작이다. 제품은 그대로 두고 시험의 그 단계를 받아들여지는 경로로 바꿨다: 전송 검토와 루프백 응답, 검토 승인(“병합 셀 구조 유지” 표시), 한 번의 개정, 끝난 작업 타이머 재실행에도 변화 없음, 세로 병합 유지와 빈 가운데 열 제거(오른쪽 열의 “위”·“아래”가 2열로), 실행 취소 한 번으로 원래 쪽, 그 뒤 이력 없음, 원본 파일 유지. HWP 역삭제 단계는 그대로다. 빌드·시험은 돌리지 않았다.

### 11차 추가 수정 2: A006 제목행 지정 창 시험

`native_openai_a006_assign_titles`의 “agent preflight Hwp: shadow edit or target verification failed: ProtectedRange” 줄은 실패 원인이 아니다. 같은 시험의 `invalid-range` 사례가 12행 표에 반복 제목행 12개를 요청하고, 래퍼가 제목행이 표 전체인 반복을 거절해서 나오는 기대된 기록이다. 제품의 사전 검사는 그대로 맞다. 그 뒤 HWP `coordinates` 사례에서 요청은 만들어졌지만(`has_request` 통과) 루프백이 연결을 받지 못했다. 이 시험은 루프백 서버를 메뉴보다 먼저 띄우고, 서버는 5초 안에 연결이 없으면 멈춘다. 제목행 지정은 메뉴 안에서 두 쪽짜리 문서를 저장·재열기한 사본으로 먼저 확인한 뒤에야 보내므로, 디버그 빌드와 병렬 실행에서 그 확인이 5초를 넘기면 서버가 먼저 끝나 `Disconnected`가 된다(병합 표 변경과는 관계없다). 시험만 고쳤다: 수신 소켓을 메뉴 전에 열어 포트를 넘기고(요청은 대기열에서 기다린다), 서버는 메뉴가 끝난 뒤 그 소켓으로 시작한다. 같은 이유로 10·11차 NR-12 창 시험의 `ask` 도우미도 같은 순서로 바꿨다. 빌드·시험은 돌리지 않았다.

### 11차 추가 수정 3: N007 마지막 제목 뒤 행 추가 창 시험

`native_openai_n007_append_title_xml`의 “agent preflight Hwpx … ProtectedRange” 두 줄도 기대된 기록이다. 이 시험의 `wrong-boundary`(1행 선택)와 `later-body`(4행 선택) 사례가 전송 전에 거절되는지 확인하면서 남긴다. 그 사이의 `revision` 사례는 루프백까지 통과했고, 실패는 그다음 `slot` 사례에서 루프백이 연결을 받지 못한 것이다. A006과 같은 원인이다: 서버가 메뉴보다 먼저 5초 수신 창을 열고, 마지막 제목 뒤 행 추가도 메뉴 안에서 저장·재열기한 사본으로 먼저 확인한 뒤 보낸다. 병합 표 변경과는 관계없고 제품 코드는 그대로다. 공유 루프백 도우미(`window_model_agent_test.rs`)에서 연결 대기를 읽기·쓰기 시간 제한(5초)과 나눠 60초로 늘렸다. 요청이 없어야 하는 시험은 스스로 확인하므로 이 대기에 기대는 시험은 없다. 이로써 같은 순서로 서버를 띄우는 다른 메뉴 시험도 함께 안정된다. 빌드·시험은 돌리지 않았다.

## 12차 작업: 계산 결과의 음의 0 (G122·N009)

nr20-accounts 교차 검토(`impl-nr20-accounts-20261201.md` 249행)가 찾은 제품 버그다. 엔진 평가기의 `SUM`은 `Iterator::sum`을 쓰고, Rust 1.83부터 빈 `f64` 합은 `-0.0`이다(이 PC 1.93.1). 그래서 숫자가 없는 `=SUM(ABOVE)`가 `-0.00`으로 보였다. -0.1 - 0.2 + 0.3처럼 서로 지워지는 값도 아주 작은 음수가 되어 `-0.00`으로 반올림된다.

계산 결과를 글자로 만드는 곳은 두 군데이고 둘 다 고쳤다. 실제 음수(-0.006 → -0.01, -1,234.50)는 부호를 유지한다.

- 래퍼 `format_table_number`(`engine/rhwp-wrap/src/rhwp/table_calculation.rs`): 셀 계산(G122 `TableValueEdit::Calculate`, 미리보기)과 값으로 채우는 수식 채우기. 형식화한 글자가 0뿐이면 앞의 `-`를 뗀다(`unsigned_zero`).
- 엔진 수식 필드의 `display()`(`src/document_core/queries/table_formula_field.rs`): 저장 수식 필드 만들기(`fill_table_formulas`), 저장 수식 갱신·편집(N009), HWP 합계 사본. 이 값은 엔진이 계산해 필드 글자와 `LastResult`에 바로 쓰므로 래퍼만으로는 고칠 수 없어, 같은 규칙의 엔진 패치를 하나 더했다: `engine/patches/z×235-g122-zero.patch`(이름 251자, 마지막으로 정렬). 통합 담당이 준비된 엔진 원본과 패치 목록 고정값을 다시 만들어야 한다.

| ID | 새 시험 | 확인 |
|---|---|---|
| G122 | 래퍼 `rhwp::table_calculation::zero_tests::g122_empty_and_cancelling_sums_format_without_a_minus_sign` | 빈 합, `-0.0`, 지워지는 합, -0.004가 여섯 표시 설정 모두에서 0·0.0·0.00. 실제 음수는 부호 유지. |
| G122 | 편집기 `tests/native_table_values.rs::g122_empty_and_cancelling_sums_show_an_unsigned_zero_in_both_formats` | 숫자 없는 열의 `=SUM(ABOVE)`, -0.1·-0.2·0.3 열의 `=SUM(ABOVE)`·`=SUM(B1:B3)`·`=B1+B2+B3` 미리보기(여섯 설정), 적용 결과 `0.00`과 두 형식 재열기. |
| N009 | 편집기 `tests/native_stored_formula_refresh.rs::n009_stored_sums_of_nothing_and_of_cancelling_values_keep_an_unsigned_zero` | 빈 열의 저장 SUM 필드가 `0.00`·`0`으로 저장되고 두 형식 재열기에서 유지, 값이 -0.1·-0.2·0.3이 된 뒤 저장 SUM 갱신이 `6.30 → 0.00`, 적용·저장·재열기에서 필드 명령의 마지막 결과도 `0.00`. |

빌드·시험은 돌리지 않았다.

## 교차 검토 2: nr16-shell의 12-02 커밋 (통합 8d35ffcbf 병합 뒤)

`claude/nr16-shell-2224b3`는 지금 통합 머리를 가리키므로, 통합에 들어온 nr16-shell 병합(`fbf62e81e`, `343fdc18d`, `b5c53beee`)의 두 번째 부모 범위로 그 세션이 12-02 0시 뒤에 만든 커밋을 골랐다. 코드 커밋 일곱 개를 읽었고(나머지 `fed9eac0c`, `bb93fda7c`, `b2939a539`는 기록), 빌드·시험은 돌리지 않았다.

| 커밋 | 시험·수정 | 판정 |
|---|---|---|
| `48030ea2d` | `g053_agent_window_page_border_declines_approves_and_undoes_in_both_formats`, 공용 `run`·`propose` | 컴파일·통과 예상. 메뉴 1694·디스패치·`SECTION_PAGE_BORDER_PROMPT`·`set_section_page_border`가 맞고, 대화상자 제목 `AI 1구역 쪽 테두리 범위`와 입력 `1, 3, 1, 2`가 `parse_policy`의 순서(표시, 양쪽, 홀수, 짝수)와 맞는다. 감시(`ModalWatchdog`), 일반 함수 클로저, 모달 전에 놓는 미리보기 빌림, 되돌리기 뒤 버전 대신 내용 비교와 `HistoryUnavailable` 확인 모두 맞다. |
| `73cc99626` | `g054_agent_window_gradient_declines_approves_and_undoes_in_both_formats` | 컴파일·통과 예상. `AI 1구역 두 색 그러데이션`, `0, #12AB34, #3490E5, 90`, 검토 글자의 대문자 색 표기. |
| `57cccb057` | `g056_agent_window_section_range_paper_declines_approves_and_undoes_in_both_formats` | 컴파일·통과 예상. 두 대화상자(`AI 용지 적용 구역 범위` → `AI 1–2 구역 용지 설정`)와 용지 대화상자 조작(562에 200, `apply_landscape_in_test`)이 이미 통과하는 구역 용지 창 시험과 같다. `apply_landscape_in_test`가 응답 타이머를 끄지만 용지가 마지막 응답이라 문제없다. |
| `965315ebd` | `g057_agent_window_master_position_declines_approves_and_undoes_in_both_formats` | 컴파일·통과 예상. 메뉴 1697, `AI 1구역 바탕쪽 위치`, `2600`. 바탕쪽 문구가 오른쪽으로 옮겨 그려진다는 단정은 기본 위치가 2600보다 작다는 전제에 기대며, 코드 대조로는 확인하지 못했다. |
| `5f821c4c9` | `nr13_acceptance.rs`의 `undo_redo_round_trip`이 다시 실행 뒤 한 번 더 되돌린 현재 판을 돌려줌 | 맞는 수정. 되돌리기는 새 리비전이 되고, 다시 실행하면 앞 판은 지난 판이 된다. |
| `12c16ffb0` | A027 빈 구역 삭제를 그림 없는 문서로 하고, 그림이 있으면 거절됨을 따로 확인, PNG는 삭제·재열기 뒤 붙여 넣어 확인 | 컴파일·통과 예상(변수 가림과 버전 흐름 맞음). 아래 제품 의심 참고. 시험 이름의 `keeps_the_previous_png`는 이제 삭제 뒤 붙인 PNG를 뜻한다. |
| `b84c8b60a` | `nr13_acceptance.rs`에 `#![cfg(windows)]` | 맞는 수정. 내부 속성은 `//!` 문서 주석보다 앞에 와도 된다. |

공용 `propose`는 루프백 서버를 메뉴보다 먼저 띄우지만, 11차에서 공유 서버의 연결 대기를 60초로 늘렸으므로(`d45bebf59`) 메뉴 안 사본 검사로 연결 창을 놓치지 않는다. 승인한 적용 메시지를 두 번 보내는 것은 의도이고, 두 번째는 이미 처리한 검토 번호라 아무것도 하지 않는다.

고친 시험은 없다.

### 제품 의심 (제품 코드는 바꾸지 않음)

- **A027 빈 구역 삭제가 문서의 어느 구역에든 그림이 있으면 거절된다.** `12c16ffb0`이 원래 기대(앞 구역의 PNG는 삭제를 막지 않는다)를 거절 기대로 바꿨다. 근거는 엔진의 빈 구역 삭제 계획(`get_empty_section_removal_plan_native`)이 모든 구역의 조판 부호를 보고 `supported: false`를 돌려준다는 것이다. 래퍼 `empty_section_token`은 그 계획을 그대로 따른다. 빈 구역과 이웃 구역 정의만 보면 되는 삭제에서 다른 구역의 그림까지 거절하는 것은 A027이 처음 약속한 범위보다 좁다. 계획의 그림 검사를 삭제 구역과 맞닿은 구역으로 좁힐 수 있는지는 엔진 쪽 확인이 필요하다.

## 22b 회차 실패 두 건

- **N009 Agent 시험** (`682e4d792`): `n009_agent_stored_formula_refresh_and_edit_are_reviewed_on_a_copy_and_applied_once`가 저장 수식 셀 자체를 눌렀다. 그 셀을 누르면 셀 캐럿이 아니라 수식 필드가 셀 보기로 잡혀 계산 대상이 없고, 캡처가 `InvalidRange`(“본문 문단 안에서 올바른 글자 범위를 선택하세요.”)로 끝난다. 메뉴 안내와 저장 합계 창 시험처럼 수식 오른쪽 셀을 누르도록 시험만 고쳤다(갱신·편집·오래된 판 단계 셋). 캡처는 왼쪽의 저장 수식을 찾는다.
- **G098 창 시험** (`native_g098_vertical_rows_dispatch_and_round_trip`, 제품 수정): 표 틀 높이(4900)가 실제 행 높이(2000, 2800)와 병합(4800)보다 큰 “높이를 알 수 없는” 표에서 위에 행 넣기가 거절되지 않고 개정 하나를 남겼다. 행 넣기는 G098 경로가 거절하면 병합 격자 편집으로 넘어가는데, 6차의 `settled_rows`(875ba9c3e, c11c07f16)가 틀의 여분을 렌더러처럼 마지막 행에 주어 행을 확정하고 넣었다. G098 조건(“불명 높이는 추측하지 않는다”)과 어긋나므로, 확정은 편집기가 만든 표처럼 저장 행 높이가 셀 여백(위+아래)을 넘지 않을 때만 하게 좁혔다. 새 문서 표(행 282)는 그대로 확정된다. 래퍼 시험 `rhwp::table_rows::tests::g098_taller_frame_over_real_rows_is_not_settled_and_keeps_the_source_in_both_formats`를 더했다. 창 시험은 그대로 둔다.

빌드·시험은 돌리지 않았다.
- **N009 음의 0 시험**: `n009_stored_sums_of_nothing_and_of_cancelling_values_keep_an_unsigned_zero`가 수식 셀을 `cell_paragraph`로 읽어 `InvalidRange`였다. 수식 셀의 문단에는 필드가 있어 일반 셀 글자 읽기가 거절한다. 다른 저장 수식 시험처럼 형식별로 저장한 파일을 열어 `stored_formula_parts`(식, 표시 형식, 저장 값)로 읽도록 시험만 고쳤다.
- **23회차 N007·N010 병합 제목 창 시험** (제품 수정, 22b의 G098 수정을 바로잡음): `native_openai_n007_merged_title_column_insert_and_delete`와 `native_openai_n010_month_fill_beside_a_merged_title_in_both_formats`는 편집기로 만든 표의 행을 `set_table_cell_size`로 2400·2600·2800으로 바꾼 뒤 제목을 병합한다. 22b(`756c71474`)에서 행 확정을 “저장 행 높이가 셀 여백 이하”일 때로 좁히자 이 표가 확정되지 않아 HWP 사전 검사가 `ProtectedRange`로 끝났고, 전송 검토가 열리지 않아 도우미의 모델 확인(`None`)에서 멈췄다. 모델 선택이나 계정·엄격 도구 변경과는 관계없다. 편집기가 만든 표는 행마다 글줄 하나(1000)를 틀에 남기고, 행 크기를 바꾸면 틀도 같은 만큼 움직여 그 여분이 그대로다. 그래서 확정 조건을 “틀 − 저장 행 합 = 1000 × 행 수”로 바꿨다. G098의 불명 높이 표(여분 100)는 계속 거절된다. 래퍼 시험 `g098_taller_frame_over_real_rows_is_not_settled_and_keeps_the_source_in_both_formats`에 행 크기를 바꾼 새 표의 확정을 더했다.

## N009 Agent 연결: 선택한 저장 수식 셀에서 바로 갱신·편집

N009의 Agent 경로(OpenAI 루프백 → 검토 사본 → 승인 1회 적용 → Undo)에서 빠져 있던 것은 저장 수식 셀 자체를 선택하는 일이었다. 수식 필드가 든 문단은 캐럿을 받지 않아(래퍼 `hit_test_cell`이 필드 문단을 일반 셀로 보지 않는다) 그 셀을 누르면 계산 대상이 없었다. 그래서 로컬 메뉴 1918, 수동 계산의 저장 수식 갱신, HWP 갱신 사본, Agent 저장 합계 갱신·수식 편집이 모두 “오른쪽 셀을 선택하세요”로 끝났다. 149 계획의 HWPX 저장 수식·표시 형식 변경은 로컬과 Agent 모두 오른쪽 셀에서는 이미 연결돼 있었다.

- 표 셀을 눌렀는데 그 셀 문단이 저장 수식 하나이면 `Preview`가 그 셀을 선택으로 기록한다(`stored_formula_cell`, “저장 수식 셀을 선택했습니다.”). 본문 캐럿은 표 위치에 두고, 다른 클릭·본문 선택·셀 캐럿·편집이 생기면 선택이 풀린다(`selected_stored_formula_cell`이 판·쪽·캐럿을 확인).
- `CalculationTarget`이 이 선택을 받는다. 가리키는 저장 합계는 선택한 수식 셀 자체이고(`sum_cell`), 셀 캐럿이면 이전처럼 왼쪽 셀이다. 재확인(`calculation_target_is_current`)도 같은 선택을 본다. 그래서 로컬 갱신·편집, HWP 갱신 사본, Agent 갱신·편집이 같은 경로로 수식 셀에서 시작한다. 안내 문구는 “수식 셀이나 그 바로 오른쪽 셀”로 바꿨다.

| 시험 | 위치 | 확인 |
|---|---|---|
| `n009_agent_stored_formula_cell_selected_directly_refreshes_and_edits_once` | 편집기 `src/preview/nr12_agent_tests.rs`(주입 포트) | 수식 셀 클릭으로 선택(캐럿 없음), HWPX 갱신 6.00→42.00과 모델 제안 `=AVERAGE(A1:A2)`·`%.1f`(21.0)를 각각 사본 검사·1회 적용·Undo. 다른 셀을 누르면 선택이 풀리고 앞선 캡처는 `ChangedContext`. HWP는 검증된 사본 모양이 아닌 표라 `ProtectedRange`로 거절, 문서 그대로. |
| `n009_agent_window_stored_formula_cell_selected_directly_in_hwpx_and_refused_in_hwp` | 편집기 `src/window_agent_nr12_window_test.rs`(격리 데스크톱, OpenAI 루프백, 공유 감시) | 창에서 수식 셀을 눌러 선택한 뒤 AI 저장 합계 갱신·수식 편집 메뉴를 거절 1회·승인 1회·결과 확인·Undo 1회. HWP는 전송 전 거절. |

남은 것: 병합 셀이 있는 표의 저장 수식은 엔진 계산이 주 셀을 따르지만, 편집기에서는 수식 필드가 있는 표를 병합할 수 없고 병합 표에는 수식 필드를 만들 수 없어 시료를 만들 수 없다(한글로 만든 시료가 필요). 여러 쪽 문서의 저장 수식은 래퍼가 계속 거절한다. 빌드·시험은 돌리지 않았다.

### 23회차 실패 재확인 (59f256250)

- **`n010_fixed_value_copy_beside_a_merged_title_refuses_the_title_in_both_formats`**: 시료는 편집기로 만든 표의 행을 2400·2600·2800으로 바꾼 뒤 제목을 병합한다. 23회차에는 `756c71474`(저장 행 높이가 셀 여백 이하일 때만 행 확정)만 들어가 이 표가 확정되지 않았고 HWP 사각 채우기가 `Unsupported`였다. 같은 원인의 창 시험 두 건과 함께 `81646988e`(틀 − 저장 행 합 = 1000 × 행 수일 때 확정)가 고쳤다. 이 커밋은 59f256250 뒤라 24회차에서 확인된다.
- **`native_g098_vertical_rows_dispatch_and_round_trip`**: 22b의 1084행(높이를 알 수 없는 표)은 `756c71474`로 통과하고, 그 뒤의 정확한 시료 단계에서 실패한다. 맨 위 행(0,1)에서 위에 행 넣기가 바뀌지 않기를 기대했는데, 세로 병합 경로가 그 위치를 `Unsupported`로 넘기면 창이 N007 병합 격자 편집(`8a75fcc21`)으로 넘어가 새 첫 행을 넣는다. 병합 범위를 가로지르지 않는 정상 편집이고(래퍼 `n007_span_grid_row_insert_below_horizontal_title_and_append_keep_merges`의 0번 삽입과 같다) G098의 교차 동기화 대상이 아니므로, 시험의 그 단계를 받아들여지는 경로로 바꿨다: 내용 있는 맨 위 행 삭제는 그대로 거절, 위에 행 넣기는 개정 하나·병합이 한 행 아래로·병합 높이 4800 유지, 실행 취소 한 번으로 셀과 병합 복원, 이후 기존 단계는 그 판에서 계속.

빌드·시험은 돌리지 않았다.
