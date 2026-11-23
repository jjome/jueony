# NR-11 A029 글꼴 선언 조회와 Win32 선택 메뉴 후보

## 소비자 계약

- `Jueony::font_declarations(version, language)`는 지정 문서의 언어 슬롯에 선언된 `(id, name)`을 선언 순서대로 반환한다. 언어 슬롯은 0~6이며, ID는 해당 문서와 슬롯 안에서만 유효하다. 같은 이름의 선언은 각각의 ID로 구분한다.
- Win32 호출자는 `Preview::capture_body_font_menu(language)`로 한 문단의 현재 선택과 리비전을 캡처한다. 메뉴에는 글꼴 이름과 선언 ID가 함께 표시된다. 다른 슬롯의 글꼴 참조가 섞여 있으면 편집을 거절한다.
- Preview나 Window의 가변 빌림을 해제한 뒤 `captured.choose(hwnd, screen_x, screen_y)`를 실행한다. 좌표는 화면 기준이다. 취소는 `Ok(None)`이다.
- 선택한 ID는 원래 Preview의 `apply_body_font_menu(captured, id)`에 전달한다. Preview가 다르거나 리비전이 바뀌면 `StaleVersion`, 선택 범위가 바뀌거나 목록에 없는 ID를 전달하면 `InvalidRange`다. 성공하면 기존 선택을 유지하며 새 글꼴을 한 번의 편집으로 적용한다.

공용 Window에서는 위 세 호출을 메뉴나 단축키에 연결하고 결과를 화면에 반영하면 된다. Windows 테스트는 메뉴 항목의 실제 Win32 문자열과 선택 적용 경로를 다룬다.

## 재현 명령

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/font-menu-target --bin jueony-editor-native body_font_menu
```

후보 단계의 `build/rhwp-wrap/font-menu-windows-tests.exe body_font_menu --nocapture`는 1건 통과했다. 실제 Win32 메뉴 항목의 이름과 ID, 본문 `앞한📝끝`에서 `한📝`의 UTF-8 범위 3..10, 캐럿과 앵커 유지, 잘못된 ID·범위·리비전 거절, HWP·HWPX 파일 저장·재열기와 Undo/Redo를 확인했다. 이 단계에서는 메뉴 항목의 ID를 적용 콜백에 전달했다.

## f71f6bae 기준 공용 메뉴 연동

`편집 > 글꼴 선택`의 하위 7개 명령 ID는 한글부터 사용자까지 `1501`~`1507`이다. 04의 구역 나누기 명령 `1500`과 최근 문서 범위 `1600`~`1609`를 유지한다. 서식 메뉴 수신기는 `MenuCommand::font_language()`로 언어 슬롯을 구하고, `WindowState::choose_body_font`에서 TSF 입력을 정리한 뒤 팝업을 연다. 팝업을 기다리는 동안 Preview를 빌리지 않으며, 취소하면 편집하지 않는다.

첫 아홉 항목에는 숫자 접근 키를 표시한다. 테스트는 실제 `WM_COMMAND`로 라틴 슬롯을 열고, `EndMenu`를 호출해 닫은 뒤 같은 팝업의 접근 키 `1`로 첫 선언을 선택했다. 범위가 없으면 명령을 거절했다. 취소 후 리비전과 TSF 선택을 비교했고, 적용 후 리비전이 한 번 증가하고 캐럿 방향과 선택 범위가 유지되는 것을 확인했다. HWP와 HWPX를 각각 저장·재열기해 `한📝`의 라틴 참조만 변경됐음을 확인했다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/font-menu-target --features native-isolated-desktop-tests --bin jueony-editor-native font_menu
```

Windows GNU 도구와 고정 엔진 캐시로 빌드한 `build/rhwp-wrap/font-entry-windows-tests.exe --nocapture --test-threads=1 font_menu win32_menu_ids_match_only_genuine_menu_commands`는 **3건 통과**했다. 격리 데스크톱 생성에 필요한 권한으로 실행했다.
