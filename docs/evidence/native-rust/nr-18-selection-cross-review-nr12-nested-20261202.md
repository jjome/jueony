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
