# NR-21 N029 변경 구조 중심 승인 화면 구현 기록

2026-12-01 · 브랜치 `claude/nr21-diff-view-8083c9` · 기준 `e9481b385`

구현만 했다. 이 작업 트리에는 `build/`·`upstream/`·`.tools/`가 없어 Cargo 빌드·체크·시험과 Windows 창 시험을 실행하지 않았다. 아래 시험은 작성만 했으며 통합 합본 빌드에서 처음 실행한다. 컴파일과 통과는 확인되지 않았다.

## 사용자 동작

- AI 편집 승인 창(`AI 본문 변경 확인`)과 표 행·열·너비·높이·안 여백, 바탕쪽 승인 창의 두 읽기 전용 칸 위에 **변경 구조** 목록이 생긴다. 레이블은 `변경 구조(S) 3개 · 본문 문단 2 · 표 셀 1 · 미변경 1`처럼 구조 종류별 개수를 보인다.
- 목록의 한 줄은 `2. [표 셀] 1쪽 · 2행 3열 — 변경: 합계 → 총계`처럼 순서, 구조 종류, 위치, 추가·삭제·변경·미변경, 실제로 달라진 값만 보인다. 같은 값인 여백이나 설정은 줄에 되풀이하지 않는다. 긴 문구와 제어·방향 문자는 한 줄 안에서 잘리거나 대체 문자로 보인다.
- 항목을 고르면 변경 전·후 두 칸이 모두 그 구조의 시작 줄로 이동한다. 승인할 정확한 전후 문자열과 기존 전체 문자열 검증, 길이 한도, 취소·적용 흐름은 그대로다.
- 구조 종류: 본문 문단, 표 셀, 표, 머리말·꼬리말, 바탕쪽, 각주·미주, 개체(그림·캡션·도형·글상자), 누름틀·필드, 책갈피, 스타일, 번호·글머리표, 구역, 쪽. 스테이징된 편집의 종류(`PendingDocumentEdit`)를 아는 경로는 그 종류를 넘기고, 모르면 주소와 값의 단어로 정한다. 본문 도구 대상은 문서 문구에 `표`·`머리말`이 있어도 본문 문단이다.
- 수식·날짜 채우기처럼 셀마다 한 줄인 승인 내용은 값이 달라진 셀마다 한 항목이다. 양쪽에 같은 기준 셀과 간격은 나열하지 않고, 한쪽에만 있는 원본 수식은 추가 항목으로 남긴다.
- 큰 변경 묶음: 목록은 256개까지 만들고 나머지는 `이후 변경 구조 N개는 목록에서 생략했습니다.` 줄과 레이블의 `목록 생략 N`으로 알린다. 요약 개수는 생략분을 포함한다. 구조 추출은 문자열 길이에 비례한다.
- 접근성·키보드: 초기 포커스와 기본 단추는 계속 취소다. Tab 순서는 취소 → 목록 → 변경 전 → 변경 후 → 적용이다. Alt+S가 목록으로 이동하고 화살표로 항목을 옮기면 두 칸이 따라간다. 목록 바로 앞의 레이블이 UI Automation 이름이 된다.
- 좁은 작업 영역: 창을 작업 영역 안에 맞춘다. 두 칸과 단추의 기존 최소 크기를 먼저 지키고, 공간이 모자라면 목록, 그다음 레이블을 숨긴다. 숨긴 컨트롤은 Tab 순서와 접근성 트리에서 빠진다.
- 두 문서 본문 비교: 쪽 여백·용지 방향·용지 크기만 바뀐 경우에도 `비교한 일반 본문에 변경이 없습니다.`라고 쓰던 누락을 고쳐 `비교한 일반 본문 텍스트에 변경이 없습니다.`로 표시한다.

## 바꾼 파일

| 파일 | 내용 |
| --- | --- |
| `apps/editor-native/src/review_structure.rs` (새 파일) | 구조 종류·작업·단위 모델, 승인 문자열에서 단위 추출, 셀별 분할, 요약·목록 줄·이동 위치, `PendingDocumentEdit::structure_kind`, 단위 시험 |
| `apps/editor-native/src/model_dialog_change_outline.rs` (새 파일) | 승인 창 목록 컨트롤, 목록 채우기, 선택 시 두 칸 이동, 작업 영역 맞춤과 재배치, 단위 시험 |
| `apps/editor-native/src/model_dialog_change_outline_test.rs` (새 파일) | 비활성 Win32 데스크톱 시험 2개 |
| `apps/editor-native/src/model_dialog.rs` | 하위 모듈 선언, `confirm_structured_agent_edit` 추가, 표·셀·바탕쪽 승인 7곳을 목록 창으로 연결, `DialogState.outline` 필드, WM_INITDIALOG·WM_COMMAND 연결 각 한 줄 |
| `apps/editor-native/src/model_session.rs` | `review_structure_kind(id)` 접근자 |
| `apps/editor-native/src/window_agent_review.rs` | `confirm_staged_review`가 스테이징된 편집 종류를 넘기도록 호출 한 곳과 import 한 줄, 셀 서식 직접 승인 4곳에 표 셀 종류 |
| `apps/editor-native/src/main.rs` | `mod review_structure;` |
| `apps/editor-native/src/comparison_text.rs` | 변경 없음 문구 조건에 쪽 설정 3종 추가와 시험 1개 |
| `apps/editor-native/.dosa/agent_review.md` | `변경 구조 목록 · N029` 계약 절 |

`window.rs`, 메뉴·명령 등록표, Agent 실행 경로(loop·context·Port)는 건드리지 않았다.

## 합본 빌드에서 실행할 시험

바이너리 `jueony-editor-native`의 단위 시험:

- `review_structure::tests::` 11개 — `body_batch_lists_each_paragraph_range_with_its_stated_operation`, `one_line_settings_keep_the_address_and_show_only_the_differing_value`, `table_cell_object_note_and_master_page_units_are_named_by_structure`, `multi_cell_fills_list_each_changed_cell_and_skip_unchanged_context`, `a_single_cell_or_a_location_line_keeps_the_block_unit`, `words_that_only_contain_the_table_letter_are_not_tables`, `a_known_hint_overrides_words_inside_the_values`, `differing_block_layouts_become_one_unit_and_keep_both_sides`, `large_batches_list_a_bounded_prefix_and_report_the_rest`, `rows_stay_single_line_and_bounded_for_long_or_control_text`, `typed_units_share_the_same_rows_and_counts`
- `model_dialog::change_outline::tests::outline_follows_cancel_and_moves_the_two_panes_down_without_changing_them`
- `comparison_text::tests::page_only_changes_do_not_claim_that_nothing_changed` (HWP·HWPX 실제 엔진)

`--features native-isolated-desktop-tests -- --ignored`:

- `model_dialog::change_outline::desktop_tests::n029_change_approval_lists_structures_and_moves_both_panes` — 60개 셀 승인에서 레이블 요약, 목록 줄, 열 때 선택 없음, 41번째 항목 선택 시 두 칸 이동, Alt+S 포커스, 아래 화살표로 다음 항목과 두 칸 이동, 승인 문자열 불변
- `model_dialog::change_outline::desktop_tests::n029_change_approval_fits_a_small_work_area_without_overlap` — 330×350 작업 영역에서 창·보이는 컨트롤의 포함과 겹침 없음, 목록만 보이고 레이블이 숨는 경우 없음, 취소 초기 포커스

기존 승인 창을 바꿨으므로 같은 빌드에서 다시 돌릴 회귀 표적:

- `window_agent_review_test.rs`의 Escape·Long·Apply 좁은 작업 영역 맞춤과 비교 문자열(`window::window_tabs_test::window_agent_review_test`)
- `agent_review::desktop_tests::owned_agent_review_returns_focus_and_dispatches_only_live_confirmations`, `agent_review::desktop_tests::a043_local_wire_uses_the_native_agent_confirmation`
- `agent_review::style_rename_tests`, `window_agent_line_numbers_winhttp_test`, `window_agent_candidates_test`, `window_agent_bookmark*_test`, `window_agent_paragraph_tabs_test`, `window_agent_paragraph_decoration_test`
- `window_comparison_test`, `window_history_summary` 시험(문구 조건 변경)

## 못 끝낸 것과 이유

- 빌드·시험 미실행: 세션 규칙과 작업 트리에 빌드 의존성이 없어서다. 컴파일 오류가 나오면 통합 담당 메시지로 받아 먼저 고친다.
- 구조 종류는 대부분 승인 문자열에서 읽는다. 생산자(각 `comparison()`)가 형식화된 단위를 직접 넘기도록 바꾸지 않았다. 생산자 파일이 30여 개이고 다른 세션 영역과 겹친다. `StructureUnit::new`·`ReviewStructure::from_units`를 준비해 두었다.
- `window_agent_review.rs`의 셀 굵기·정렬·채우기·세로 정렬 직접 승인 4곳은 통합 브랜치 `449666f82`를 합친 뒤 표 셀 종류를 넘기도록 바꿨다. Agent loop 세션 영역인 `window_agent_loop.rs`의 승인 호출은 힌트 없이 문자열로 판정한다.
- G086 후보 검토(`inspect_agent_candidate`)는 최종 승인 전 중간 단계라 목록을 붙이지 않았다. 최종 편집 승인에는 목록이 있다.
- 두 문서 본문 비교(B135) 창에는 구조 목록을 추가하지 않았다. 이미 구조별 절과 이동 목록이 있고, 이동 목록은 이동 가능한 종류만 담는다. 문구 누락 한 가지만 고쳤다.
- 문서에 아직 AI 편집 생산자가 없는 복합 개체(묶음 개체 등)는 승인 문자열이 없어 실제 대조를 못 했다. 단어 판정만 있다.
- UI Automation 이름은 데스크톱 시험에서 레이블이 목록 바로 앞에 있는지만 확인한다. UIA 클라이언트 탐색과 한글 2024 독립 비교, 실제 Windows 화면 검수는 남았다.
- 판정은 단어 기반이므로, 힌트가 없는 경로에서 값 문구에 다른 구조 이름이 있으면 종류가 달라질 수 있다. 스테이징된 승인 경로는 힌트를 쓴다.

## 2차

2026-12-01 · 통합 브랜치를 항목마다 먼저 합친 뒤 구현했다. 빌드·시험은 이번에도 실행하지 않았다.

### 구현한 것

- **형식화된 단위 경로**(`84294d784`): 생산자가 승인 문자열 대신 단위를 넘기도록 `StructureSource`(문자열에서 읽기 + 아는 종류, 또는 생산자 단위)를 두었다. 단위는 위치, 없으면 값을 두 칸에서 앞으로 찾아 이동 위치를 정하고, 못 찾으면 직전 위치에 둔다. 단위가 하나도 없으면 문자열에서 읽는다. `AgentReviewText`는 40여 곳이 구조체 리터럴로 만들므로 필드를 늘리지 않고, 스테이징된 편집(`PendingDocumentEdit::structure_units`)에서 단위를 꺼낸다. `ModelSession::review_outline(id)`가 단위나 종류를 돌려주고, `window_agent_review.rs`와 `window_agent_loop.rs`의 승인 호출이 이것을 넘긴다.
- **스테이징된 편집 44종 전부의 생산자 단위**: 생산자 파일마다 `structure_units`를 `comparison()` 옆에 추가하고 한 파일당 한 커밋으로 남겼다. 바뀐 설정마다 한 단위이고(쪽 감추기 요소, 줄 번호·용지·여백 값, 문단 탭, 표 제목행·반복·쪽 나눔, 다단 수·간격 등), 같은 값은 단위가 없다. 셀 채우기는 값이 바뀐 셀마다 한 단위다.
  - 문단·목록·스타일: `body_weight` `1c13aa37f`, `paragraph_outline` `8424488e2`, `numbering_clear` `507f9a74d`, `numbering_clone` `36466b277`, `paragraph_tabs` `0cde095f2`, `paragraph_decoration` `b3054d0b7`, `basic_list_create` `db265663b`, `style_apply` `be3f46472`, `body_paragraph_format` `1faa5d7c2`, `next_paragraph_style` `6754951d4`, `body_paragraph_insert` `21ab5b62e`, `style_create` `ef7069a93`, `style_rename` `e6270665a`
  - 쪽·구역: `agent_page_hide` `d02099c1b`, `agent_line_numbers` `1aa4afeb7`, `agent_section_paper` `2d97ed08f`, `agent_section_tabs` `8a545dedf`, `preview_agent_solid_background` `815981018`, `preview_agent_section_columns` `ed85f9250`, `agent_section_merge` `7d9da5d50`, 구역 나누기(`agent_review.rs`) `c72ce4789`
  - 머리말·꼬리말·바탕쪽: `preview_agent_header_footer`(문구·굵기·정렬·생성·삭제) `c659e8b22`, `preview_agent_master_line` `148e74872`
  - 표·셀·개체: `agent_blank_table` `65f0c491d`, `preview_agent_table_row_split` `4937e153a`, `preview_table_calculation` `ed1e7e1a4`, `preview_formula_fill_agent` `8ee60da5c`, `preview_month_fill_agent` `d24421d67`, `agent_split_primary`(병합 분할·주 셀 문구·일반 셀 문구) `fa7aadb23`, `agent_rectangle_merge` `095c727c3`, `agent_repeat_titles` `6a6535759`, `agent_table_page_break` `6a660eaf8`, `agent_table_join` `966c25305`, `agent_cell_subdivision` `7de958105`, `preview/nested_table_read`(중첩 캡션) `fce4dd07b`
  - 책갈피: `agent_bookmark`(추가·이름 변경·삭제) `9acdfb902`
  - 본문 도구 묶음(`WindowAgentReview`): 검토 중인 대상 범위마다 한 단위, 같은 문구는 미변경 `c72ce4789`
- **G086 후보 검토**(`cd422a1c1`): `inspect_agent_candidate`가 같은 목록 창을 쓰고, 각 후보의 본문 도구 단위를 넘긴다.
- **UI Automation 시험**(`9677cfbae`): 다른 스레드의 UIA 클라이언트가 목록의 이름(레이블에서 온 구조 요약, `&` 없음), List·ListItem 역할, 키보드 포커스 가능, 모든 항목 이름, 두 칸의 이름(`현재 선택 내용`·`바꿀 내용`)과 창 안 위치를 읽고, SelectionItem `Select`로 41번째 항목을 골라 목록 선택에 반영되는지 확인한다.

### 합본 빌드에서 추가로 실행할 시험

- `review_structure::tests::typed_units_are_anchored_forward_by_location_then_value`
- `review_structure::tests::a_source_without_typed_units_reads_the_text`
- `--features native-isolated-desktop-tests -- --ignored`: `model_dialog::change_outline::desktop_tests::automation::n029_change_approval_list_is_named_and_selectable_through_ui_automation`
- 회귀: `window_agent_candidates_test`, `window_agent_candidates_wire_test`(후보 창 제목과 109번 칸을 읽는다), 1차의 승인 창 회귀 표적 전체

### 못 끝낸 것과 이유

- **직접 표·셀 승인 11종**(열 너비, 행 높이, 셀 안 여백, 셀 굵기·정렬·채우기·세로 정렬, 빈 행·열 추가, 빈 행·열 삭제): 검토 구조체가 새 값만 갖고, 이전 값과 셀 주소는 승인 문자열이나 다른 모듈의 비공개 필드(`SplitPrimaryTarget`)에만 있다. 형식화하려면 각 `propose` 반환형과 `Prepared*` 튜플(`preview_table_cell_size.rs`, `window_agent_review.rs`)을 바꿔야 해 표 편집 세션 영역과 겹친다. 이 경로는 1차처럼 표·표 셀 종류를 넘기고 한 줄 `위치 · 값` 문자열에서 달라진 값을 읽는다.
- 이전 이름을 저장하지 않는 스타일 이름 변경과 다음 스타일 변경은 단위의 이전 값이 비어 있다(창의 칸에는 이름이 있다). 문단 스타일 적용은 이름 대신 스타일 번호를 보인다. 이름을 얻으려면 편집기를 넘겨야 해 디스패치 시그니처를 바꾸지 않았다.
- UIA `Select`가 목록 선택을 바꾼 뒤 두 칸까지 따라가는지는 단언하지 않았다. Win32 목록 프록시가 부모에 선택 알림을 보내는지 확인하지 못했다. 키보드 이동은 1차 시험이 두 칸 이동까지 단언한다.
- 생산자 문자열 형식이 바뀌면 단위 위치 찾기가 직전 위치로 물러난다. 목록은 계속 보이지만 해당 항목 이동은 덜 정확해진다.

## 3차

2026-12-01 · 각 커밋 직전에 통합 브랜치를 합쳤다. 빌드·시험은 실행하지 않았다.

2차에 남긴 직접 표·셀 승인 11곳도 생산자 단위를 넘긴다. 이전 값과 셀 주소는 `prepare`에서만 알 수 있으므로, 각 생산자가 그 자리에서 단위를 만들어 자기 검토 구조체의 새 필드에 담고 `structure_units()`로 돌려준다. `prepare` 반환형과 `Prepared*` 튜플은 바꾸지 않았다. 전용 확인 함수가 있는 7곳(`confirm_agent_cell_width`·`row_height`·`cell_padding`·`simple_row`·`simple_column`·`empty_row_delete`·`empty_column_delete`)은 `owner` 다음에 `source` 매개변수를 받으며, 호출부는 모두 `window_agent_review.rs`다.

| 생산자 | 커밋 | 단위 |
| --- | --- | --- |
| `agent_cell_bold.rs` | `918ce7ef7` | 셀 문단 전체의 이전·새 글자 서식 |
| `agent_cell_alignment.rs` | `2ccdeecf9` | 셀 문단 정렬 |
| `agent_cell_fill.rs` | `0e44d5729` | 셀 배경 추가·변경·제거 |
| `agent_cell_vertical_alignment.rs` | `bb4aeb16b` | 셀 세로 정렬 |
| `agent_cell_width.rs` | `e02d9a60c` | 선택한 열 전체 너비(mm) |
| `agent_row_height.rs` | `e819e0dae` | 선택한 행 전체 높이(mm) |
| `agent_cell_padding.rs` | `fd09d3a1e` | 표 기본값 상속→셀 지정, 바뀐 쪽마다 한 단위 |
| `agent_simple_row.rs` | `75b207d6c` | 삽입 행, 반복 제목 수, 세로 병합 높이 |
| `agent_simple_column.rs` | `a35eda522` | 삽입 열과 지나는 가로 병합 |
| `agent_empty_row_delete.rs` | `2a5308a44` | 삭제 행(종류별), 반복 제목 수, 세로 병합 높이 |
| `agent_empty_column_delete.rs` | `cdc4e25fe` | 삭제 열과 지나는 가로 병합 |

이제 승인 창에 목록을 붙인 모든 호출 경로가 생산자 단위를 넘긴다. 예외는 호출부가 아직 없는 `confirm_agent_master_line`(`#[allow(dead_code)]`)이며, 등록된 바탕쪽 승인 경로는 2차부터 생산자 단위를 쓴다.

### 합본 빌드에서 확인할 것

- 새 시험은 없다. 기존 표적이 바뀐 확인 함수를 지난다: `window_agent_review_test`, `agent_review::cell_width_tests`·`row_height_tests`·`cell_padding_tests`, 셀 서식·행·열 승인을 여는 Win32 시험(`window_tabs_test` 안의 Agent 표 시험)과 1·2차 목록 시험.
- `SimpleRowReview`·`EmptyRowDeleteReview` 등에 필드가 늘었으므로, 다른 세션이 이 구조체를 리터럴로 만드는 코드를 추가했다면 합본에서 컴파일 오류가 난다. 현재 브랜치에는 각 파일 밖 생성자가 없다.

### 남은 것

- 단위의 위치·값 문구는 승인 문자열과 따로 만든다. 생산자 문자열 형식이 바뀌면 이동 위치는 직전 단위 위치로 물러날 수 있다.
- 스타일 이름 변경·다음 스타일 단위의 이전 값이 비어 있는 점(2차)은 그대로다.

## R10 시험 대상 컴파일 수정

2026-12-01 · 통합 브랜치 `f17014f43`을 합친 뒤 `7747237de`로 고쳤다. 빌드는 실행하지 않았다.

`apps/editor-native/tests/native_r10_context_boundary.rs`는 `agent_review.rs`·`model_job.rs`·`model_session.rs` 등을 `#[path]`로 직접 컴파일한다. 기본 기능 빌드의 오류 123건은 이 대상에 없는 crate-root 모듈과 스텁에 없는 멤버 때문이었다.

- `review_structure.rs`를 이 대상에도 `#[path]`로 넣었다. 이 파일의 단위 시험 11개는 여기서도 컴파일·실행된다.
- `agent_repeat_titles.rs`와 `agent_table_page_break.rs`의 쪽 나눔 문구는 `crate::comparison_text` 대신 파일 안의 match로 만든다. 이 대상에 두 문서 비교 모듈과 그 엔진 시험을 끌어오지 않기 위해서다. 문구는 같다.
- 시험 파일의 스텁을 현재 코드에 맞췄다. 창 스코프 `LocalConnectionScope`·`LocalSelectionSummaryScope`를 추가했다. 스텁 검토 형식에는 승인 목록용 `structure_units`를 추가했고, 다른 세션이 추가한 다음 메서드도 같은 시그니처로 맞췄다:
  - `StoredSumReview`의 `saves_hwp_copy`·`edit_prompt`·`with_model_proposal`
  - `MonthFillTarget::is_copy_fill`
  - `PositionedNestedCaptionReview`의 `lifecycle`·`lifecycle_prompt`
  - `LayoutAuditTarget::includes_selected_body`
- `PreparedSimpleRow`는 실제 `SimpleRowReview`를 담는 `review` 필드를 가진 구조체 스텁으로 바꿨다.
- 이 대상에서 만들 수 없는 형식은 계속 빈 열거형이다.

확인할 표적: `cargo test --test native_r10_context_boundary`(기본 기능). 기준 커밋에서도 `crate::window::LocalConnectionScope`가 스텁에 없어 이 대상은 이미 컴파일되지 않았을 수 있다. 실제 오류 목록이 아니라 파일 간 참조를 대조해 고쳤으므로, 합본 빌드에서 남는 오류가 있으면 그 목록으로 다시 맞춘다.

## A002 삽입 승인 시험 회귀

통합 `cb8644793` 기본 기능 시험에서 `agent_review::body_paragraph_insert::tests::a002_approved_insert_round_trips_both_formats_in_one_edit`가 실패했다. 원인은 N029 구조 단위가 아니다. 이 파일에서 N029는 `comparison()` 옆에 `structure_units`만 추가했다. 승인 문자열은 이 세션의 기준 `e9481b385`에 이미 들어 있던 `bf14fdecf`(삽입 검토에 문단 수와 위치 표시)가 바꿨다. 바뀐 형식은 `대상 문단 수: N`과 문단마다 `문단 N: 문구`이고, 시험만 예전처럼 문구를 줄바꿈으로 잇는 끝을 기대해 기준 커밋에서도 실패했을 것이다.

형식 변경은 의도된 것이라 제품 문자열은 그대로 두고 시험을 맞췄다. 변경 전은 `대상 문단 수: 1\n문단 2: 앞🧩뒤`, 변경 후는 `대상 문단 수: N`과 `문단 2:`부터 번호가 붙은 새 문단들로 끝나는지 확인한다. 나뉜 문단 하나가 변경이고 나머지가 추가인 구조 단위 수도 함께 확인한다. 빌드는 실행하지 않았다.

## 4차 — 단위를 승인 문자열을 쓰는 자리에 놓기

2026-12-01 · 통합 브랜치 `29d344a0d`를 합친 뒤 `6194d7369`·`73fba1f9b`·`9f37eecd1`과 이 노트의 커밋으로 했다. 빌드·시험은 실행하지 않았다. 3차 "남은 것" 두 가지를 다뤘다.

### 구현한 것

- `review_structure.rs`에 `ReviewTextBuilder`를 추가했다. 생산자가 승인 문자열을 이 빌더로 쓰면 `unit()`을 부른 자리의 UTF-16 길이가 그 단위의 시작 위치가 된다. 단위의 위치 문구와 값도 승인 문자열에 쓰는 같은 문자열·클로저로 만든다. `BuiltReviewText::one_line`은 "위치 · 값" 한 줄짜리 생산자용이다.
- `StructureUnit`에 `placed`를 추가했다. `anchored()`는 놓이지 않은 단위만 찾는다. 그래서 문자열 형식이 바뀌어도 놓인 단위는 직전 단위 위치로 물러나지 않는다.
- `structure_units`를 주는 생산자를 모두 빌더로 옮겼다. 본문·스타일 생산자는 `6194d7369`, 쪽·구역·머리말·바탕쪽·책갈피는 `73fba1f9b`, 표·셀·채우기·계산·중첩 표·창 검토 미리보기는 `9f37eecd1`에서 옮겼다. `agent_edit_controller.rs`의 머리말·바탕쪽 준비도 대상의 `review_text()`로 같은 빌더를 쓴다. 단위를 빌더 밖에서 만드는 곳은 grep으로 확인했을 때 남아 있지 않다.
- 편집기에서 다시 읽는 문구(스타일 적용의 스타일 이름, 다음 스타일의 사용 문단 수, 직사각형 병합의 단어)가 있으면 단위를 그 문구 앞인 0 위치에 둔다. 편집기 없이 단위만 만들어도 위치가 같다.
- 스타일 이름 변경: 캡처 때 옛 이름으로 단위를 만들어 보관한다. 목록에는 `이름: 옛 이름 → 이름: 새 이름`이 나온다.
- 다음 스타일: 준비 때 원본·현재 다음·제안 다음 스타일의 이름표(`이름 (#번호)`)를 보관하고, 승인 문자열과 단위를 둘 다 이 이름표로 만든다. 현재 다음 스타일이 없으면 추가, 있으면 변경이다. 검토 시점에 이름표가 달라졌으면 `ChangedContext`다.

### 추가한 시험(실행 안 함)

- `review_structure::tests::written_units_start_where_their_own_text_is_written`
- `review_structure::tests::a_written_unit_keeps_its_position_when_the_text_format_differs_from_its_location`: 찾아서 놓으면 직전 단위 위치로 물러나는 경우를 함께 확인한다.
- `review_structure::tests::one_line_text_places_the_unit_at_the_start_of_both_panes`
- 기존 `a009_synthetic_style_rename_approval_readback`(`exercise_style_rename`)과 `synthetic_next_style_review_uses_app_revision_and_copy_readback`에 이전 값과 위치 단언을 더했다.

`review_structure` 단위 시험은 14개가 되었고, R10 대상에서도 컴파일된다.

### 주의

- 승인 문자열이 예전과 바이트 단위로 같도록 옮겼지만 빌드·시험으로 확인하지 않았다. 합본 빌드에서 문자열 단언이 있는 기존 시험이 깨지면 해당 생산자의 빌더 호출 순서를 먼저 본다.
- 스타일 적용 단위를 편집기 없이 만들면 스타일을 이름 대신 `#번호`로 가리킨다. 승인 문자열은 이름을 쓴다.
- 단위 위치는 길이 0인 시작점이다. 목록 행을 고르면 시작점으로만 이동하므로 동작은 이전과 같다.

## 교차 검토 (2026-12-02)

통합 브랜치 `0d1c87e2d`를 합친 뒤, nr21-agent-loop와 nr20-accounts가 오늘 추가한 시험을 현재 제품 코드·픽스처와 대조해 읽었다. 빌드·시험은 실행하지 않았다. 제품 코드는 바꾸지 않았다.

### 읽은 시험

모두 40개이다. 37개는 전부 읽었고, 3개는 감시기 규칙만 봤다.

nr21-agent-loop:

- `native_n031_agent_loop`: `g080_*` 2개, `n032_*` 2개, `n031_agent_lists_reads_edits_and_verifies_with_only_approved_addresses_in_both_formats`, `n031_agent_story_run_lists_only_its_approved_story_paragraph`
- `native_g083_agent_ports::g083_agent_edit_facade_writes_mixed_format_ranges_run_by_run_in_both_formats`
- `g129_word_pdf_hwpx_copy` 2개와 `pdf_copy::g129_pdf_copy_keeps_page_order_on_disclosed_default_paper`
- `window_agent_loop_test`: `g083_agent_window_text_port_run_declines_once_then_applies_once_and_undoes_in_both_formats`, `n031_agent_window_span_run_declines_once_then_applies_once_and_undoes_in_both_formats`, 그리고 같은 파일의 `n031_agent_loop_menu_*` 창 시험 3개(감시기만 확인)

nr20-accounts:

- `provider_boundary_tests`: `r09_*` 3개, `g131_*` 3개
- `provider_boundary_wire_tests`: `r09_*` 2개, `g131_*` 2개
- `agent_tool_wire_tests`: `g131_agent_*` 4개
- `model_launch::g131_tests::g131_agent_launch_gives_strict_tool_ports_only_to_tool_capable_models`
- `live_harness_wire_tests`: `n025`~`n028` 4개, `n028_hyperclova_refusals_inside_a_successful_reply_keep_their_own_class`, `n028_managed_route_answers_only_inside_the_policy_and_cancels_while_waiting`
- `n024_window_renewal_runs_once_off_thread_and_reports_a_failure_once`
- `n024_google_account_menu_connects_cancels_restarts_and_disconnects`
- 창 G131 시험 2개(기본 초안, 스타일·스타일마당 가져오기)

없는 항목·시그니처·공개 범위, 오류 변형, 공급자 검증이 거절하는 모델 이름, 프로토콜·대화상자 문구, 값을 붙잡는 Win32 클로저, 기능 게이트는 문제가 없었다. 엄격 도구 지원 모델은 `gpt-4.1-mini`뿐이고 텍스트 포트 시험의 `gpt-4o`는 검증을 통과한다. 데스크톱 클로저는 모두 일반 함수로 바뀐다.

### 고친 시험 (커밋 3개, 시험 4개)

- `95efc8fab`, `n024_google_account_menu_*`: 7단계에서 첫 창을 `WM_CLOSE`로 닫는다. 그때 `WM_DESTROY`가 `PostQuitMessage(0)`를 보내고(`window.rs`, 버리는 창이 아닐 때), 남은 `WM_QUIT`가 8단계 연결 해제 질문 상자의 모달 루프를 드라이버보다 먼저 끝낸다. 닫은 직후 `WM_QUIT`를 꺼내고, 그 메시지가 있었는지도 단언한다.
- `c13044fd9`, 같은 시험: 감시기가 없어서 스크립트가 답하지 못한 상자가 자식 프로세스를 시간 제한 없이 멈출 수 있었다. 두 창 모두에 `ModalWatchdog`를 걸었다.
- `8fbcb4c09`, `n031_agent_loop_menu_*` 창 시험 3개: 같은 이유로 `ModalWatchdog`를 걸었다.

### 제품 문제로 의심하는 것 (고치지 않음)

1. **기관 정책 파일을 두 번 읽음** (`agent_ports.rs` `ApprovedModel::authorized_request`): 지문을 비교할 때 한 번 읽고, `check_configured_request`가 다시 열어 판정한다. 두 읽기 사이에 파일이 바뀌면 검토하지 않은 내용으로 턴이 허용될 수 있다. 한 번 읽은 버퍼로 지문과 판정을 함께 해야 한다.
2. **좁은 원본 용지의 DOCX 표 사본** (G129, `docx_copy.rs` `save`): 원본 용지로 문서를 만들면서 표 너비는 32,000 HWPUNIT로 고정되어 있다. 본문 폭이 그보다 좁은 용지(A5 세로 등)는 검토에서 `preserved_paper: true`로 보이지만, 저장할 때 표 너비 오류로 실패할 수 있다. 엔진 한도 수치는 직접 확인하지 않았다.
3. **거절된 Google 갱신의 반복** (N024, `model_job_google_account.rs` `access_for`): 실패를 한 번 보고한 뒤에도 기록이 그대로면, 다음 Gemini 요청이 또 갱신을 시작한다. 그래서 요청마다 보고와 거절될 갱신이 번갈아 일어날 수 있다. `invalid_grant` 뒤 기록이 남는지는 확인하지 않았다.

참고로 남긴다:

- `StrictToolPort::supports_strict_tool`의 기본값이 `true`라 새 실제 포트가 재정의를 빠뜨리면 G131 확인을 건너뛴다.
- `RENEWAL_FAILURE`·`RENEWING`가 등록과 묶이지 않은 프로세스 전역 값이다.
- 여러 구역 DOCX에는 마지막 구역의 용지 하나만 쓰는데, 안내 문구는 손실을 밝히지 않는다.

## 교차 검토 2 (2026-12-02)

통합 브랜치 `8d35ffcbf`를 합친 뒤, nr23-forms(`claude/nr23-forms-0ef9e6`)가 0시 이후 커밋한 것을 합친 코드와 대조해 읽었다. 대상은 코드 커밋 2개(`ccfa4a259`, `843e77227`)와 노트 커밋 3개(`d00163896`, `cd0e32de2`, `34b154ccd`)이다. 빌드·시험은 실행하지 않았고 제품 코드는 바꾸지 않았다.

| 대상 | 판단 |
| --- | --- |
| `843e77227` 거절 알림 빌림 수정(`window_basic_draft_agent.rs`) | 맞음. 거절 세 곳이 `let`으로 결과를 먼저 받아, `set_notice` 전에 미리보기 빌림이 끝난다. 남은 빌림도 알림 전에 풀린다: `if` 조건 임시값은 블록 전에, `current` 클로저의 꼬리 임시값은 클로저가 돌아올 때, `let` 문 임시값은 문 끝에서. `set_notice`는 `try_borrow_mut`이 실패하면 아무것도 보이지 않으므로, 이 수정으로 거절 알림이 보이게 된다. |
| `g089_agent_window_fills_declines_approves_and_undoes_a_basic_letter_in_both_formats` | 맞음. 메뉴 ID 2310 단언, 초안 종류 창, 공용 동의 driver(처음 사실이 비어 있지 않아 그대로 감), 엄격 도구 루프백, 정책 `prompt`만 허용을 확인했다. 정책 허용은 `with_transmission_policy(…, false)`와 정책 한 번 읽기 수정 뒤에도 그대로다. 검토 창 제목, 목록 컨트롤 127, 구조 줄 `[본문 문단] 구역 1 · 문단 N — 추가`가 맞다. 공문 본문은 `business_form.rs` 틀에 붙임 하나(` / 붙임: …`)가 붙은 것이고 빈 `enclosure2`는 빠진다. 승인 뒤 리비전 +1이다. 실행 취소 뒤에는 현재 판본에서 읽고 이전 판본과 비교하지 않는다. 감시기·`fail_on_modal_hook_failure`가 있고 클로저는 아무것도 잡지 않는다. |
| `g089_agent_window_refusals_before_sending_show_their_notices_in_both_formats` | 맞음. 글이 있는 문단 처음의 캐럿은 `agent_body_insert_position`을 지나 빈 문단 검사에서 거절된다. 글자 선택은 `body_insertion`의 `selected_bytes`로 위치를 얻지 못해 첫 거절이 난다. 두 알림 상수가 제품 문자열과 같고 대화상자·요청·리비전 변화가 없다. 감시기가 있다. |

읽은 것은 3건이고 고친 것은 0건, 의심되는 제품 결함은 0건이다.

참고로, 1차 교차 검토에서 의심했던 항목은 오늘 다른 세션이 고쳤다:

- 정책 한 번 읽기: `22091ec53`
- 거절된 Google 갱신 기록 삭제: `e46447214`
- `supports_strict_tool` 기본값 `false`: `a781418b9`
- 계정별 갱신 상태: `bf58c459e`
- 좁은 용지의 DOCX 표 너비: `e16d96ab6`
- 여러 구역 용지 안내: `b1e34294f`

이 브랜치의 참고 자료 질문 경로는 `strict_turn_port`로 OpenAI 어댑터를 쓴다. 이 어댑터는 도구 지원표로 답하므로 기본값 변경의 영향이 없다.
