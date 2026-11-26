# NR-16 G012 네이티브 통합 메뉴와 키 진입

기준 `6164cccad`. `Window::create`는 `document_menu`의 메뉴 바를 HWND에 한 번 붙인다. 앱 메뉴의 항목과 명령 ID는 해당 모듈에서 관리한다. 기존 `win32_menu_ids_match_only_genuine_menu_commands`에서 항목의 ID 유일성과 컨트롤 알림 구분을 검사한다. 다른 기능의 컨텍스트 메뉴는 해당 작업과 소유 컨트롤을 위한 것이며 이번 검수 대상은 현재 통합 메뉴 바다.

파일 메뉴의 새 문서 탭·현재 문서 탭 닫기는 Ctrl+T·Ctrl+W와 같은 `FileCommand`에 도달한다. 메뉴는 파일 대화상자가 활성일 때 멈추고 키는 공통 `begin_file_prompt`에서 차단된다. 검토한 경로에서 별도 실행 핸들러나 이중 탭 생성·닫기 경로를 발견하지 않았다. 편집 팝업의 활성화 갱신은 Preview의 대상 판정을 사용한다. B120·B079 및 다른 문맥의 실행은 이번에 수정하지 않았다.

신규 `window::window_tabs_test::g012_native_file_menu_and_tab_shortcuts_share_the_document_owner`는 격리 HWND에 붙은 파일 메뉴에서 두 항목이 한 번씩 존재하는지, 파일 모달 가드가 두 입구를 막는지, 메뉴→키 및 키→메뉴 조합으로 정확히 탭 하나를 열고 닫으며 원래 탭·개정·파일 바이트를 보존하는지 검사한다. `git diff --check`를 통과했다. #17 링크 순번에 맞춰 타입 검사 및 실행은 하지 않았다. 다음 확인은 같은 소스에서 새 표적과 기존 메뉴 ID 표적 실행이다. 정규 설치 및 한글 비교는 별도다.
