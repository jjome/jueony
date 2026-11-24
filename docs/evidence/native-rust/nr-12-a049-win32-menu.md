# A049 Win32 다음 표 붙이기

기준 fbd33d5a3342c93faef14d45bd8d5cd6a8c4b73c. 표 편집 메뉴 ID 1782. 기존 래퍼의 호환·배치 검사를 읽기 전용 조회와 실제 편집에 함께 사용한다. 현재 표와 바로 다음 표의 문단 번호, 제거되는 빈 구분 문단을 확인창에 표시한다. 확인 후 탭, 문서 버전, 파일, 페이지, 선택 셀과 위치를 재대조한다. A048과 G098 명령은 유지했다.

고정 준비 엔진과 Windows GNU Rust 오프라인 캐시에서 build/rhwp-wrap/g098/run-a049-window.ps1을 실행했다. a049-window.log의 native_a049_menu_confirms_cancels_and_reopens 1건 통과. 격리 HWND 실제 메뉴와 예/아니요, 셀 이동 후 캡처 대상 거절, 열 너비가 다른 표에서 메뉴 비활성 및 명령 거절, HWPX 사본 저장·다른 인스턴스 재열기·원본 바이트 보존·Ctrl+Z 한 번을 확인했다. 같은 바이너리에서 native_a048_menu, native_g098_vertical_rows 및 document_menu::tests 3건 통과(a049-regression.log). 탭 변경은 적용 직전 비교 코드로 보호하며 모달 도중 강제 탭 전환은 별도 시험하지 않았다. 사본 저장은 앱 서비스로 실행했다. 파일 대화상자와 Agent는 미검증이다.
