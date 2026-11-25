# 26b3b61d Windows 찾기와 Direct2D·UI Automation 검증

근거 기준 `e3661d5f903e6147f831c3c4002dcaea04c32db1`, 제품 소스 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`. `validation-26b3b61d/test.log` 980행의 `jueony_editor_native-a818401e3ff8384b.exe`를 재사용했다. SHA-256은 `d240dbbb35abe4c02032686d3b26ad66962c273070f7e00b13eb149a87d0b76c`이다.

각 실행의 작업 디렉터리 및 `APPDATA`, `LOCALAPPDATA`, `USERPROFILE`, `TEMP`, `TMP`는 `build/find-render-owned-26b3b61d` 아래의 별도 폐기 디렉터리 절대 경로였다. 두 실행의 Windows LocalAppData Known Folder가 Codex 폐기 샌드박스 경로임을 확인했고, 제품 창을 생성하는 Direct2D 검사 직전 해당 경로에 Jueony 프로필이 없음을 대조했다. 찾기 하니스는 자기 HWND에 메시지를 보낸다. Direct2D 하니스의 키 상태는 해당 스레드에서만 지정하고 복원하며 키 메시지는 자기 HWND가 받는다. UI Automation은 하니스 HWND를 조회한다. 전역 키 입력과 공유 클립보드를 사용하지 않았다.

각 테스트를 `<바이너리> --exact <전체 테스트 이름> --ignored --nocapture`로 실행했다.

| 테스트 | 결과 |
| --- | --- |
| `find_dialog::tests::native_find_and_replace_publish_unicode_notifications_and_close` | 종료 0, 0.11초. 한글과 보충 평면 문자를 포함한 앞으로·뒤로 찾기, 바꾸기와 모두 바꾸기 알림, 잘못된 입력 거절과 창 닫기를 확인했다. |
| `window::tests::direct2d_draws_and_ui_automation_finds_the_native_window` | 종료 0, 1.49초. 실제 Direct2D 그리기와 크기 변경, 유니코드 입력·선택·캐럿, UI Automation의 창 이름 및 정확한 HWND를 검증했다. |

플랫폼 제한이나 시간 초과는 발생하지 않았다. 제품 변경과 새 빌드 없이 실행했다. 원시 로그는 `build/find-render-owned-26b3b61d`의 `result.json` 및 `{find,render}.{stdout,stderr}.log`에 있다.
