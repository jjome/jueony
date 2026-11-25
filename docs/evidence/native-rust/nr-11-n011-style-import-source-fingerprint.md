# NR-11 N011 가져오기 원본 지문 확인

기준은 `2bb4835e35dc967dd46975e2cc9a060a47b8b53a`이다. 담당 파일은 `apps/editor-native/src/window_body_style.rs`이다. 공식 준비 엔진 `2d33cc40da36477e`의 256개 패치 SHA-256을 대조하고 기존 Windows GNU 오프라인 Cargo 캐시를 전용 무시 경로에 복사했다.

스타일 목록을 만든 바이트의 SHA-256과 사용자가 입력한 원본 경로를 선택에 묶는다. 이름 확인 뒤 편집 경계에서 기존 64 MiB 제한으로 원본을 다시 읽는다. 파일이 바뀌었거나 읽을 수 없으면 대상 편집을 시작하기 전에 알린다. 지문이 일치할 때는 스타일 목록을 만들었던 바이트를 기존 리소스 재매칭 포트로 넘긴다.

격리 Win32 하니스는 실제 가져오기 메뉴에서 스타일을 고른 뒤 이름 확인창이 열린 동안 같은 경로의 원본을 유효한 다른 합성 파일로 바꾼다. HWP와 HWPX 각각의 동일·교차 형식 조합에서 거절 안내, 대상 선택·리비전·Undo 보존, 교체 파일 바이트를 확인한다. 기존 파일을 복원하고 다시 가져와 저장 사본, 리소스 및 Undo/Redo도 대조한다.

```powershell
cargo test --offline --locked -j 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/n011-target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native -- import_body_style_menu_preserves_source_and_target_history --nocapture --test-threads=1
```

격리 Win32 표적 1건 통과, 실패 0건. HWP→HWP, HWPX→HWPX, HWP→HWPX, HWPX→HWP의 원본 교체를 모두 거절했다. 첫 컴파일은 기준의 기존 loopback 테스트 모듈에서 기능 조건으로 인해 실패했다. 위와 같이 두 기능을 켜고 같은 표적을 실행했다. 로그 SHA-256은 ac549cf536cc3e6a0d1e74dad3cae63bdb672c11781b933f184347805a73105b 이다.

실행 로그는 `build/rhwp-wrap/n011-win32.log`에 있다. 동시에 파일을 쓰는 프로그램과의 파일 잠금, 실사용 문서, 한글 앱 비교, 전체 빌드와 전체 테스트는 이번 범위 밖이다.
