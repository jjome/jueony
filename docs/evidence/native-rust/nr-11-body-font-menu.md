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

준비된 Windows GNU 컴파일러와 고정 엔진 캐시로 현재 편집기 테스트를 빌드했다. `build/rhwp-wrap/font-menu-windows-tests.exe body_font_menu --nocapture`는 1건 통과했다. 실제 Win32 메뉴 항목의 이름과 ID, 본문 `앞한📝끝`에서 `한📝`의 UTF-8 범위 3..10, 캐럿과 앵커 유지, 잘못된 ID·범위·리비전 거절, HWP·HWPX 파일 저장·재열기와 Undo/Redo를 확인했다. 테스트에서는 메뉴 항목의 ID를 적용 콜백에 전달했다. 공용 Window에 연결한 뒤 팝업에서 직접 선택·취소하는 검사가 남아 있다.
