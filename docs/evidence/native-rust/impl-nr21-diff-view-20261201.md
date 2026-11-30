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
