# NR-17 / NR-26 · 결재 제출본 이력과 정확 위치 이동 검수

인수인계 계획 기준 `39d3f3fd7c4a173e287b2503a262732460fd73bd`. 18차 검수 제품 `0c2f5cfb0922c3a7605883094890e9b90c473b91`과 앱 전체, 래퍼 소스 및 래퍼 Cargo.toml의 Git 바이트 차이는 없었다. 래퍼 차이는 제품 소스 범위 밖의 `tests/overlap_tail_storage.rs`뿐이었다. 고정 257패치 엔진 `ccf528d99a449241`의 기존 격리 EXE SHA-256 `77868e4da4dd5e1ce0296618210bc5f762ac1d647d9ee7aec05b2af7c9eda3a1`을 실행 전후 대조했다. [18차 출처와 빌드](nr-26-batch18-windows-verification.md)

## 실제 Windows 결과

각 표적을 전용 APPDATA·LOCALAPPDATA·TEMP, 별도 프로세스와 기존 격리 데스크톱 하니스에서 순차 실행했다. 세 번 모두 표적 등록 1개, 실행 1개, 종료 코드 0, stderr 없음. 설치나 실제 사용자 프로필은 사용하지 않았다.

| 표적 | 실행으로 확인한 범위 | stdout SHA-256 |
| --- | --- | --- |
| `history_pane_compares_two_saved_versions_in_both_formats` | HWP/HWPX 각각 합성 업무 루트에서 실제 편집기 저장 명령 2회, 두 저장 바이트와 Git 이력의 일치, 왼쪽 이력 버튼(1706), 한글 이름 `결재 제출본` 등록 및 선택. 저장본 비교와 현재↔이름 붙은 버전 비교, 2행 1열에 입력한 `1,450만 원`, 업무/탭 전환 때 오래된 비교와 이름 요청 거절, 이력·원본 보존. 두 과거 저장본 비교에서는 이동 버튼이 생기지 않는 것도 확인. | `DEB8742E94C78F579CDCED12920D9BCF4106FE0C3BC02C1DE8D42938A6D8DAE0` |
| `workspace_history_comparison_jumps_without_editing_or_consuming_undo` | HWP/HWPX 각각 실제 Git 저장본과 현재 미저장 상태의 비교에서 평면 2행 1열 셀 및 본문 1문단으로 이동. 현재 탭·리비전·미저장 상태, 디스크/이력 바이트와 기존 Undo/Redo 보존. 이동용 셀 문자열은 `new cell`이다. | `0AA0B5B9BB1E468B33EEC1688D56D27A8FC064B2B4A69522BE3E013EAAC56031` |
| `history_comparison_highlights_merged_cells_and_keeps_ambiguous_addresses_read_only` | 양형식의 가로 병합·세로 병합·다쪽 합성 표 6개. 명확한 1행 1열 병합 영역과 프리뷰 강조 경계가 일치했다. 다쪽 모호 좌표는 주소만 표시했고 이동 버튼·강조가 없었다. 원본·편집 버전과 Undo를 보존했다. | `2262CA98D9AA3915DE57F42DC1B81B038C77D76E836C8A41B49E526732BC84E5` |

로그는 `build/nr17-handoff-history-39d3/<필터>`의 `stdout.log`, 빈 `stderr.log`, `exit.log`, 전체 등록명과 인수를 담은 `command.json`에 있다. 빈 stderr SHA-256은 세 건 모두 `E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855`다.

## 인수인계 계획과의 차이

양형식 업무 루트 저장과 이름 등록·조회가 한 Win32 표적에서 충족됐다. 평면 표의 정확한 셀 이동과 병합 영역 강조는 각각 실제로 확인했다. 인수인계의 고정 장비비 시료에서 `12,000,000원 → 14,500,000원`을 비교하고, 동일한 `결재 제출본` 비교 결과에서 1구역 1쪽 2행 2열을 실제 클릭해 강조하는 단일 설치 관통 검증은 남아 있다. 18차 이름 시험의 2행 1열과 별도 이동 시험을 이 시나리오의 성공으로 집계하지 않았다. 설치 앱, 실제 공급자, 접근성 및 DPI 변경은 미실행이다. [계획](../../149-native-rust-work-plan.md) · [고정 장비비 시료](nr-26-a5accd68-workspace-corpus.md)

재현은 18차 EXE를 지문으로 검증한 뒤 아래 등록명을 각각 새 격리 프로필에서 실행한다. GUI 링크나 제품 변경은 필요 없었다.

    isolated-app-tests.exe window::history_comparison::tests::history_pane_compares_two_saved_versions_in_both_formats --exact --include-ignored --test-threads=1 --nocapture
    isolated-app-tests.exe window::comparison_test::workspace_history_comparison_jumps_without_editing_or_consuming_undo --exact --include-ignored --test-threads=1 --nocapture
    isolated-app-tests.exe window::comparison_test::history_comparison_highlights_merged_cells_and_keeps_ambiguous_addresses_read_only --exact --include-ignored --test-threads=1 --nocapture
