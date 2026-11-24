# NR-14 본문 점 책갈피 이름 바꾸기

기준 main은 `2e189336`이다. 책갈피 포트는 `e6098c56`, 실제 Win32 사용자 진입점은 `7b18e4ecc2a750200c8807a85e628b33c5bace42`다.

본문의 점 책갈피 위치에 캐럿을 놓고 **캐럿 위치의 책갈피 이름 바꾸기**를 실행한다. 적용 직전에 문서 버전, 정확한 주소와 원래 이름을 확인한다. 기존 엔진이 지원하는 본문 점 책갈피를 대상으로 한다.

격리 Win32 데스크톱에서 `native_point_bookmark_rename_roundtrips_both_formats`와 `win32_menu_ids_match_only_genuine_menu_commands`가 통과했다. HWP·HWPX 각각에서 Win32 편집기에 키 메시지로 캐럿을 이동하고, 소유 HWND를 확인한 다음 모달 편집 컨트롤에 `WM_CHAR`로 새 이름을 입력했다. 취소와 적용 후 본문 포커스·캐럿, 버전과 저장 전 원본 바이트를 확인했다. 저장·재열기에서 동일한 책갈피 주소·본문·이웃 책갈피를 확인하고, 한 단계 Undo와 재저장으로 원래 이름을 복원했다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/bookmark-validation --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native $filter -- --nocapture --test-threads=1
```

실제 실행은 고정 의존성을 사용하는 Windows GNU Rust 1.93.1 `rustc --test`로 빌드했다. 로그는 `build/rhwp-wrap/win32-ea16d34/2e-bookmark-*.log`에 있다. 직접 빌드 재시도에서 Cargo manifest 환경 변수를 설정했고, 합성 문서는 기존 편집 포트의 문단당 책갈피 하나 조건에 맞췄다. 물리 키보드·IME, 실제 한글 앱, 점 책갈피 추가·삭제의 Win32 경로, 메모·누름틀은 이번 검사 범위 밖이다.
