# Windows 편집기 메뉴

이 문서는 [Win32 메뉴 어댑터](../src/document_menu.rs)에 대응한다. 파일, 편집, 보기와 AI 메뉴를 현재 창의 명령으로 연결한다.

## 자기 계약과 사용 계약

- 메뉴마다 고유 식별자를 배정한다. 창이 메뉴에서 받은 `WM_COMMAND`만 해석하고, 컨트롤 알림이나 알 수 없는 ID는 다른 경로에서 처리한다. [Windows 메뉴 명령](https://learn.microsoft.com/en-us/windows/win32/menurc/wm-command)
- 메뉴 명령은 기존 단축키와 같은 파일·선택·문서 편집·확인 함수를 호출한다. 접근 가능한 기본 Win32 메뉴와 키보드 접근 문자를 사용한다.
- 메뉴 설치까지는 생성자가 핸들을 정리한다. 설치가 성공하면 메뉴와 하위 메뉴의 수명은 창에 따른다. [SetMenu](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setmenu) · [DestroyMenu](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-destroymenu)

## 로컬 IPR

1. 메뉴 항목에 이름, 식별자와 현재 단축키를 붙인다.
2. 준비한 메뉴를 창에 연결하고, 명령 메시지의 출처와 ID를 확인한다.
3. 창이 현재 입력·대화상자·문서 상태에 따라 동일한 명령을 실행한다.

파일의 최근 문서 하위 메뉴를 열면 현재 프로필의 최신 경로를 표시한다. 항목의 ID는 표시 시점에 캡처한 경로를 사용한다. 다른 창에서 최근 순서를 바꿔도 사용자가 보았던 항목을 연다. [Windows 하위 메뉴 초기화](https://learn.microsoft.com/en-us/windows/win32/menurc/wm-initmenupopup)
