# G114 HWP Cut 메뉴와 격자 범위

기준 `e53fb6f3367703a4e509c633d4ce02b805960460`. 기존 Cut 메뉴의 WM_COMMAND와 Ctrl+X를 동일한 클립보드 명령으로 보낸다. 선택 좌표가 (0,0)부터 (1,1)까지라는 조건과 함께 열린 문서의 현재 리비전에서 한계 4셀의 비병합 격자 조회가 실제 (2,2)를 반환해야 전체 표로 분류한다. 복사와 잘라내기가 이 판정을 공유한다. 래퍼의 HWP 사본 보존 검수와 HWPX 거절 경계는 [이전 검수](nr-04-g114-hwp-cut-bce64234.md)와 같다.

`build/g114-cut-menu/build-window.ps1`에서 기존 256패치 `2d33cc40da36477e` 오프라인 의존성으로 단일 코드 생성 잡을 사용한다. `run-window.ps1`이 새 폐기 프로필과 독립 데스크톱에서 합성 클립보드로 표적을 실행한다. 실제 OS 클립보드와 출시 설치본은 시험에 포함하지 않는다.

격리 Win32 세 표적이 통과했다. 로그는 같은 폴더의 각 `*-run.log`와 `*-exit.log`에 있다.

- `window::window_tabs_test::g114_whole_table_clipboard_roundtrip_with_one_undo` (6.00초). HWP 메뉴와 Ctrl+X 각각의 성공, Busy·게시 실패, 외부 파일 교체, 앱 편집 포트의 쓰기 보호·이전 리비전 거절, 원본 및 이웃 텍스트 보존, 한 Undo/Redo와 같은 형식 재열기를 검사했다. HWP 두 경로와 HWPX 메뉴 시료의 3×3에서 실제 부분 블록 선택 표시가 있어도 구조/텍스트 게시를 호출하지 않았다. HWPX 전체 표 삭제를 거절하고 HWP/HWPX의 구조 복사·붙이기를 확인했다.
- `window::body_span_paste_test::native_cut_requires_both_formats_in_body_and_same_cell` (1.09초). 양형식 본문과 동일 셀의 텍스트 잘라내기 회귀 통과.
- `window::window_tabs_test::window_table_caption_test::native_inline_png_cut_requires_confirmed_publication_in_both_formats` (0.57초). 양형식 PNG 잘라내기 회귀 통과.

Busy와 실패는 클립보드 단계 중단으로 주입했다. 메뉴를 열고 Esc로 닫는 동작과 게시 중 탭 전환은 별도 시험하지 않았다.
