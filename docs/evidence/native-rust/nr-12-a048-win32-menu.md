# A048 Win32 표 나누기

기준 332ca5c72b38efdd9a3cacf24f6aefbd8fe7e6e5. 기존 표 편집 명령에 ID 1781을 추가했다. 지원되는 HWPX 2×2 표의 둘째 행을 선택하고 확인 창에서 예를 누르면 해당 행 위에서 나뉜다. 확인이 끝날 때 탭·문서 버전·페이지·셀 위치·캐럿을 재확인하고 기존 A048 도메인 포트를 호출한다. 쪽 나눔과 행 삽입은 기존 명령을 사용한다.

고정 준비 엔진과 기존 Windows GNU Rust 오프라인 캐시로 build/rhwp-wrap/g098/run-a048-window.ps1 실행. native_a048_menu_confirms_cancels_and_reopens 1건 통과(a048-window.log). 격리 HWND의 실제 메뉴와 예/아니요 모달, 선택 셀 이동 후 캡처 대상 거절, 첫 행·분할 후 한 행 표·HWP·병합 HWPX 거절, HWPX 사본 저장·별도 재열기·Ctrl+Z 한 번·원본 바이트 보존을 확인했다. 같은 바이너리의 native_g098_vertical_rows 회귀와 document_menu::tests도 통과했다. 사본은 앱 저장 서비스로 저장했다. 실제 사용자 입력, 파일 대화상자, 모델과 Agent는 검증 범위 밖이다.
