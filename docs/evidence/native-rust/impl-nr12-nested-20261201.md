# NR-12 중첩 표·병합 셀 Agent 구현 노트 (N006·N004)

2026-12-01 · 브랜치 `claude/nr12-nested-c500a2` (기준 `e9481b385`) · **빌드·시험 미실행**

규칙에 따라 이 세션에서는 `cargo` 빌드·검사·시험, 래퍼 빌드, Windows GUI 시험을 실행하지 않았다. 아래 시험은 작성만 했다. 합본 빌드에서 처음 실행되므로 컴파일 오류나 실패가 나올 수 있다.

| 커밋 | 내용 |
| --- | --- |
| `60ef74ae1` | N006 Agent 캡션 추가·삭제, 깊이 2 이상 대상 식별 |
| `5fe6f8eab` | N006 시험 보정: 새 사본에서 시작하고 한 글줄 캡션 사용 |
| `c94d03903` | N004 세로·사각 병합 주 셀의 같은 길이 Agent 편집, 승인 전 사본 시도 |
| `d36d4ba16` | N004 수동 1753 기존 시험을 두 행 병합 주 셀 편집으로 갱신 |

## N006 중첩 표 Agent 조회·경로·편집

### 구현한 사용자 동작

1. **AI 메뉴로 깊이 1 중첩 표의 위·아래 캡션 추가**
   - 메뉴: 1961 `OpenAI 중첩 표 위쪽 캡션 추가 제안…`, 1962 `…아래쪽 캡션 추가 제안…`.
   - 사용자가 셀을 선택하고 캡션 한 줄을 이 장치에서 입력한다. 입력 규칙은 앞뒤 공백 없음, 160자 이하, 제어문자·개체문자 없음이다.
   - 모델에는 고정 문구와 슬롯 0 도구(`create_nested_top_caption`, `create_nested_bottom_caption`)만 보낸다. 캡션·파일명·표 주소는 보내지 않는다.
   - 응답 뒤 편집 승인 창에서 "캡션 없음 → 새 캡션"을 비교한 뒤 적용한다.
2. **AI 메뉴로 기존 위·아래 캡션 삭제**
   - 메뉴: 1963 `…위쪽 캡션 삭제 제안…`, 1964 `…아래쪽 캡션 삭제 제안…`.
   - 입력 없이 저장된 캡션을 확인하고 같은 방식으로 승인한다.
3. **승인 묶기와 거절**
   - 승인은 문서 탭·업무 범위·리비전·편집기·선택 셀·바이트 위치·쪽 배치·원본 지문에 묶인다.
   - 다른 업무, 다른 셀로 이동한 캐럿, 원본 교체, 이미 적용한 승인의 재사용은 거절하고 문서와 이력을 그대로 둔다.
   - 반대 상태(캡션이 이미 있는데 추가, 없는데 삭제)와 잘못된 입력은 요청 전에 막는다.
4. **승인 전 사본 시도**
   - 승인 전에 현재 문서를 같은 형식으로 인코딩·재열기한 사본에서 같은 작업을 실행한다.
   - 쪽 수, 선택 셀 문구, 캡션 외 모든 글줄·셀이 그대로인지 확인한다. 엔진 쪽은 기존 `create/remove_nested_vertical_caption`이 같은 형식 재열기와 배치를 다시 검증한다.
5. **깊이 2 이상 중첩 셀의 대상 식별(새 설계)**
   - 메뉴: 1965 `깊은 중첩 셀 경로 확인·읽기…`, 1966 `깊은 중첩 셀 한 줄 바꾸기…`. 기존 1700은 깊은 셀에서 이 읽기로 연결된다.
   - 식별 근거는 세 가지다.
     - 본문 문단부터 선택 셀까지의 전체 소유 경로(단계마다 컨트롤·행·열·문단).
     - 현재 쪽에서 단계마다 칠해진 셀 사각형 하나씩, 그리고 주소에서 다시 계산한 캐럿이 클릭 위치·선택 셀 안에 있는지.
     - 경로와 셀 문구의 SHA-256 식별 지문.
   - 확인 창에는 단계별 경로와 지문 12자리를 표시한다. 읽기·변경 직전에 세 근거를 모두 다시 계산한다.
   - 같은 행·열·문구가 위아래 단계에 반복돼도 다른 대상으로 구별한다.
   - 한 줄 바꾸기는 기존 깊이 1 단어 교체와 같은 사본 저장·재열기 검증(HWP 300 HWPUNIT 이동 보정 포함)을 거친다.
   - 깊이 2 이상의 캡션 편집은 열지 않았다. 엔진의 캡션 배치 증명이 깊이 1 경로만 지원한다.
6. **수동 1937·1933**
   - 기존 구현에 같은 표의 추가 → 취소 → 승인 → 저장·재열기 → Undo/Redo → 같은 표에서 삭제 → Undo를 확인하는 실창 시험을 추가했다.

### 바꾼 파일

| 파일 | 변경 |
| --- | --- |
| `apps/editor-native/src/preview/nested_caption_lifecycle.rs` | 새 파일. 캡션 추가·삭제 대상과 사본 시도 |
| `apps/editor-native/src/preview/deep_nested_target.rs` | 새 파일. 깊이 2 이상 대상 식별·읽기·한 줄 바꾸기 |
| `apps/editor-native/src/window_nested_caption_lifecycle.rs` | 새 파일. Agent 캡션 추가 입력 |
| `apps/editor-native/src/window_deep_nested_cell.rs` | 새 파일. 깊은 셀 확인 창 |
| `apps/editor-native/src/preview/nested_table_read.rs` | `Create`·`Remove` 연산, 모듈 선언, "캡션 없음" 비교문 |
| `apps/editor-native/src/window_selection_read.rs` | Agent 요청 분기, 1700의 깊은 셀 분기, 모듈 선언 |
| `apps/editor-native/src/window.rs` | `ModelCommand::PositionedNestedCaption` 페이로드 타입, 메뉴 분기 6줄 |
| `apps/editor-native/src/document_menu.rs` | `MenuCommand` 1961–1966, 메뉴 항목, ID 시험표(1932·1933·1937 포함) |
| `apps/editor-native/src/model_job.rs` | 생성·삭제 요청의 고정 문구와 공급자 호출 분기 |
| `apps/editor-native/src/model_runtime/openai_bookmark.rs` | 고정 문구 4개, `nested_caption_lifecycle_wire`, `generate_nested_caption_lifecycle` |
| `apps/editor-native/tests/support/nested_caption_audit_fixture.rs` | `isolated_captionless_nested_table`, `isolated_removable_bottom_caption` |

### 작성한 시험 (합본 빌드 표적)

**`preview::nested_table_read::nested_caption_lifecycle::tests`** (기본 `cfg(test)`)
- `n006_new_caption_line_rejects_blank_long_and_control_text`
- `n006_caption_difference_requires_every_other_run_and_cell`
- `n006_agent_bottom_caption_creation_and_removal_round_trip_in_both_formats`
- `n006_agent_top_caption_creation_and_removal_round_trip_in_both_formats`
- `n006_agent_bottom_caption_removal_rejects_a_moved_caret_and_keeps_neighbor_cells_in_both_formats`

**`preview::nested_table_read::deep_nested_target::tests`** (기본, 픽스처 `nested-cell-state.hwpx`)
- `n006_chain_fingerprint_separates_levels_cells_and_text`
- `n006_deep_target_binds_chain_frames_and_fingerprint_in_both_formats`
- `n006_deep_word_replacement_changes_only_the_selected_level_in_both_formats`

**`native-isolated-desktop-tests` 기능**
- `window_selection_read::window_nested_caption_lifecycle_test::native_n006_creates_and_deletes_bottom_caption_on_one_nested_table`
- `window_selection_read::window_nested_caption_lifecycle_test::native_n006_creates_and_deletes_top_caption_on_one_nested_table`

**`model-loopback-tests` 기능**
- `…::nested_top_caption_wire::lifecycle::native_openai_n006_nested_caption_creation_and_removal`
- 합성 WinHTTP 시험이다. HWP·HWPX × 추가·삭제 × 위·아래를 모두 실행한다.
- 다루는 경우: 반대 상태, 잘못된 입력, 전송 거절, 잘못된 도구, 인자 주입, 중복 호출, 승인 거절, 셀 이동, 원본 교체, 적용·재사용 거절·Undo/Redo·재열기.

### 남은 것

- 위 시험의 첫 실행(합본 빌드).
- 실제 OpenAI·로컬 Qwen 호출: 외부 환경 필요.
- 깊이 2 이상 캡션의 배치 증명(엔진 작업).
- 여러 쪽 문서의 캡션 추가·삭제(엔진이 한 쪽만 허용).
- 한글 2024와의 독립 비교: 외부 환경 필요.

## N004 기존 병합 원본의 후속 Agent 셀 편집

### 구현한 사용자 동작

1. **세로·사각 병합 주 셀의 같은 길이 편집 확대**
   - 이전 범위: HWPX, 정확한 2×2, 주 셀 문단 하나.
   - 새 범위: 행을 둘 이상 걸치는 모든 주 셀(세로·사각 병합)의 지정 문단. HWP·HWPX 모두, 한 쪽 문서에 한한다.
   - 같은 글자 수·UTF-16 길이일 때만 바꾼다. 다음을 모두 확인하지 못하면 원복한다.
     - 대상 셀 내용을 뺀 쪽 렌더 프레임이 그대로일 것.
     - 같은 형식으로 저장·재열기한 뒤 문구·모양 ID·쪽 렌더·자원이 같을 것.
   - 수동 1753과 Agent 1615·1649가 같은 엔진 경로를 쓴다.
2. **승인 전 거절**
   - Agent 병합 셀 교체 제안을 검토 창에 띄우기 전에 버리는 사본에서 시도한다.
   - 기존 병합이 지킬 수 없는 제안(예: 세로 병합 주 셀의 길이 변경)은 승인 창 없이 거절하고 원본·이력을 보존한다. 이전에는 승인 뒤 적용 단계에서야 실패했다.
3. **안내 문구**
   - "가로 병합 셀" 안내와 메뉴 이름을 "병합 셀"로 바꿨다.
4. **병합 표의 다른 셀 편집과 후속 편집(시험으로 고정)**
   - 기존 가로 병합이 있는 표의 일반 셀을 Agent(1811 경로)로 바꾼 뒤, 같은 병합 주 셀을 다시 Agent로 편집한다.
   - 병합 구조, 이전 리비전 대상 거절, 두 단계 Undo를 확인한다.

### 바꾼 파일

| 파일 | 변경 |
| --- | --- |
| `engine/rhwp-wrap/src/rhwp/table_spans.rs` | `vertical_primary_shape` 일반화, HWP 재열기 분기, 프레임 대상 셀 일반화, 시험 모듈 선언 |
| `engine/rhwp-wrap/src/rhwp/table_spans_followup_tests.rs` | 새 파일 |
| `apps/editor-native/src/agent_split_primary.rs` | `ReplacePrimaryTarget::propose`의 사본 시도, 시험 모듈 선언 |
| `apps/editor-native/src/n004_spanning_primary_agent_test.rs` | 새 파일 |
| `apps/editor-native/src/window_tabs_test.rs` | 기존 1753 시험의 세로 병합 부분을 거절 대조에서 같은 길이 편집 성공으로 바꿈 |
| `apps/editor-native/src/window.rs` | 안내 문구 1줄 |
| `apps/editor-native/src/document_menu.rs` | 메뉴 이름 1줄 |

### 작성한 시험

**rhwp-wrap `rhwp::table_spans::followup_tests`**
- `n004_vertical_primary_in_three_rows_hwpx`
- `n004_vertical_primary_in_three_rows_hwp`
- `n004_rectangle_primary_in_three_by_three_hwpx`
- `n004_rectangle_primary_in_three_by_three_hwp`
- `n004_spanning_primary_is_refused_in_a_new_unsaved_document`

**편집기 `agent_review::agent_split_primary::spanning_primary_agent_test`**
- `n004_agent_vertical_primary_refuses_length_change_before_approval_in_both_formats`
- `n004_agent_cell_beside_existing_merge_keeps_the_merge_in_both_formats`

**편집기 `window_tabs_test`** (`native-isolated-desktop-tests`)
- `native_merged_primary_paragraph_replacement_round_trips_both_formats`: 갱신

### 통합 담당 확인 사항

- **HWP 세로·사각 병합의 재열기 렌더 비교가 실제로 같은지 확인되지 않았다.**
  - 다르면 엔진이 원복하며 거절한다. 이 경우 `_hwp` 시험 두 개, 앱 시험의 HWP 분기, `window_tabs_test` 갱신분의 HWP 분기가 실패한다.
  - 실패하면 HWP 분기를 되돌리지 말고 차이 원인을 기록해 달라. 이전 HWP 병합 셀 줄 위치 문제와 같은 종류일 수 있다.
- **부수 효과: Agent 분할(1614) 후보가 넓어진다.**
  - `SplitPrimaryTarget::capture`는 정확한 2×2 HWPX가 아니면 `merged_primary_paragraph`로 대상을 거르고 있었다.
  - 이제 세로·사각 병합 주 셀도 그 검사를 통과한다. 실제 분할 여부는 기존 `can_edit_table_span`과 사본 검증이 결정한다.
  - 수동 분할이 이미 허용하는 범위만 열리지만, N003 회귀 시험이 이 변화로 바뀌는지 확인해 달라.
  - 이때 분할 비교문은 정확한 2×2 HWPX가 아니면 "가로 병합 셀"로 표시된다.
- **`ReplacePrimaryTarget::propose` 시점 변경**
  - 이제 문서를 한 번 인코딩해 사본에서 편집을 시도한다.
  - 이전에 적용 단계에서 실패하던 제안이 제안 단계 `InvalidReplacement`로 바뀐다.

### 남은 것

- 여러 쪽 문서와 여러 쪽에 걸친 병합 셀.
- 길이가 바뀌는 세로·사각 병합 편집.
- 누름틀·탭·번호 등 복합 제어가 든 세로 병합 문단. 비대상 레코드 저장 보존 계약이 먼저 필요하다.
- 한글 2024 독립 비교: 외부 환경 필요.

## 통합 때 충돌 가능성이 있는 공유 파일

| 파일 | 이 브랜치의 변경 | 충돌 가능성 |
| --- | --- | --- |
| `apps/editor-native/src/window.rs` | 447행 페이로드 타입, 1695행 부근 메뉴 분기, 1549행 부근 2줄, 1930행 안내 1줄 | 모든 메뉴 분기 추가와 근접 |
| `apps/editor-native/src/document_menu.rs` | 열거값 6개, 메뉴 항목 6개, ID 시험표 9줄, 메뉴 이름 1줄 | ID 1961–1966을 다른 세션이 쓰지 않는지 확인. 예약 내용은 공유 노트 `nr12-nested-menu-ids.md` |
| `apps/editor-native/src/model_job.rs` | `PositionedNestedCaption` 분기 앞 가드 2곳 | 낮음 |
| `apps/editor-native/src/model_runtime/openai_bookmark.rs` | `generate_nested_top_caption` 아래 함수 추가 | 낮음 |
| `engine/rhwp-wrap/src/rhwp/table_spans.rs` | 병합 주 셀 경로 4곳, 파일 끝 모듈 선언 | N007(병합 행·열)과 같은 파일일 수 있음 |
| `apps/editor-native/src/window_tabs_test.rs` | 248–266행 | 낮음 |
| `apps/editor-native/src/window_agent_nested_top_caption_wire_test.rs` | 파일 끝 모듈 선언 2줄 | 낮음 |

## 2차 (통합 담당 요청: 노트의 남은 항목 구현)

이번에도 빌드·시험은 실행하지 않았다. 항목마다 시작 전에 `claude/native-integration-20261201`을 합쳤다.

| 커밋 | 내용 |
| --- | --- |
| `1a1fa124b` | N004 길이 변경·여러 쪽·쪽을 넘는 병합 셀·세로 병합 누름틀, 저장 사본 비대상 레코드 계약 |
| `736f92808` | N006 여러 쪽 문서의 캡션 추가·삭제 (엔진 패치 `…-n006-pages.patch`) |
| `1336a41b3` | N006 깊이 2 이상 표의 캡션 추가·삭제 (엔진 패치 `…-n006-deep-captions.patch`) |

### N004 2차

**구현한 사용자 동작**

- **길이가 바뀌는 세로·사각 병합 편집**
  - 같은 길이 조건을 없앴다. 대신 모든 쪽의 렌더 프레임이 그대로인지 확인한다(대상 셀 내용만 제외).
  - 대상 셀 글자가 칠해진 셀 조각 밖으로 나가면 거절한다.
  - 행이 커지는 긴 문구는 원복·거절된다.
  - 빈 문단으로 바꾸는 것은 계속 거절한다.
- **여러 쪽 문서**
  - 한 쪽 문서 조건을 없앴다. 64쪽 이하 문서에서 모든 쪽 렌더 프레임과 같은 형식 재열기의 모든 쪽 렌더를 비교한다.
- **쪽을 넘는 병합 셀**
  - 행을 걸치는 주 셀에 한해 표 쪽 나눔(셀·행 단위)을 허용한다.
  - 여러 쪽에 걸친 표는 처음 그려진 쪽을 대표 쪽으로 쓴다.
  - 셀의 모든 조각에서 내용을 뺀 프레임을 쪽마다 비교한다.
- **복합 제어가 든 세로 병합 문단**
  - 세로·사각 병합 주 셀의 누름틀 밖 문구 교체(1919·Agent)를 열었다.
  - 탭·번호·누름틀이 든 형제 문단은 기존 형제 증거(`sibling_evidence`) 검사를 그대로 받는다.
- **저장 사본 비대상 레코드 계약** (`saved_difference_is_target_only`)
  - 편집 전·후 문서를 각각 같은 형식으로 저장·재열기한다.
  - 두 사본은 다음만 달라야 한다.
    - 대상 문단의 문자열과 그 파생 레코드(글자 수·오프셋·범위 태그·필드 범위).
    - 대상 셀 문단들의 줄 배치.
  - 다른 구역·자원·대상 표 밖 구역·다른 셀·다른 문단 레코드는 같아야 한다.
  - 세로·사각 병합의 문단 교체와 누름틀 밖 교체에 적용했다.

**바꾼 파일**

| 파일 | 변경 |
| --- | --- |
| `engine/rhwp-wrap/src/rhwp/merged_primary_contract.rs` | 새 파일. 쪽 프레임, 같은 쪽 비교, 저장 사본 계약 |
| `engine/rhwp-wrap/src/rhwp/table_spans.rs` | `merged_primary_source_for`, `replace_merged_primary_paragraph`, `replace_merged_primary_field_tail`. `vertical_primary_frame` 삭제 |
| `engine/rhwp-wrap/src/rhwp/table_spans_followup_tests.rs` | 시험 갱신 |
| `apps/editor-native/src/n004_spanning_primary_agent_test.rs` | 시험 추가 |
| `apps/editor-native/src/window_tabs_test.rs` | 거절 입력을 행이 커지는 문구로 바꿈 |

**작성·갱신한 시험**

rhwp-wrap `rhwp::table_spans::followup_tests`:
- `n004_vertical_primary_changes_length_within_its_rows_hwpx`, `…_hwp`
- `n004_rectangle_primary_changes_length_within_its_rows_in_both_formats`
- `n004_page_frames_refuse_text_outside_the_primary_and_cover_every_page`
- 기존 다섯 개(행이 커지는 문구 거절과 저장 사본 계약 확인 추가)

rhwp-wrap `rhwp::table_spans::tests`:
- `n004_vertical_primary_hwpx_replaces_one_equal_length_paragraph`: 거절 입력을 행이 커지는 문구로 바꿈

편집기 `agent_review::agent_split_primary::spanning_primary_agent_test`:
- `n004_agent_vertical_primary_refuses_row_growth_before_approval_in_both_formats` (이름 변경)
- `n004_agent_vertical_primary_changes_length_within_its_rows_in_both_formats`
- `n004_agent_vertical_primary_in_a_two_page_document_keeps_the_next_page_in_both_formats`
- `n004_agent_vertical_primary_across_a_page_break_in_both_formats`
- `n004_agent_field_tail_in_a_vertical_primary_keeps_the_field_in_both_formats`: 필드 시료를 HWPX 수정으로 세로 병합으로 바꿈

`window_tabs_test::native_merged_primary_paragraph_replacement_round_trips_both_formats`: 갱신

**통합 때 확인할 것**

- `saved_difference_is_target_only`는 실패하면 거절하는 쪽으로 동작한다. 저장 경로에 매번 달라지는 값이 있으면 정상 편집도 거절된다. 그러면 위 성공 시험들이 실패하니, 차이가 난 필드를 기록해 달라.
- 쪽을 넘는 시험은 60행 표, 40행 세로 병합, 셀 단위 쪽 나눔이 실제로 두 쪽에 걸치는지를 먼저 단언한다. 전제가 실패하면 시료 크기 문제다.
- 1차의 부수 효과(Agent 분할 1614 후보 확대)는 쪽을 넘는 병합 셀에도 이어진다.

**남은 것**

- 대상 문단 자체의 탭·번호 문단 편집. 가로 병합도 거절하는 범위다.
- 64쪽을 넘는 문서.
- 한글 2024 독립 비교: 외부 환경 필요.

### N006 2차

**구현한 사용자 동작**

- **여러 쪽 문서의 캡션 추가·삭제**
  - 코어는 소유 셀이 한 번만 그려진 쪽을 찾는다. 그 쪽의 글줄·개체·용지로 배치를 증명한다.
  - 쪽 번호와 쪽 수를 배치 증거에 넣어, 편집 뒤 바뀌면 거절한다.
  - 래퍼는 대상 쪽이 아닌 모든 쪽의 배치를 편집 전·후에 비교한다. 재열기에서도 모든 쪽의 배치·셀 투영을 비교한다.
  - 수동 1932·1937·1933·1843과 AI 1961–1964가 같은 엔진 경로를 쓴다.
- **깊이 2 이상 표의 캡션 추가·삭제**
  - 코어의 2단계 고정 경로를 경로 순회로 바꿨다. 일반화한 것은 소유 표 경로·캡션 경로·이야기 경로·대상 셀 글줄 판별이다.
  - 조상 표는 stableIndex 대신 "소유 셀을 감싸는 표 개체"로 식별해 장애물에서 뺀다.
  - 래퍼는 경로를 따라 대상 표를 찾는다.
  - AI 메뉴 1961–1964는 깊은 셀도 받는다. 대상은 1차의 경로·셀 위치·지문 식별로 묶는다.
  - 승인 비교문에 "중첩 깊이 N · 부모 셀 경로"를 표시한다.
- **엔진 패치**
  - `engine/patches/` 끝에 두 개를 추가했다(z 220개·221개 접두).
  - 패치가 적용된 원본(`source-d92435920afca0e9`) 사본에 `git -c core.autocrlf=true apply --check --whitespace=error-all`로 차례로 적용되는 것만 확인했다.

**바꾼 파일**

| 파일 | 변경 |
| --- | --- |
| `engine/patches/z…(220)-n006-pages.patch` | 새 파일 |
| `engine/patches/z…(221)-n006-deep-captions.patch` | 새 파일 |
| `engine/rhwp-wrap/src/rhwp/table_projection.rs` | 캡션 추가·삭제의 쪽·깊이 조건, 모든 쪽 비교, 경로 순회 보조 함수 |
| `apps/editor-native/src/preview/nested_caption_lifecycle.rs` | 깊은 셀 수용, 시험 |
| `apps/editor-native/src/preview/deep_nested_target.rs` | `selected_deep_nested_address` |
| `apps/editor-native/src/preview/nested_table_read.rs` | 깊이 무관 비교문 |
| `apps/editor-native/tests/support/nested_caption_audit_fixture.rs` | 여러 쪽 시료, 2단계 시료 |

**작성한 시험** (편집기 `preview::nested_table_read::nested_caption_lifecycle::tests`)

- `n006_agent_caption_lifecycle_keeps_later_pages_of_a_multi_page_document_in_both_formats`
- `n006_agent_caption_lifecycle_on_a_two_level_nested_table_in_both_formats`

**남은 것**

- 수동 메뉴 1932·1937·1933·1843의 깊이 2 이상 진입. 창 쪽 대상 핸들이 아직 깊이 1이다. 엔진·AI 경로는 열렸다.
- 표가 2쪽 이후에 있는 여러 쪽 시료. 코어는 쪽을 가리지 않지만 시험 시료가 첫 쪽만 다룬다.
- 깊이 2 이상 캡션 문구 바꾸기(1826·1834·1839·1832·1835·1840). 기존 편집 증명이 깊이 1 전용이다.
- 한글 2024 비교: 외부 환경 필요.

## 3차 (통합 담당 요청: 수동 캡션 메뉴의 깊이 2 이상 진입)

빌드·시험은 실행하지 않았다. 시작 전에 통합 브랜치를 합쳤다. 엔진 원본은 고치지 않았다. 2차 패치 두 개가 깊은 경로를 이미 처리한다.

| 커밋 | 내용 |
| --- | --- |
| `1bf15089b` | 수동 1932·1937·1933·1843의 깊이 N 진입 |

### N006 3차

**구현한 사용자 동작**

- 수동 메뉴로 두 단계 이상 중첩된 표의 위·아래 캡션을 추가하거나 삭제한다. 메뉴는 1932(위쪽 추가), 1937(아래쪽 추가), 1843(위쪽 삭제), 1933(아래쪽 삭제)이다.
- 대상 핸들 확장:
  - 창의 캡션 명령은 새 `capture_nested_caption_target`으로 대상을 잡는다. 깊이 1 셀은 기존 방식대로, 깊이 2 이상 셀은 1차의 경로·셀 위치 식별로 묶는다.
  - `read_nested_table_target`은 같은 판별(`selected_caption_address`)로 다시 확인한다.
  - 깊이 1 핸들은 깊은 선택과 일치하지 않는다. 깊은 핸들은 같은 낱말의 위 단계 셀로 캐럿이 옮겨가면 무효가 된다.
- 확인 창 위치 문구는 깊이와 단계별 소유 셀(본문 표 → n단계 중첩 표 → 선택 셀)을 표시한다. 깊이 1 문구는 그대로다.
- 범위 경계: 셀 읽기(1700)·한 줄 바꾸기(1797)·반복 치환 기록은 깊이 1 핸들(`capture_nested_table_read`)을 계속 쓴다. 깊은 셀 읽기·바꾸기는 1차의 1965·1966이 맡는다.
- AI 1961–1964도 같은 판별 함수를 쓰도록 정리했다.

**바꾼 파일**

| 파일 | 변경 |
| --- | --- |
| `apps/editor-native/src/preview/nested_caption_lifecycle.rs` | `selected_caption_address`, `capture_nested_caption_target`, 시험 |
| `apps/editor-native/src/preview/nested_table_read.rs` | 깊이 무관 위치 문구, `read_nested_table_target` 재확인 |
| `apps/editor-native/src/window_selection_read.rs` | 캡션 추가·삭제 처리기의 대상 수집 2줄 |
| `apps/editor-native/src/window_nested_caption_lifecycle_test.rs` | 깊은 변형 |

**작성한 시험**

- `preview::nested_table_read::nested_caption_lifecycle::tests::n006_manual_caption_target_reaches_a_two_level_table_in_both_formats`: 기본 `cfg(test)`
- `native-isolated-desktop-tests` 기능:
  - `window_selection_read::window_nested_caption_lifecycle_test::native_n006_creates_and_deletes_bottom_caption_two_tables_deep`
  - `window_selection_read::window_nested_caption_lifecycle_test::native_n006_creates_and_deletes_top_caption_two_tables_deep`
  - 기존 깊이 1 시험 두 개는 같은 함수에 `deep=false`로 남았다.

**남은 것**

- 깊이 2 이상 캡션 문구 바꾸기(1826·1834·1839·1832·1835·1840). 엔진의 기존 캡션 편집 증명(`replace_nested_caption_checked`, 증거 다이제스트)이 깊이 1의 조상 한 단계로 고정돼 있어 별도 엔진 작업이 필요하다.
- 2쪽 이후에 있는 표를 쓰는 여러 쪽 시료.
- 한글 2024 비교: 외부 환경 필요.

## 시험 실패 수정: `table_nested.rs` 중첩 가로 병합·분할

**대상 시험**

- `engine/rhwp-wrap/tests/table_nested.rs::nested_horizontal_merge_and_split_preserve_unequal_tracks_and_outer_content`
- 81행 `split_nested_table_cell(...).unwrap()`이 `UpdateFailed`로 실패했다.
- 통합 담당이 `f17014f43`과 기준 `e9481b385` 모두에서 실패를 확인했다. 이 세션은 시험을 실행하지 않았다.

**원인(코드·이력 근거, 실행 확인 전)**

1. 이 시험은 2026-11-24(`08cf3a538`)에 작성된 뒤 바뀌지 않았다. HWPX로 연 문서에서 병합한 뒤 HWP와 HWPX로 각각 저장·재열기하고 분할한다. 첫 반복이 HWP다.
2. 2026-11-26 `411cbf817`("Roll back nested HWP spans with reopen layout drift")이 실패하면 거절하는 검사를 넣었다. HWP로 연 문서의 중첩 표 병합·분할은 같은 형식 저장본을 다시 열어 실제 배치(`verify_split_page`)가 같을 때만 적용하고, 다르면 원복해 `UpdateFailed`를 낸다. 같은 커밋이 앱 시험 `native_nested_span_boundary.rs`를 "G132 시료에서도 HWP 편집이 원복된다"로 바꿨다.
3. 2026-11-28 `a198f7661`("Preserve nested table spacing across native HWP span edits")이 바깥 표가 놓인 본문 문단의 행 간격을 보존해 HWP 편집을 다시 열었다. 다만 그 대상은 좁은 G132 모양뿐이다. 조건은 엔진 `nested_tac_spacing.rs`의 `outer_table`·`host_row`에 있다(구역 첫 문단의 `[구역 정의, 단 정의, 표]`, 글자처럼 취급하는 한 행 표, 빈 문자열). 앱 시험은 `g132_hwp_narrow_span_round_trips_with_one_history_entry`로 바뀌었다.
4. 이 래퍼 시험의 HTML 붙여넣기 시료는 그 모양으로 만든 것이 아니다. 그래서 HWP 반복의 분할이 저장 재열기 배치 비교에서 원복될 수 있다. 계획 단계(`plan_nested_span`)였다면 `UnsupportedContent`가 나와야 하므로, `UpdateFailed`는 적용 단계 검증에서 난 거절과 맞는다.
5. 판정: 원래 계약(HWP에서도 항상 적용)이 11-26 이후 바뀐 것이다. 결함이 아니라 의도된 거절로 보고, 엔진은 고치지 않았다.

**시험 수정** (`2ab47160a`)

- 분할 전에 `can_edit_nested_table_span(address, 0, 0, None)`이 참인지 단언한다. 거절이 계획이 아니라 적용 단계에서 났음을 고정한다.
- HWPX: 분할 성공과 기존 단언(`assert_nested`)을 그대로 요구한다.
- HWP: 둘 중 하나여야 한다.
  - 성공하면 기존 단언을 요구한다.
  - `UpdateFailed`이면 두 형식의 인코딩이 분할 전과 같아야 한다(원복·무변경). 이때 "HWP: split rolled back by the same-format reopen layout check"를 출력한다.
- 그 밖의 오류나 HWPX 실패는 형식과 오류를 담아 실패한다.

**통합 담당 확인 사항**

- 다시 실행해 HWP 반복이 어느 분기로 갔는지(출력 줄) 기록해 달라.
- HWPX 반복도 실패하면 위 추정과 다른 원인이다. 패닉 문구에 형식과 오류가 나오니 그대로 전해 주면 이어서 보겠다.
- 범용 HTML 표 모양에서 HWP 중첩 분할을 실제로 적용하려면 `a198f7661`의 간격 보존 범위를 넓히는 엔진 작업이 필요하다. 이는 별도 범위다. (4차에서 정정: 이 시료는 G132 허용의 전제 밖일 가능성이 높다. 아래 '4차' 2번 참고.)

## 4차 (통합 담당 요청: 깊이 2 이상 캡션 문구, HWP 중첩 분할 간격 보존 확장)

빌드·시험은 실행하지 않았다. 시작 전에 통합 브랜치를 합쳤다(`6db17e4fb`까지 빨리 감기).

| 커밋 | 내용 |
| --- | --- |
| `2a183889a` | 깊이 2 이상 캡션 문구 바꾸기. 래퍼 편집 증명을 소유 사슬 전체로 넓히고 수동·AI 메뉴 대상을 바꿈 |
| `7365bc607` | HWP 중첩 분할 배치 차이 진단 프로브(무시 시험) |

### 1. 깊이 2 이상 캡션 문구 바꾸기 (1826·1834·1839·1832·1835·1840)

**엔진 패치가 필요 없었던 이유**

- 고정 엔진은 중첩 표 캡션 줄에 조상 경로 전체를 담는다(`table_layout.rs`의 캡션 셀 문맥). 캡션 줄은 깊이와 무관하게 부모 셀 노드 안에 중첩 표의 형제로 놓인다.
- 문구 편집 증명(`replace_nested_caption_checked`)과 캡션 투영은 모두 래퍼 `engine/rhwp-wrap/src/rhwp/table_projection.rs`에 있다. 편집도 모델 교체(`set_document`)로 끝난다.
- 그래서 z 224개 패치는 만들지 않았다. 고정 원본은 읽기만 했다.

**래퍼 변경** (`table_projection.rs`)

- `nested_owner_steps`: 해석한 경로를 조상 단계·대상 표 컨트롤·모델 셀로 나눈다.
- `is_owner_chain_cell`: 본문 표 셀부터 직속 부모 셀까지, 소유 사슬의 셀인지 판정한다. 깊이 1에서는 기존의 부모 셀 하나와 같다.
- 캡션 읽기(`nested_table_caption_with_mode`): 경로 길이 2 고정을 2 이상으로 바꿨다. 투영 셀 1개·캡션 1개 조건은 소유 사슬 전체로 비교한다.
- 캡션 수집: 읽기·편집 투영(`overflow_only=false`)만 중첩 전체 격자 안으로 재귀한다. 자식 표의 가시 영역은 모든 소유 셀로 잘린다. 오른쪽 넘침 투영(`project_table_cells`)은 깊이 1 그대로다.
- 캡션 줄의 셀 경로는 소유 사슬 전체와 대상 표 컨트롤에 정확히 맞아야 한다. 끝 영문자 편집의 세 런 분할은 모든 조상 단계가 가로쓰기여야 한다.
- 편집 증명(`replace_nested_caption_checked`, `nested_caption_edit_layout`, `check_caption_clearance`): 조상 한 단계를 조상 사슬로 바꿨다. 겹침 예외도 사슬의 셀 전체다. 완성형 한글 끝 편집은 본문 표부터 대상 표까지 어느 표든 잠겨 있으면 거절한다.
- 기록용 증거(`nested_top_caption_evidence`, `nested_bottom_caption_evidence`)는 깊이 1 그대로다. 매크로 기록·재생 대상이 아직 깊이 1 핸들을 쓴다.

**앱 변경**

- 수동 1826·1834·1839(`window_selection_read.rs` 1줄): 대상 수집을 `capture_nested_table_read`에서 `capture_nested_caption_target`으로 바꿨다. 3차의 추가·삭제와 같은 판별이고, 깊이 1에서는 같은 주소가 나온다.
- AI 1832·1835·1840(`nested_table_read.rs` 1줄): `selected_single_nested_read_address`를 `selected_caption_address`로 바꿨다.
- 승인 비교문은 2차부터 깊이와 소유 셀 경로를 표시한다.
- `deep_nested_target.rs`의 "깊은 캡션 미지원" 모듈 설명을 고쳤다.

**작성한 시험** (기본 `cfg(test)`)

- `preview::nested_table_read::nested_caption_lifecycle::tests::n006_caption_text_edits_reach_a_two_level_table_in_both_formats`
  - 2단계 시료에 아래쪽 "Note", 위쪽 "표 설명" 캡션을 만들어 저장한 사본에서 시작한다. HWPX·HWP 모두.
  - 수동 경로: 아래쪽 끝 영문자 추가, 위쪽 끝 완성형 한글 추가. 재열기 캡션·대상 셀 문구·셀 배치가 맞아야 하고, Undo 한 번으로 원래 바이트가 돌아와야 한다.
  - AI 경로: 같은 글자를 재배열한 같은 길이 바꾸기("Noet", "설명 표"). 비교문에 "중첩 깊이 2"가 있어야 하고, 재열기 캡션·셀 배치가 맞고, 원본 파일은 바뀌지 않아야 한다.
- 창 수준(Win32 대화 상자 자동화) 깊은 문구 바꾸기 시험은 추가하지 않았다. 처리기 변경은 대상 수집 1줄이고, 그 뒤 함수는 위 시험이 직접 부른다.

**통합 담당 확인 사항**

- 깊이 1 캡션 시험이 그대로 통과하는지: `window_selection_read.rs`의 1826·1834·1839 표, `manual_nested_caption_end.rs`, `table_projection.rs`의 캡션 투영 시험. 깊이 1 경로는 같은 조건을 유지하도록 썼다.
- 새 시험의 같은 길이 바꾸기는 런 너비가 같아야 통과한다. 깊이 1 시험도 같은 재배열 방식("Nested porof")을 쓴다.

### 2. HWP 중첩 분할의 간격 보존 범위 확장 (`a198f7661`)

**판정: 엔진은 바꾸지 않았다. 원인을 가리는 진단 프로브를 넣었다.** 위 '시험 실패 수정' 절의 추정("간격 보존 범위를 넓히면 된다")을 아래 근거로 정정한다.

**근거 (코드 판독, 실행 확인 전)**

- G132 허용(`nested_tac_spacing.rs`)은 중첩 분할·병합 뒤에도 편집 전 고유 HWP 정책을 유지한다. 그 정책은 표 호스트 줄 뒤 간격의 절반이다. 전제는 셋이다.
  1. 표가 구역 첫 문단 `[구역 정의, 단 정의, 표]`에 있고, 한 행 표다.
  2. 호스트 줄이 편집 전후로 같고, 부모 셀 문단 밖의 구역이 같다(다이제스트).
  3. **다음 문단이 원본 HWP에 줄 레코드를 하나도 저장하지 않았다**(`omitted_successor`, `native_source_omits_successor`).
- 3은 G132 시료를 HWPX로 직접 써서 성립한다. `g132-nested-span.hwpx`의 "다음본문" 문단에는 `linesegarray`가 없고, 우리 HWP 직렬화기는 빈 줄 배열을 그대로 쓴다(G132 노트 127차에서 확인됨).
- `table_nested.rs` 시료는 HTML 붙여넣기 → HWPX 내보내기 → 병합 → HWP 저장으로 만든다. 이 경로는 문단마다 계산한 줄을 저장할 가능성이 높아 전제 3이 깨진다. 1의 축(문단 위치·행 수)을 넓혀도 이 시료에는 닿지 않는다.
- 다음 문단에 저장 줄이 있으면, 편집 전 정책은 다음 저장 줄의 위치로 전체 간격을 고른다. G132 노트 127차는 이 경우 편집 상태와 재열기가 이미 일치했다고 기록했다. 따라서 이 시료의 차이는 다른 곳에서 날 수 있다. 실행 없이는 위치를 특정할 수 없다.
- 1의 축만 넓히는 변경은 설계해 두었다(아래). 재열기 배치 검사가 막으므로 틀려도 결과는 "여전히 원복"이다. 그러나 효과를 증명할 수 없는 배치 호환 경로 변경은 실측 뒤로 미뤘다. 이 축은 줄 레코드가 없는 HWPX(도구 생성 문서)를 HWP로 저장한 경우에만 의미가 있다.

**진단 프로브** (`engine/rhwp-wrap/tests/nested_span_hwp_drift_probe.rs`, `#[ignore]`)

- 실행: `cargo test -p rhwp-wrap --test nested_span_hwp_drift_probe -- --ignored --nocapture`
- `table_nested.rs`와 같은 시료로 다음을 차례로 한다: 병합 → HWP 저장 → 재열기 → 래퍼 가드 밖에서 엔진 코어로 분할 → 같은 형식 저장 → 재열기.
- `EngineDocument::open`은 `DocumentCore::from_bytes`만 하므로, 코어 직접 호출이 래퍼 상태와 같다.
- 출력:
  - 단계별 호스트 문단 위치·컨트롤·글자처럼 취급·행 수·호스트 저장 줄
  - 다음 문단의 저장 줄 수(G132 전제는 0)
  - 첫 번째로 다른 글자 런(편집 상태·재열기)
  - 컨트롤 배치의 첫 차이 경로

**실측 뒤 바로 구현할 수 있는 확장 설계** (프로브가 전제 3 충족을 보일 때)

- `outer_table_at(section, index)`: 첫 문단은 `[구역 정의, 단 정의, 표]`(컨트롤 2), 뒤 문단은 `[표]`(컨트롤 0). 앞 문단에 단 정의가 없어야 하고, 행 수는 1 이상.
- `SourceSpacing`에 `host: (문단, 컨트롤)`을 둔다. capture·finish·`nested_tac_spacing_for_section`·`outside_child_digest`·`permits_half_gap`이 그 값을 쓴다. 측정 조건은 행 수만큼으로 일반화한다.
- `native_source_omits_successor_at(raw, index, ..)`: index번째 루트 문단부터 읽는다.
- 기존 `host_row(para)`·`omitted_successor`·`native_source_omits_successor`는 `ordinary_tac_successor.rs`(`hwp-text` 패치)가 쓰므로 서명과 의미를 그대로 둔다.
- `nested_tac_spacing.rs`를 건드리는 패치는 `g132-span`과 `hwp-text`뿐이다. 그 뒤 패치(z 222·230·233)와는 겹치지 않는다(확인함). 패치 이름은 z 224개를 쓴다.

**통합 담당께 요청**

- 프로브를 한 번 실행해 출력을 전해 주기 바란다. 전제 3 충족 여부에 따라 (가) 위 설계 구현 또는 (나) 실제 차이 지점의 별도 수정으로 이어 가겠다.

### 남은 것

- 깊이 2 이상 캡션의 기록 증거(매크로 기록·재생) 확장.
- 창 수준의 깊은 캡션 문구 바꾸기 시험.
- HWP 중첩 분할 간격 보존 확장: 위 판정대로 프로브 결과를 기다린다.
- 2쪽 이후에 있는 표를 쓰는 여러 쪽 시료.
- 한글 2024 비교: 외부 환경 필요.

## 시험 실패 수정 2: 편집기 기본 기능 12건 (통합 `cb8644793`)

빌드·시험은 실행하지 않았다. 시작 전에 통합 브랜치를 합쳤다(`4be9eee13`). 원인은 코드·이력 판독으로 정했다.

| 커밋 | 대상 | 원인 | 수정 |
| --- | --- | --- | --- |
| `f1309372b` | `deep_nested_target::…n006_deep_word_replacement_changes_only_the_selected_level_in_both_formats` | 시험 가정 오류. 이모지는 별도 런으로 그려지는데(캡션 끝 편집 코드도 "Nested 🍎proof"를 세 런으로 다룸) 시험이 "중첩 셀🙂" 한 런을 요구했다. | 쪽 글자를 그린 순서로 이어 붙여 포함 여부를 본다. |
| `437bedcfb` | `nested_caption_lifecycle` AI 추가·삭제 시험들, `n006_caption_difference_requires_every_other_run_and_cell` | 구현 결함. 호스트는 2026-11-29(`ecded29da`)부터 캡션 추가·삭제를 쓰기 가능한 연결 원본 파일에서만 허용한다(`files.get(..).ok_or(StaleVersion)`). AI 사전 증명(`prepare_agent_nested_caption_lifecycle`)과 단위 시험이 바이트로 연 사본에 편집했다. `StaleVersion`이 `StaleRevision`으로 바뀌어 보고됐다. | 사전 증명을 임시 폴더의 파일 사본(`open_file`)에서 한다. 단위 시험과 창 배선 시험의 삭제용 씨앗도 파일로 연다. |
| `112e6d25a` | 2단계 시료를 쓰는 깊은 캡션 시험(수동 대상·AI 수명·문구 바꾸기) | 시료 결함(추정, 실행 확인 전). 아래쪽 캡션 추가는 소유 표 셀 상자가 조금이라도 바뀌면 거절한다(`before.fixed != after.fixed`). 1단계 표 행이 3000이라, 사본(여백 포함 약 2850)을 넣고 남는 높이가 약 150뿐이다. 캡션(줄과 간격 약 1900)이 들어가면 행이 자라 거절된다. | 1단계 표 행 6000(표 12000), 바깥 행 16000으로 늘렸다. |
| `0634f252d` | `n004_agent_field_tail_in_a_vertical_primary_keeps_the_field_in_both_formats` | 시험이 계약 밖 범위를 골랐다. 엔진은 "가😀기존나다"에서 필드 뒤 첫 글자 "나"를 보호하고 "다"만 꼬리로 허용한다(`field_edit_bounds`, 래퍼 시험 `n004_replaces_only_equal_length_plain_field_tail`). | "다"→"마"로 바꾸고, "기존"·"나다" 거절을 고정했다. 길이 변경 거절은 "다라"로 본다. |
| `8802f367a` | `n004_agent_vertical_primary_across_a_page_break_in_both_formats` | 시료 구성 오류. 새 표는 한 쪽 본문 안에 다 들어가야 만들 수 있다(`TableCreationError::WouldChangeLayout`). 60행 표는 만들 수 없다. | 3×2 표를 만들어 첫 열 두 행을 병합하고 셀 단위 쪽 나눔을 둔다. 저장한 HWPX에서 행 높이를 40000씩(병합 80000) 올린다. 주 셀 문단은 위 정렬로 1쪽에 둔다. 마지막 확인 셀은 (3행 2열) "끝"이다. |
| `6d9691acd` | `agent_split_primary::a032_simple_cell_local_review_round_trip` | 잠재 회귀. 내 병합 원본 변경(`c94d03903`)과는 무관하다. 그 변경은 `ReplacePrimaryTarget::propose`만 고쳤고, 이 시험은 `SimpleCellTextTarget`을 쓴다. 시험 후반(2026-11-26, `5d8908381`)이 새 편집기를 열고도 앞의 `capture` 클로저를 다시 썼다. 그 클로저는 첫 편집기의 버전을 잡고 있다. 2026-11-27 `9711cdf4c`부터 문서 ID가 편집기 사이에서 겹치지 않으므로, 새 편집기에서 `DocumentNotFound`→`StaleDocument`가 된다. | 새 편집기의 버전으로 `capture`를 다시 묶었다. |

**통합 담당 확인 사항**

- 깊은 캡션 시험 세 건의 원인(시료 높이)은 코드 판독 추정이다. 다시 실패하면 패닉 문구(형식·오류)를 전해 주기 바란다. 엔진의 깊은 경로(z 220·221 패치) 문제와 구분하겠다.
- 창 배선 시험 `window_agent_nested_caption_lifecycle_wire_test.rs`도 같은 파일 원본 조건으로 고쳤다(데스크톱 기능 시험이라 이번 실행 범위 밖).

## 시험 실패 수정 3: 편집기 기본 기능 10건 (통합 `08d01b63b`, 하나씩 실행)

빌드·시험은 실행하지 않았다. 시작 전에 통합 브랜치를 합쳤다(`4551838ad`). 원인은 코드·이력 판독으로 정했고, 확실하지 않은 것은 "추정"으로 적었다.

| 커밋 | 대상 | 원인 | 수정 |
| --- | --- | --- | --- |
| `fadcc7b96` | N006 캡션 추가·삭제(`EngineFailure`) 전부 | 래퍼 결함(이번 실패의 주원인으로 판단). 표준 HWPX 저장은 문단 ID(`<hp:p id>`)를 직렬화 순서대로 새로 매긴다(`ctx.next_para_id()`). 캡션 문단을 더하거나 빼면 그 뒤 문단 ID가 모두 하나씩 밀린다. 래퍼는 재열기 구역 다이제스트를 ID까지 그대로 비교해 HWPX 추가·삭제가 항상 `EditFailed`였다(삭제는 정해진 한 모양만 ID 이동을 계산했다). 추가·삭제는 11-29에 시험 없이 들어왔고, 이 세션의 시험이 처음 실행한 경로다. | 추가: 재열기 캡션의 내용(방향·간격·폭·글자·문단·글자 모양)을 실시간 캡션과 비교한 뒤 떼어 내고, 나머지 구역을 편집 전 구역과 HWPX 문단 ID를 뺀 다이제스트로 비교한다. HWP는 ID를 다시 매기지 않으므로 그대로 비교한다. 삭제: 기존 정해진 모양 밖의 HWPX는 같은 방식으로 비교한다. ID 비교에서 본문·표 셀·표 캡션 밖의 개체가 있으면 거절한다. |
| `fadcc7b96` | (진단) | 엔진 오류 문자열이 `EditFailed`에 가려졌다. | 단계마다 `[rhwp-wrap N006] nested caption <단계>: <엔진 메시지 또는 이유>`를 표준 오류로 낸다(통합 쪽 `[rhwp-wrap N013]`과 같은 방식). 코어의 거절 메시지는 한 종류라 코어 안의 세부 단계는 구분되지 않는다. |
| `702453420` | `n006_manual_caption_target_reaches_a_two_level_table…`(410행 `Unsupported`) 등 2단계 시료 시험 | 시료 결함(추정). 2단계 사본을 1/3 폭으로 만들어 사본 "왼쪽" 셀 안쪽 폭(약 23 DIP)이 글자(약 27 DIP)보다 좁았다. 깊은 셀이 정상 런 하나로 그려지지 않아 깊은 선택 증명이 거절된 것으로 본다(408행 깊이 1 거절은 통과했다). | 사본을 1/2 폭으로 바꿨다(셀 안쪽 약 36 DIP). 시험 보조 함수가 클릭 직후 깊은 선택인지 단언해, 다음 실행에서 "클릭이 깊은 셀에 닿지 않음"과 "깊은 증명 거절"이 구분된다. |
| `9beae3a33` | `n004_agent_field_tail_in_a_vertical_primary…`(329행 `InvalidReplacement`) | 추정. 제안 단계의 사본 시도가 실패했는데, 내 `c94d03903`이 그 오류를 `InvalidReplacement`로 가렸다. 필드 꼬리 경로는 여러 행 주 셀에도 한 쪽 분할 검사(`verify_split_page`)를 추가로 돌린다. 통과하는 일반 세로 주 셀 편집은 여러 쪽 증명만 쓴다. | 세로 주 셀이면 필드 꼬리도 여러 쪽 증명(쪽 틀·재열기 쪽·비대상 레코드)만 쓴다. 엔진 단계마다 `[rhwp-wrap N004] merged primary …`를 내고, 앱의 사본 시도 오류를 시험 빌드에서 출력한다. |
| `2ff1dc6e8`, `90cf45241` | `n004_agent_vertical_primary_across_a_page_break…`(140행 `Unsupported`) | 시료 구성 오류. 쪽 나눔 설정 API(`set_table_page_break`)는 문서 주석대로 병합 없는 표만 바꾼다. | 저장한 HWPX에서 행 높이와 함께 `pageBreak="CELL"`도 설정한다. |

**통합 담당 확인 사항**

- 다시 실행하면 실패 시 표준 오류에 `[rhwp-wrap N006]`·`[rhwp-wrap N004]` 줄과 `merged primary proposal … dry run … failed` 줄이 나온다. 남는 실패가 있으면 그 줄을 전해 주기 바란다.
- 코어(z 220·221 패치) 안의 세부 거절은 메시지가 한 종류라, 위 줄이 `creation in the engine`이면 코어 배치 증명 단계에서 난 것이다. 그때는 코어 패치에 단계별 메시지를 넣는 엔진 작업으로 이어 가겠다.

## 5차 (통합 `29d344a0d` 위: 남은 코드 항목)

빌드·시험은 실행하지 않았다. HWP 중첩 분할 간격 항목은 프로브 실행을 기다리므로 건너뛰었다.

| 커밋 | 내용 |
| --- | --- |
| `7deeeb42a` | 깊이 2 이상 캡션 끝 편집의 매크로 기록·재생. 래퍼 증거(`nested_top_caption_evidence`, `nested_bottom_caption_evidence`)가 소유 사슬 전체를 쓴다. 아래쪽 증거는 수준마다 소유 셀이 정확히 하나여야 한다. 앱 위쪽 다이제스트는 깊이 1에서 기존 바이트(`jueony/nested-top-caption/1`)를 그대로 쓰고, 더 깊으면 길이를 앞세운 사슬을 `…/2` 꼬리표로 쓴다. 아래쪽 다이제스트는 원래 길이를 앞세운 형식이라 그대로다. 기존 기록은 그대로 재생된다. 매크로 메뉴 대상은 `capture_nested_caption_target`으로 바꿨다. 시료 `isolated_two_level_nested_caption(side, text)`(사본에 캡션을 직접 둠)와 시험 `tests/deep_nested_caption_recording.rs`를 더했다. |
| `0dc7900c3` | 창 수준 시험 `native_n006_changes_bottom_caption_end_two_tables_deep`·`native_n006_replaces_top_caption_two_tables_deep`(`native-isolated-desktop-tests`). 메뉴 1834·1826을 깊은 캡션에 보내 거절·승인·저장·재열기·Undo를 확인한다. 승인 창에 "중첩 깊이 2"와 "2단계 중첩 표"가 있어야 한다. |
| `b241d0066` | 표가 셋째 쪽에서 시작하는 시료 `isolated_captionless_nested_table_after_two_pages`(첫 문단에 구역·단 정의, 둘째·셋째 문단에 쪽 나눔). 시험 `n006_agent_caption_lifecycle_on_a_table_after_two_pages_in_both_formats`가 셋째 쪽에서 AI 캡션 추가·삭제를 하고 앞 두 쪽이 그대로인지 본다. |

**남은 것**

- HWP 중첩 분할 간격 보존 확장: 프로브 결과 대기.
- 한글 2024 비교: 외부 환경 필요.

## 시험 실패 수정 4 (통합 `ae83b3e6a` 위, 16차 결과)

빌드·시험은 실행하지 않았다.

| 커밋 | 원인 | 수정 |
| --- | --- | --- |
| `2a05a6005` | N006 추가 왕복 전부("reopened caption … caption flag"): 캡션 플래그(1<<29)는 HWP CTRL_HEADER 비트다. HWPX 파서는 `common.attr`을 배치 속성만으로 다시 만들어(`pack_hwpx_common_obj_attr`) 이 비트를 세우지 않는다. 재열기한 HWPX 표에는 항상 없다. | 캡션 내용 비교는 그대로 두고, 플래그는 HWP에서만 요구한다. "removal inspection" 줄은 "아직 지울 캡션 없음"을 확인하는 의도된 거절에서 나온다. |
| `4762a2533` | 2단계 시료의 깊은 대상 `Unsupported`/`ProtectedRange`(추정): 클릭은 깊은 셀에 닿지만 깊은 선택 증명이 거절한다. 통과하는 깊은 시험은 해석기 캐럿으로 셀 시작 +1 DIP를 누르는데, 이 시험들은 글자 가운데를 눌렀다. | 미리보기·창 시험 모두 시험 전용 `deep_cell_start_point`(모델 주소 → 해석기 캐럿)로 셀 시작을 누른다. 깊은 선택 증명의 거절 단계마다 시험 빌드에서 "deep nested selection refused: …"를 출력한다. |
| `23167e5d8` | N004 쪽 경계 시험: 쪽 배치는 이어지는 조각(`page_fragment`)인 병합 셀을 목록에서 뺀다. 그래서 쪽을 넘는 병합 주 셀은 한 쪽에만 나온다. "두 쪽 모두"라는 단언이 틀렸다. | 한 번만 나오는지 보고, 마지막 행이 둘째 쪽에 있는지 본다. 마지막 행은 2000으로 줄여 행 전체가 넘어가도 둘째 쪽에 남게 했다. |
| `5c9213532` | N004 HWP 필드 꼬리 "saved records"(원인 미확정): HWPX는 통과하고 HWP 저장 기록만 다르다. 앞뒤 저장은 같은 내보내기 함수를 쓴다. | 레코드 계약이 다른 셀·문단·필드 묶음(글자·컨트롤·필드 범위·글자 모양·줄 레코드·머리 추가 바이트)을 출력한다. 다음 실행 출력으로 수정 범위를 정하겠다. |

## 시험 실패 수정 5 (통합 `4cc77b375` 위, 18차 결과)

빌드·시험은 실행하지 않았다.

| 커밋 | 원인 | 수정 |
| --- | --- | --- |
| `35b8bc066` | 2단계 깊은 대상 세 건: 투영 캐럿과 선택 캐럿은 같았다. 그러나 줄 높이(13.3)가 고정 행 셀 틀(13.33)을 넘어 셀 아래 경계 검사에서 거절됐다. | 깊이 1 셀 보기처럼 캐럿의 왼쪽 위가 셀 틀 안에 있으면 받는다. 캐럿 높이는 틀에 묶지 않는다. |
| `1b910b47a` | N004 HWP 필드 꼬리 "header extra": HWP 문단 머리 추가 바이트의 앞 6바이트는 글자 모양·범위 태그·줄 레코드 개수다. 저장이 문단 내용으로 다시 쓴다. 계약은 대상 셀의 줄 레코드를 배치 자료로 보면서 그 개수는 비교했다. | 대상 셀 문단의 앞 6바이트(개수)를 줄 레코드와 함께 맞춘다. 인스턴스 ID는 계속 비교한다. |
| `1d7a12029` | N006 여러 쪽 시험의 HWP 추가(코어 거절): 시료는 바깥 표 바로 뒤에 줄 레코드 없는 본문이 있다. 표 문단의 저장 행도 표보다 짧다(G132 모양). HWP에서는 어떤 편집이든 이 행을 다시 조판하면 뒤 본문이 움직이고, 캡션 추가 증명이 이를 거절한다. 의도된 거절이다. | 시료의 본문을 다음 쪽에서 시작하게 했다(첫 문단 쪽 나눔). 시험은 뒤 쪽 보존을 그대로 본다. 같은 쪽 뒤 본문이 있는 HWP 문서의 캡션 추가는 이 모양에서 거절되는 한계로 남긴다. |

## 시험 실패 수정 6 (통합 `f45c110a3` 위, 19차 결과)

빌드·시험은 실행하지 않았다.

- 대상: `n006_caption_text_edits_reach_a_two_level_table_in_both_formats`, AI 같은 길이 바꾸기("Note"→"Noet")의 사본 증명이 `EngineFailure`로 끝났다. 같은 시험의 수동 끝 글자 편집은 통과했다.
- 원인(추정): 끝 글자 편집 증명은 캡션 런을 비우고 가운데만 1e-6 DIP로 반올림해 비교한다. 같은 길이 바꾸기는 런의 경계를 비트 단위로 같게 요구한다. 같은 글자를 다른 순서로 더하면 너비가 마지막 비트에서 달라질 수 있다.
- 수정(`686970ea0`): 같은 길이 바꾸기도 비운 캡션 런의 경계를 1e-6 DIP로 반올림해 비교한다. 너비가 그보다 크게 달라지면 여전히 거절한다. 이 증명의 거절 단계마다 `[rhwp-wrap N006] nested caption …` 줄을 낸다. 배치 차이는 처음 달라진 런과 경계로, 그 밖에는 읽기·구역 다이제스트·저장 단계로 보고한다. 다시 실패하면 그 줄을 전해 주기 바란다.

## 검증 시험: A047·G042·G044·N005 (통합 `7b9ea39ba` 위)

빌드·시험은 실행하지 않았다. 모두 `apps/editor-native/tests/`의 새 파일이고 공개 `jueony_editor_native` API만 쓴다. 각 시험은 HWP와 HWPX에서 셀 주소·병합 구조·행 높이(트랙)·쪽 경계·실패 보존(바이트·배치·이력)을 본다.

| ID | 커밋 | 파일 | 시험 |
| --- | --- | --- | --- |
| A047 | `d4fc10577` | `a047_merged_cell_split.rs` | `a047_lower_row_split_restores_unequal_column_grid_and_keeps_text_and_format_in_first_cell`, `a047_vertical_split_restores_unequal_row_heights_witnessed_by_single_cells`, `a047_refused_splits_keep_bytes_layout_merge_structure_and_history`, `a047_protected_locked_or_page_breaking_tables_refuse_split_in_both_formats` |
| G042 | `89e121b98` | `g042_equal_cell_sizes.rs` | `g042_equalizes_rows_and_columns_in_both_orders_in_both_formats`, `g042_equal_columns_alone_keep_rows_table_box_and_following_text_in_both_formats`, `g042_direct_size_changes_only_the_cell_column_or_row_in_both_formats`, `g042_hwpx_direct_size_draws_the_declared_width_and_height`, `g042_hwpx_equalizes_partial_row_and_column_bands_with_remainder`, `g042_hwpx_refuses_overflowing_rows_and_an_inconsistent_width_without_change`, `g042_refuses_merged_protected_locked_and_nested_sources_in_both_formats`, `g042_rejects_partial_bands_single_tracks_and_missing_cells_without_change_in_both_formats` |
| G044 | `ab1421c43` | `g044_table_protection.rs` | `g044_read_only_source_refuses_column_strip_and_merged_grid_edits_in_both_formats`, `g044_read_only_source_is_never_written_by_cell_text_row_size_or_bold_edits_in_both_formats`, `g044_sealed_read_only_snapshot_refuses_every_table_edit_in_both_formats`, `g044_protected_workspace_refuses_table_edits_until_released_in_both_formats`, `g044_protected_cell_locked_and_size_protected_tables_refuse_grid_edits_in_both_formats`, `g044_protected_title_keeps_its_merged_grid_when_rows_beside_it_are_refused_in_both_formats`, `g044_edits_beside_a_protected_cell_apply_and_keep_the_protected_cell_in_both_formats`, `g044_stale_foreign_closed_and_forged_requests_are_refused_without_changes_in_both_formats` |
| N005 | `aef7ac48b` | `n005_cell_subdivision.rs` | `n005_dimension_gate_shared_by_manual_and_agent_paths`, `n005_hwpx_single_axis_splits_keep_grid_page_and_undo`, `n005_hwpx_two_axis_splits_keep_grid_page_and_undo`, `n005_hwpx_four_and_five_track_splits_keep_grid_page_and_undo`, `n005_hwp_single_axis_splits_keep_grid_page_and_undo`, `n005_hwp_two_axis_splits_keep_grid_page_and_undo`, `n005_hwp_four_and_five_track_splits_keep_grid_page_and_undo`, `n005_unsupported_dimensions_leave_both_formats_unchanged`, `n005_merged_source_cells_are_refused_in_both_formats`, `n005_protected_source_cell_is_refused_in_both_formats`, `n005_multi_page_documents_are_refused_in_both_formats`, `n005_uneven_or_cramped_cells_are_refused_in_both_formats` |

**제품 범위와 다른 점(구현하지 않음)**

- G042: HWP 균등은 2×2 표만 받는다(래퍼 `equalizable_table`). 그래서 더 큰 표와 부분 띠는 HWPX만 시험한다. 근거 노트 `nr-12-g042-hwp-sequence.md`의 확인 범위와 같다.
- G044: 공개 라이브러리의 셀 문구·행 삽입·셀 크기·굵게는 읽기 전용 원본을 편집 전에 거절하지 않는다. 메모리에서 편집하고 저장을 거절한다. 편집 전 거절은 Win32·Agent 경로(`window_table_cell_size.rs`, `window_table_commands.rs`, `preview_table_cell_size.rs`, A035–A038 승인)에 있다. 그래서 해당 시험은 "파일이 바뀌지 않는다"까지만 본다. 잠긴 표(`lock`)의 셀 문구 편집은 허용된다(개체 보호는 이동·크기만 막는다고 보고 시험하지 않았다).
- A047: 문단이 둘 이상인 첫 셀은 공개 캐럿 API가 거절한다(`cell_geometry.rs`). 캐럿 확인은 새 셀과 손대지 않은 셀만 한다. 실제로 쪽을 넘는 병합 셀은 병합 자체가 한 쪽 표를 요구해 만들 수 없다. 쪽 경계는 1쪽 유지와 `pageBreak` 거절로 본다.
- N005: 내용 분배·행/열 참조 이관은 제품에 없다(원본 셀 문단 하나를 첫 조각에 둔다). 분할은 한 쪽·한 구역·한 단 문서만 받는다. 시험은 그 거절을 본다.
- 한글 2024 비교는 12-01 결정대로 뒤로 미룬다.

**실행 시 처음 확인되는 가정** (실패하면 시험 가정 또는 실제 결함이므로 출력을 전해 주기 바란다)

- N005: 실시간 분할과 재열기 배치의 완전 일치, HWP Undo·Redo 바이트 일치, 다시 분할 거절.
- G042: HWP 행 균등 후 그려진 높이의 0.05 DIP 일치, 같은 균등 재실행의 무변경 버전.
- A047: HWP로 저장한 세로 병합 분할, HWP에서 `protect`·`lock`·`pageBreak` 유지.
- G044: 크기 보호 표의 HWP 저장·재열기, 같은 경로의 동일 사본 교체가 `StaleVersion`이 되는 것.

## Agent 연결: A047·N005·N006·G132 (통합 `963dd78f1` 위)

빌드·시험은 실행하지 않았다. 네 항목 모두 CONNECTED NR-12 항목(N003 등)과 같은 네 단계로 잇는다: 모델 포트 라우터를 지나는 엄격 도구 요청 1건, 사본에서의 로컬 확인과 구조 단위가 있는 검토 대기열, 다시 확인하는 승인, 낡은 판을 거절하고 실패하면 원본을 지키는 되돌릴 수 있는 적용 1회. 시험은 `<id>_agent_…` 이름으로, 합성 `StrictToolPort`를 `ModelJob::spawn_openai_edit_with`에 주입한다.

### A047 — 병합 셀 증거 격자 분할 Agent

- 경로: 기존 N003 `ModelSplitPrimary`(1614) → `split_primary_merged_cell` 고정 슬롯 0.
- 빠졌던 부분과 수정(`agent_split_primary.rs`): 검토 전 사본 분할이 없었다(승인 때만 있었다). 이제 `SplitPrimaryTarget::propose`가 같은 형식 사본을 나누고 저장·재열기해 배치를 비교한 뒤에만 검토를 만든다. HWP의 세로 병합을 검토에서 "가로 병합 셀"로 적던 것을 두 형식 모두 "세로 병합 셀"로 고쳤다(HWPX만 병합 주 셀 문단 검사를 건너뛰는 규칙은 그대로).
- 시험 `src/a047_agent_test.rs`: `a047_agent_split_of_merged_lower_row_restores_unequal_columns_in_both_formats`(narrow-table 아래 행), `a047_agent_split_of_vertical_merge_restores_unequal_rows_in_both_formats`(g098 세로 병합). 도구 이름·스키마·동의·모델, 다른 슬롯·추가 인자·문자열 슬롯·깨진 응답 거절, 사본 분할 저장 실패 시 무변경·이력 없음, 구조 단위 1개(TableCell·Replace), 승인 뒤 선택 변경·판 변경 거절, 판 +1 적용·같은 형식 재열기·Undo/Redo 바이트·원본 파일 보존.
- 처음 실행 때 확인될 가정: HWP 세로 병합 주 셀이 `merged_primary_paragraph`를 통과하고 HWP 사본이 `verify_copy`를 통과하는 것(이 경로의 HWP 세로 실행은 처음이다).

### N005 — 모델이 격자를 고르는 임의 N×M 셀 분할 Agent

- 빠졌던 부분: 기존 AI 메뉴는 격자를 메뉴나 수동 입력이 정하고 모델은 슬롯 0만 확인했다. 레거시 `split_table_cell_into`처럼 모델이 행·열을 고르는 경로가 없었다.
- 새 메뉴 `ModelSubdivideChosenGrid = 1967` "OpenAI 셀 격자 분할 제안…" → `ModelCommand::ChosenSubdivision` → `OpenAiEditRequest::ChosenSubdivision(셀 봉인, 승인 문구)`.
- 엄격 도구 `generate_subdivision_grid`(`split_table_cell_into`, 정수 `rows`·`columns` 각 1~8, 추가 속성 금지). 응답은 공용 관문 `supports_body_cell_subdivision_dimensions`(1×1 거절)를 다시 지난다. 전송 문구는 고정 문구와 사용자 한 줄 지시(최대 120자)뿐이고 셀 문구·주소·파일명은 보내지 않는다.
- 전송 전: 봉인한 셀이 사본에서 1×2 또는 2×1 분할을 받는지 확인한다(보호·병합 셀은 모델 호출 전에 거절). 응답 뒤에는 기존 분할 검토(사본 시험·구조 단위)·승인·`apply_agent_subdivision` 한 경로를 그대로 쓴다. 범위 밖 응답은 알림만 내고 문서를 바꾸지 않는다.
- 시험 `src/n005_agent_test.rs`(HWPX·HWP): `n005_agent_grid_request_is_one_strict_rows_and_columns_tool`, `n005_agent_model_grid_reviews_as_one_table_cell_split_after_the_copy_dry_run`, `n005_agent_out_of_range_or_single_cell_grids_are_refused_without_a_change`, `n005_agent_approval_rechecks_the_sealed_caret_and_version`, `n005_agent_chosen_grid_applies_once_with_one_undo_and_keeps_the_source`.
- 남은 것: 새 대화상자·메뉴의 Win32 시험은 없다. 내용 분배·행/열 참조 이관은 여전히 제품에 없다. JSON 배열 `[2,3]` 응답은 serde가 구조체로 읽어 2×3이 된다(다른 도구와 같고 관문은 그대로 적용).

### N006 — 중첩 셀 한 줄 바꾸기 Agent (모든 깊이)

- 빠졌던 부분: 중첩 표 Agent는 캡션(1832·1835·1840·1961–1964)만 있었다. 레거시 `set_table_cell`에 해당하는 중첩 셀 문구 Agent가 없었다(수동 1797·1966만 있음).
- 새 메뉴 `ModelNestedCellText = 1968` "OpenAI 중첩 셀 한 줄 바꾸기 제안…" → `ModelCommand::NestedCellText` → 창에서 바꿀 문구를 이 장치에서만 입력 → `Preview::prepare_agent_nested_cell_text`가 선택 셀(깊이 1은 기존 단일 주소, 깊이 2 이상은 소유 사슬 주소)을 봉인하고 같은 형식 사본에서 바꾸기·저장·재열기로 증명(HWP는 수동 경로와 같은 제한된 재열기 이동 허용) → 엄격 도구 `replace_nested_cell_text` 고정 슬롯 0(`OpenAiResponses::generate_nested_cell_text`, 새 파일 `model_runtime/openai_nested_agent.rs`) → 검토 대기열의 TableCell 단위 1개 → 승인 시 편집기·범위·판·형식·선택 주소·그려진 쪽·원본 파일·셀 문구를 다시 확인 → 사본 증명 다시 → 원본 파일을 잡은 채 `replace_nested_cell_match` 한 번(되돌리기 1회).
- 문구 한계는 수동 명령과 같다: 문자·숫자 단어와 공백 한 칸, 최대 64자.
- 시험 `src/preview/nested_cell_agent_test.rs`(nested-cell-state 시료, HWPX·HWP): `n006_agent_nested_cell_text_runs_over_an_injected_port_at_depth_one_and_two_in_both_formats`(범위 밖 문구 7종 전송 전 거절, 다른 슬롯·추가 인자·깨진 응답 거절과 무변경, 구조 단위, 컨트롤러 적용·같은 형식 재열기·다른 깊이 문구 보존·Undo 바이트·원본 파일), `n006_agent_nested_cell_text_rechecks_approval_and_keeps_the_source_in_both_formats`(다른 범위·다른 셀·다른 편집기·읽기 전용 원본·사본 저장 실패·낡은 두 번째 승인 거절).
- 처음 실행 때 확인될 가정: 깊이 1 셀(0,1)의 HWP 사본 증명 통과(깊이 2는 수동 시험에서 통과).

### G132 — 중첩 표 한 행 셀 병합·병합 셀 나누기 Agent

- 빠졌던 부분: 수동 메뉴(병합·나누기)만 있고 Agent 경로가 없었다(PLANNED).
- 새 메뉴 `ModelNestedSpanMerge = 1969` "OpenAI 중첩 표 한 행 셀 병합 제안…", `ModelNestedSpanSplit = 1980` "OpenAI 중첩 표 병합 셀 나누기 제안…"(1970–1979는 nr18 세션 대역이라 1980 사용) → `ModelCommand::NestedSpan(split)`. 수동 메뉴와 같은 선택(깊이 1 중첩 표의 한 행 블록 또는 병합 셀 캐럿)을 `Preview::prepare_agent_nested_span`이 봉인하고, 같은 형식 사본에서 병합·나누기 → 같은 편집의 재시도 거절 확인 → 저장·재열기 전체 쪽 배치 비교로 증명한다. 확인 창 뒤 엄격 도구 `merge_nested_table_cells`/`split_nested_table_cell` 고정 슬롯 0(`generate_nested_span`) → 검토 대기열 TableCell 단위 1개 → 승인 시 편집기·범위·판·형식·선택·편집·그려진 쪽·원본 파일 재확인 → 사본 증명 다시 → 원본 파일을 잡은 채 `edit_nested_table_span` 한 번(되돌리기 1회, 편집한 셀 선택 유지).
- 저장된 쓰기 가능 HWP·HWPX 파일만 받는다(원본 보존 확인을 위해). 세로 병합·필드·복합 셀은 기존 엔진 범위 밖이라 그대로 거절된다.
- 시험 `src/preview/nested_span_agent_test.rs`(g132-nested-span 시료, HWPX·HWP): `g132_agent_nested_merge_and_split_run_over_an_injected_port_in_both_formats`(다른 편집 거절, 다른 슬롯·추가 인자·깨진 응답 거절과 무변경, 구조 단위, 컨트롤러 적용·같은 형식 재열기 배치 일치·재시도 거절·Undo 바이트·원본 파일), `g132_agent_nested_span_rechecks_approval_and_keeps_the_source_in_both_formats`(다른 범위·다른 선택·다른 편집기·읽기 전용 원본·사본 저장 실패·낡은 두 번째 승인 거절).

### 공통 남은 것

- 네 항목 모두 빌드·시험을 실행하지 않았다. 새 Win32 메뉴(1967·1968·1969·1980)를 누르는 창 시험은 없고, 창 쪽 함수는 코드 읽기로만 확인했다.
- 실제 OpenAI·로컬 모델 호출과 한글 2024 대조는 외부 환경 필요(12-01 결정대로 뒤로 미룸).

## Agent 창 시험: 1967·1968·1969·1980 (통합 `222229d42` 위)

통합 병합은 빨리 감기였고, 통합이 정리한 `model_session.rs`·`window_model_requests.rs`의 배치(변형 나열 위치, `ChosenSubdivision` 재확인 블록이 고정 문구 `if` 앞)를 다시 읽어 그대로 맞음을 확인했다. 그 밖에 이 세션 코드가 부르는 서명은 바뀌지 않았다. 창 시험은 격리 데스크톱(`on_worker_desktop`, 캡처 없는 함수 클로저)과 공용 `ModalWatchdog`를 쓰고, OpenAI 루프백 응답 → 검토 창 → 한 번 거절·한 번 승인 → 결과 확인 → 되돌리기 1회를 HWP·HWPX에서 한다. 빌드·실행은 하지 않았다.

- N005 `window_n005_agent_window_test.rs`: `n005_agent_window_chosen_grid_menu_reviews_declines_applies_and_undoes_in_both_formats` — 1967 지시 입력 창, 전송 문구(고정 문구+지시)·도구 스키마·셀 문구·파일명 미전송, 검토 요약의 "2행 × 3열", 적용 뒤 조각 9개(병합 이웃 포함)·첫 조각 문구·빈 조각·1쪽 유지, 되돌리기 바이트, 원본 파일.
- N006 `window_n006_agent_window_test.rs`: `n006_agent_window_nested_cell_line_menu_reviews_declines_applies_and_undoes_in_both_formats` — g132-nested-span의 깊이 1 "왼쪽" 셀을 창에서 클릭, 1968 바꿀 문구 입력 창, 고정 문구·슬롯 도구만 전송(셀 문구·새 문구·업무 이름·파일명 미전송), 검토 창의 "중첩 깊이 1"·전후 문구, 적용 뒤 같은 형식 재열기에서 선택 셀만 "가쪽"이고 이웃 셀·본문·옆 표 유지, 되돌리기 바이트, 원본 파일. 깊이 2 이상은 미리보기 시험(`nested_cell_agent_test.rs`)만 있다.
- G132 `window_g132_agent_window_test.rs`: `g132_agent_window_nested_merge_and_split_menus_review_decline_apply_and_undo_in_both_formats` — g132-nested-span의 "왼쪽" 클릭 뒤 F5·오른쪽 화살표로 두 셀을 고른 1969 병합, 첫 행을 병합한 사본에서 "왼쪽" 클릭 뒤 1980 나누기. 로컬 확인 창, 고정 문구·도구 이름·슬롯 스키마만 전송, 검토 창의 "부모 셀"·결과 문구, 적용 뒤 같은 형식 재열기 쪽 배치가 실시간과 같고 같은 편집 재시도 거절·반대 편집 허용·문구 유지, 되돌리기 바이트, 원본 파일.
- 처음 실행 때 확인될 가정: 1967의 HWP 2×3 원본(사본 시험 통과 전제), 1968의 g132 시료 HWP 사본 증명(수동 단어 바꾸기와 같은 HWP 재열기 허용), 창 클릭이 셀 보기(깊이 1)를 만든다는 것.

## 교차 검토: nr18-selection 시험 (통합 `0d1c87e2d` 위)

빌드·실행 없이 제품 코드와 시료에 맞춰 읽었다. 대상 16개: G022 `g022_body_equation_selection_reads_script_and_bounds_without_an_edit_in_both_formats`·`g022_equation_properties_show_script_and_bounds_read_only_in_both_formats`, G109 `g109_nested_cell_find_replace_undo_redo_and_reopen_in_both_formats`·`g109_scoped_find_and_replace_in_body_and_cells_with_undo_redo_in_both_formats`, G115 `g115_word_ranges_follow_unicode_scalar_classes_past_fifty_characters`·`g115_f3_up_down_extends_only_proven_body_lines_in_both_formats`·`g115_word_delete_keeps_exact_body_and_cell_boundaries_in_both_formats`, G047–G049 Agent 6개(`g04[789]_agent_*_tool_is_one_strict_slot`, `g04[789]_agent_*_from_router_to_one_undoable_apply`)와 창 시험 3개(`g04[789]_agent_window_*_decline_approve_and_undo`).

- 고친 시험: 없음. 메서드·서명(`selected_equation`, `word_range`, `replace_nested_cell_match`, `bind_workspace_edit_policy`, `table_cell_padding`, `parse_mm`, `drive_single_line_dialog`, `shortcut`, `over_strict_port` 등), 오류 변형(`document_error`·`edit_error` 매핑으로 너무 넓은 열 `InvalidRange`, 내용보다 낮은 행 `InvalidRange`, HWP·병합 표 `ProtectedRange`, 다른 편집기 `ChangedContext`), 다른 호스트의 `DocumentVersion` 비교(문맥 불일치로만 판단), 데스크톱 도우미의 함수 인자(모두 캡처 없는 `fn`), 감시기(`ModalWatchdog`), 기능 게이트(`native-isolated-desktop-tests`·`model-loopback-tests`·`cfg(all(test, windows))`)가 모두 맞았다. G115 단어 범위 11개 기대값은 `word_range`로 직접 따라가 확인했다. G047·G049 기대 크기는 기존 제품 시험(`window_table_cell_size.rs`, `tests/g042_equal_cell_sizes.rs`)과 같다.
- 제품 결함 의심: 없음.
- 첫 실행에서 확인될 가정(결함 아님): G109 HWP 저장에서 보호 중첩 셀 "보호 한"이 검색에서 계속 빠지는 것, G047–G049 흐름의 세로 병합 준비(행 높이 여유가 있는 G049 표에서 `edit_table_span` 병합 `unwrap`), G022 저장 사본 바이트가 같은 원본을 다시 연 인코딩과 같은 것, G049 안 여백 2300×2 셀이 5000 높이를 넘는 것.
- 참고: G047–G049 메뉴 1976–1978은 nr18-state가 예약한 1970–1979 대역 안이다. 현재 중복은 없다(1971–1978 각 1회).

## 교차 검토 2: nr16-commands 자정 이후 (통합 `8d35ffcbf` 위)

빌드·실행 없이 병합된 코드에 맞춰 읽었다. 대상 커밋: `c7c12ca0a`(N021 Alt+P 반복 키), `9dd1f9c7b`(N021 감시기 4곳), `67b1b9d04`·`72a63fda5`(A027·G064 창 시험 이름, 감시기, 메뉴 1864 문구), `de5de2ef7`(G058 창 시험 이름, 감시기), 기록 커밋 3개. 시험 10개: N021 `n021_page_number_prefix_native_dispatch_applies_once_in_both_formats`·`…_rejects_stale_and_cancelled_owners`·`…_timeout_and_unsupported_hwpx_retain_new_document_shortcut`·`…_creates_first_number_in_blank_native_hwpx`, 구역 창 실행을 함께 쓰는 `native_openai_a026_section_merge`·`native_openai_r04_remove_empty_middle_section`·`a027_agent_window_menu_1864_…`·`g064_agent_window_menu_1864_…`, 줄 번호 창 실행을 함께 쓰는 `native_openai_a043_release_menu`·`g058_agent_window_menu_1639_…`.

- N021 수정은 맞다: `route_page_number_prefix`는 모든 `WM_SYSKEYDOWN`에서 접두를 취소하고 넘기며, `route_canvas_file_shortcut`는 이전 키 상태 비트(1<<30, 시험의 `REPEAT`와 같음)가 있으면 인쇄 메뉴를 부르지 않고 삼킨다. 같은 파일에 반복이 아닌 Alt+P는 더 없다.
- 고친 시험: 없음. 확인한 것: 이름·서명(`GetMenu`/`GetMenuStringW`/`MF_BYCOMMAND`, `click_middle`의 `pub(in crate::window)`, `ModalWatchdog::start` 문맥은 캡처 없는 클로저), 메뉴 ID(1864 `ModelRemoveEmptySection` 문구가 표와 같고 정적 문구에 단축키 꼬리가 없다, 1639), 오류·알림 문구, 대화상자 앞 `borrow_mut` 해제(`click_middle`은 클릭 전에 `drop`), 데스크톱 클로저(모두 캡처 없음), 기능 게이트, 되돌리기 뒤 판(되돌린 뒤에는 새 기준을 다시 잡거나 내용만 비교하고, 마지막 `Undo` 비교는 이력이 없는 무변경 경우뿐).
- 제품 결함 의심: 없음.
- 참고: 메뉴의 "인쇄\tCtrl+P" 문구에는 64b6563e7부터 생긴 Alt+P가 나오지 않는다(시험 영향 없음).

## R10 문맥 경계 시험 대상 컴파일 수정 (통합 `6e7268b94` 위)

기본 기능의 형식 검사에서 `tests/native_r10_context_boundary.rs`(앱 모듈 일부를 `#[path]`로 넣고 나머지는 대역으로 채운다)가 실패했다. 빌드는 하지 않았다.

- 대역 `preview::nested_table_read`에 `NestedCellTextReview`(`structure_units`)와 `NestedSpanReview`(`splits`, `structure_units`)를 다른 검토 대역과 같은 빈 열거형으로 더했다. `model_job.rs`·`model_session.rs`·`review_structure.rs`가 쓰는 메서드만 둔다.
- `a047_agent_test`(agent_split_primary.rs)와 `n005_agent_test`(agent_cell_subdivision.rs)는 `Preview`와 에이전트 편집 컨트롤러를 쓰므로, 다른 데스크톱 에이전트 시험처럼 `#[cfg(all(test, feature = "native-isolated-desktop-tests"))]`로 묶었다. R10 대상은 그 기능에서 빠지므로 더는 이 시험들을 넣지 않는다. 두 시험은 이제 그 기능을 켠 실행에서만 돈다.
- `n005_agent_test.rs`의 낡은 승인 검토에 형식(`crate::agent_review::SubdivisionReview`)을 적었다.
