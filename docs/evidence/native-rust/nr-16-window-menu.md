# NR-16 Windows 기본 메뉴·새 문서 검증

2026-11-23 · Windows x64 GNU

파일·편집·보기·AI의 네 기본 메뉴가 실제 Win32 창에 연결된다. 기존 파일·편집 명령과 같은 실행 경로를 사용한다. 새 문서는 현재 편집의 저장 여부를 확인하고 새 빈 문서를 준비한다. Windows 바이너리 검사 69개에서 메뉴 식별자와 입력 출처, 실제 HWND의 메뉴 개수, 컨트롤 알림 거절, 새 빈 문서 생성, 원본 HWPX 바이트 보존과 메뉴 실행 취소를 확인했다. 기존 UI Automation 창 조회도 통과했다. [메뉴 계약과 Windows API](../../../apps/editor-native/.dosa/document_menu.md)

`build/rhwp-wrap/test-editor-menu-window.log` SHA-256은 `db46b6914e24578098014873a1bea6a8e84d6cf7cec12d7b0a4f90dc13706249`다. 문서 탭, 작업 창, 스크린리더와 한글 명령 비교는 후속 단계다.
