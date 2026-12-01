# 교차 검토: nr12-nested 시험 (통합 `0d1c87e2d`)

nr18-selection 세션이 nr12-nested 세션의 오늘 시험을 제품 코드·시료와 대조해 읽었다. 빌드·시험은 실행하지 않았다. 판정은 코드 읽기에 근거한다.

## 교차 검토

**검토 46건, 수정 1건, 제품 결함 의심 0건.**

| 파일 | 시험 수 | 판정 |
|---|---|---|
| `tests/a047_merged_cell_split.rs` | 4 | 문제 없음 |
| `src/a047_agent_test.rs` | 2 | 문제 없음 |
| `tests/g042_equal_cell_sizes.rs` | 8 | 문제 없음 |
| `tests/g044_table_protection.rs` | 8 | 1건 수정 |
| `tests/n005_cell_subdivision.rs` | 12 | 문제 없음 |
| `src/n005_agent_test.rs` | 5 | 문제 없음 |
| `src/preview/nested_cell_agent_test.rs` (N006) | 2 | 문제 없음 |
| `src/preview/nested_span_agent_test.rs` (G132) | 2 | 문제 없음 |
| `window_n005_agent_window_test.rs`, `window_n006_agent_window_test.rs`, `window_g132_agent_window_test.rs` | 3 | 문제 없음 |

확인한 항목은 다음과 같다.

- 없는 메서드·서명, 공개 여부
- 오류 변형
- 시료 배치
- 서로 다른 문서의 `DocumentVersion` 비교(문서 ID는 프로세스 전역 카운터라 항상 다르다)
- 창 시험의 캡처 없는 함수 클로저, `ModalWatchdog`
- 기능 게이트(`model-loopback-tests`, `native-isolated-desktop-tests`, `#![cfg(windows)]`)

### 수정

- `62c94ac5a` `g044_protected_title_keeps_its_merged_grid_when_rows_beside_it_are_refused_in_both_formats`
  - 514행이 보호된 병합 제목의 병합 영역을 `[(0, 0)]`로 기대했다. 그러나 래퍼의 `collect_table_cells`(`engine/rhwp-wrap/src/rhwp.rs` 1965–1977행)는 `cell_protect()`인 병합 셀을 `merged_cells`와 `table_cells` 어디에도 넣지 않는다. 의도된 동작이다(편집 가능한 셀 투영).
  - 그래서 두 형식 모두 첫 실행에서 실패했을 것이다.
  - 기대를 "병합 영역 없음"으로 바꿨다. 나머지 셀 6개, 보호 없는 대조군의 `[(0, 0)]`은 그대로 맞다.

### 처음 실행에서 확인될 가정 (시험 오류 아님)

- **A047**
  - HWPX→HWP→재열기에서 `protect`·`lock`·`pageBreak`가 유지되는지(시험 4의 HWP 절반).
  - HWP 세로 병합 분할과 그 사본의 `verify_copy` 통과(통합 시험 376·378행, Agent 시험 89·134·312행).
  - Undo·Redo 뒤 `PageLayout` 전체가 새로 연 배치와 같은지.
  - 새 빈 셀의 캐럿 위치 적중 시험.
- **G042**
  - HWP 행 균등 뒤 그려진 높이의 0.05 DIP 일치.
  - 열만 균등할 때 표 상자 폭의 정확 일치. 제품 HWP 검사는 1e-9 오차를 허용한다.
  - HWP에서 `tc protect`·`tbl lock` 유지.
- **G044**
  - HWP에서 `lock`·크기 보호 유지(작성자 노트와 같다).
- **N005**
  - 저장·재열기·Redo 배치의 완전 일치.
  - HWP Undo·Redo 바이트 일치.
  - HWPX 1×2·2×1·3×1·2×3·3×2·3×3의 이웃 셀 사각형. 엔진은 표 틀과 모델 요약만 검사한다.
  - HWP 셀 글자 입력 뒤 Undo의 바이트 일치.
- **N006·G132 미리보기 Agent**
  - 깊이 1 HWP 사본 증명.
  - G132 사본 재열기 배치 일치.
  - 선택 변경 뒤 `select`가 캐럿으로 되돌리는지.
- **창 시험**
  - N005: 1967의 HWP 2×3 사본 시험 통과.
  - N006: 1968 g132 시료의 HWP 사본 증명.
  - G132: 적용 뒤 미리보기 쪽(`page()`)과 재열기 `page_layout` 쪽의 완전 일치(188행).

## 교차 검토 2: nr21-agent-loop (통합 `8d35ffcbf`)

nr21-agent-loop이 12-02 0시 이후 통합에 넣은 커밋을 병합된 코드와 대조해 읽었다. 통합 병합 `ac6e19dfc`·`892efafab`가 가져온 커밋이다. 기록 노트 `c87ebd437`·`6d2aa5af2`는 판정 대상에서 뺐다. 빌드·시험은 실행하지 않았다.

**검토 10건(시험 6, 제품 수정 4), 수정 0건, 제품 결함 의심 0건.**

| 커밋 | 대상 | 판정 |
|---|---|---|
| `4a41dd191` | `STORY_ADDRESSES` 프로토콜 문구 | 문제 없음. story 실행 페이로드를 보는 시험들이 금지하는 문구(`PRIVATE`, `머리말 줄`, `첫`, `값`, `가운데`, `agent-loop-`)가 새 문구에 없다. 문구 전체를 고정한 시험도 없다. |
| `d8dcac810` | `decode_action` JSON 객체 검사 | 문제 없음. 배열·문자열·숫자·`null`, 이어 붙인 두 객체는 `Malformed`다. 중복 키는 `WireAction` 파싱에서 계속 실패한다. 기존 g018·r10 기대값(`UnknownAction`·`FieldMismatch`·`Malformed`·`InvalidText`)은 바뀌지 않는다. |
| `d8dcac810` | `g083_agent_step_replies_are_read_only_from_one_json_object` | 문제 없음. `Paragraph`는 Windows에서 `Serialize`이고, 세 객체는 각 단계로 풀린다. |
| `d8dcac810` | `n031_agent_positional_array_replies_end_the_run_unread_and_unchanged_in_both_formats` | 문제 없음. `agent_loop.rs` 308–315행에서 `Malformed`는 `RunEnd::InvalidResponse`로 끝나고 읽기·검토가 없다. |
| `e2aa66203` | `g083_agent_window_text_port_…`, `n031_agent_window_span_…` | 문제 없음. 데스크톱 함수 클로저는 캡처가 없다. `ModalWatchdog`이 있다. `gpt-4o`는 `supports_tool(StrictFunction)`이 거짓이라 텍스트 포트로 가고 `tool_choice`가 없다. 텍스트 응답은 요청 모델로 귀속된다(`openai.rs` 269행). 되돌리기 뒤 판은 새로 읽는다. 대화상자 수는 기존 N031 시험과 같다. |
| `e16d96ab6` | 좁은 용지 본문 폭에 표 맞춤 | 문제 없음. `PlainTable`이 `Copy`라 검토 클로저 뒤에도 `table`을 쓸 수 있다. `SectionPageSetup`·`PageMargins`도 `Copy`다. |
| `e16d96ab6` | `g129_docx_table_copy_fits_the_table_to_an_a5_portrait_body` | 문제 없음. 기존 Letter 가로 표 시험과 같은 모양이다. |
| `b1e34294f` | 여러 구역 고지·`source_sections` | 문제 없음. 크레이트 안 `Reviewed` 리터럴(`docx_copy.rs` 716행)도 `sections`를 받았다. |
| `b1e34294f` | `g129_docx_copy_discloses_that_only_the_last_section_paper_is_used` | 문제 없음. `detailed_losses`는 공개다. `w:pPr/w:sectPr` 문단도 추출기가 그대로 읽는다. 단일 구역의 손실 문구에는 "sections"가 없다(`PAPER_NOTICE`는 대문자 "Section"). |

### 처음 실행에서 확인될 가정 (시험 오류 아님)

- G083·N031 창 시험은 한 탭에서 거절 뒤 같은 선택으로 다시 실행한다. 실행이 선택을 지우는 코드는 없지만 이 순서는 처음이다. 되돌리기 1회 뒤 `history_availability`가 `(false, true)`인 것도 처음 확인된다.
- G129 A5: 기본 여백에서 본문 폭이 32,000 미만인지는 시험이 먼저 확인한다. 본문 폭과 같은 너비의 표를 엔진이 받는지는 처음 확인된다.
