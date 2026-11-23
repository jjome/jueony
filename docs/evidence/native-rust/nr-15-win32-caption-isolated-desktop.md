# NR-15 / B079 격리 HWND 표 캡션 검증

최신 기준 `64033d63`을 배정 브랜치의 `3179fc50`에 반영했다. [선택 표 캡션 후보](nr-15-win32-selected-table-caption.md)의 Win32 메뉴와 모달을 검증한다.

테스트 스레드를 새 비활성 데스크톱에 연결하고 실제 편집기 HWND를 만든다. 바탕 화면 전환은 호출하지 않는다. 마우스 메시지로 본문 직속 표의 셀을 선택하고 메뉴 명령을 전송한다. 모달 안에서 Win32 편집 컨트롤에 한글과 보조 평면 문자를 입력한 뒤 취소 또는 승인 메시지를 보낸다.

선택·탭 변경 시나리오는 모달이 정상 변경 경로를 막는지 먼저 확인한다. 이어 테스트 드라이버가 선택 상태 또는 실제 활성 탭을 바꾼 뒤 늦은 승인 메시지를 전송해 적용 직전의 소유자 검사를 검증한다. 후속 확인은 두 형식의 저장·재열기, 다른 표 보존, 메뉴 Undo 한 번으로 원래 직렬화 바이트 복원, 입력 파일 바이트 유지다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/nr-15-target --features native-isolated-desktop-tests --bin jueony-editor-native native_selected_table_caption_modal_recovers_both_formats -- --test-threads=1 --nocapture
git diff --check
```

실제 빌드는 [기존 Windows GNU 캐시](nr-15-picture-selection-resize.md)와 새 wrapper·editor를 링크한 `rustc --test`를 사용했다. 기본 샌드박스에서 `CreateDesktopW`가 `0x80070005`를 반환하므로 이미 빌드한 표적 테스트 실행에 데스크톱 생성 권한이 필요했다.

```text
Hwp: cancel, stale selection, stale tab, apply, reopen and undo passed
Hwpx: cancel, stale selection, stale tab, apply, reopen and undo passed
isolated desktop handle retained until the dedicated child exits
test result: ok. 1 passed; 0 failed; 0 ignored; 168 filtered out
```

테스트 스레드는 종료 전에 원래 데스크톱으로 돌아간다. 이번 실행에서는 `CloseDesktop`이 `ERROR_BUSY`를 반환해 핸들의 수명을 별도 자식 프로세스의 종료까지로 제한했다. 부모 테스트는 자식의 정상 종료를 확인했다. [Microsoft Win32 CloseDesktop](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-closedesktop)
