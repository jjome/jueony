# NR-18 N018 표 셀의 새 프로세스 편집 이력

기준 `185772952c5463fbe40fe0692b2f07a5a7d322e6`. 기존 폐기 프로필 소유 검사와 HWND 하니스를 재사용한 시험 전용 후속이다. 두 프로세스는 서로 다른 PID를 확인한다. 작성 프로세스는 합성 HWP·HWPX 두 칸 표에서 실제 셀 클릭과 방향키로 첫 한글 한 음절을 선택한다. `WM_CHAR`로 한 번 편집하고 메뉴 Undo/Redo와 일반 저장을 호출한 뒤 창과 프로세스를 닫는다.

새 프로세스는 동일하게 저장된 셀을 선택하고 이전 Undo·Redo 둘 다 비어 있음을 실제 메뉴 결과, 동일 개정과 동일 셀 값으로 확인한다. 새 한 글자 입력 뒤 Undo·Redo가 한 번씩만 동작해야 한다. 별도 동형식 사본 재열기에서 새 셀 내용, 이웃 셀, 본문을 확인하고 이전 프로세스가 저장한 원본 바이트와 대조한다. 제품 수명, 복구와 승인 정책은 유지했다.

격리 Windows 앱의 exact `window::recovery_process_test::n018_saved_cell_history_starts_empty_after_cold_restart`가 HWP·HWPX에서 통과했다. 기존 본문 이력 초기화와 오래된 폐기 승인 대조도 통과했다. 각주 선택 경로는 별도 검수 대상이다. [85·86차 검수 결과](nr-26-batch85-86-retry-windows.md) · [기존 본문 재시작 및 승인 거절 근거](nr-17-n018-history-session-lifetime.md)
