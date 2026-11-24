# NR-18 작업 09 · 로컬 검증 및 보류 범위

기준은 `b1bc968df6d415ae5d5eda74bdb20e69d5ea11ae`다. 시작 보기 백업 후보 `a2228b1cb2005d855ecc728817bf59568395e8b5`는 새 메뉴에 **1527 백업**, **1528 가져오기**를 사용한다. 1524 문단 번호와 1525·1526 홀짝 배경이 기존 ID를 유지한다.

위 후보에서 `win32_menu_ids_match_only_genuine_menu_commands`와 `native_startup_view_backup_menu_preserves_cancelled_existing_and_damaged_files`가 모두 통과했다. 로컬 로그는 `build/rhwp-wrap/nr18-b1bc-menu.log`에 있다.

## 로컬 마감 근거

- HWP·HWPX의 본문 방향 선택과 스크롤, 중첩 셀 커서와 F5 블록, 본문 인라인 PNG 강조를 문서별 보기 저장 경로에서 검증했다. [문서 보기](nr-18-document-view-state.md) · [중첩 셀](nr-18-cell-view-state.md) · [그림](nr-18-picture-view-state.md)
- 실제 Win32 머리말·꼬리말 창에서 저장된 선택을 읽고 닫은 뒤 본문 복귀 위치를 확인했다. [머리말·꼬리말](nr-18-header-footer-view-state.md)
- 같은 임시 프로필의 다른 업무 및 별도 임시 프로필에서 초안 접근을 차단했다. 양형식 강제 종료 복구, 잠긴 원본 교체 실패 및 외부 변경 충돌에서 원본과 체크포인트를 보존했다. [업무별 복구](nr-18-workspace-recovery.md)
- 사용자 지정 합성 v1 JSON으로 업무 가져오기와 실제 파일 선택기를 검증했다. 미리 보기의 SHA-256, 기존 대상 거절, 원본 바이트 보존 및 새 프로세스 조회가 통과했다. [구형 프로필](nr-18-legacy-profile-import.md)
- 시작 보기 백업의 선행 후보 `9e27e0d2`에서 실제 Win32 취소·손상·기존 파일 거절, 현재 문서 유지 및 새 창 적용이 통과했다. 같은 후보의 휴대 release 빌드·설치와 매니페스트 검증을 마쳤다. 설치본 GUI 대신 격리 테스트 GUI에서 보기 동작을 확인했다. [시작 보기 백업](nr-18-startup-view-backup.md)

## 보류

- 실제 WebView 설치에서 v1 업무 익스포트를 생성하고 실사용 프로필을 이전하는 검증은 별도다. 현재 가져오기 지원 범위는 명시적으로 지정한 업무·채팅 익스포트다. 기존 자격증명, 폴더 핸들, 전체 사용자 환경 이전은 보류한다.
- G034 백업은 시작 보기만 지원한다. 창별 활성 채팅, 본문 각주 선택 복원, 나머지 환경 설정 백업은 별도 검증이 필요하다.
- 검증 환경은 현재 Windows 호스트의 격리 데스크톱과 합성 프로필이다. 별도 물리 장치, 다른 Windows 버전·사용자 환경에서의 재현은 보류한다.
