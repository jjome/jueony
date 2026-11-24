# NR-14 Win32 이전·다음 미주 이동

기준은 각주·미주 합류 후보 `57d470cd`다. 탐색 포트 `b2d1f341`를 `5405040b`로 재적용했다. 이동 기능은 독립 브랜치에 있다.

고유한 본문 미주 표시의 캐럿에서 **이전 미주로 이동** 또는 **다음 미주로 이동**을 실행한다. 문서 순서의 인접 미주를 찾아 해당 쪽의 본문 표시로 포커스와 캐럿을 옮긴다. 각주는 건너뛰고 문서 양끝에서 멈춘다. 현재 캐럿 또는 목적지의 미주 주소가 모호하면 기존 캐럿과 쪽을 유지한다.

격리 Win32의 `native_endnote_navigation_moves_body_caret_across_pages_in_both_formats`가 HWP·HWPX 모두 통과했다. 같은 문서의 두 구역에 각주와 미주를 함께 배치했다. 첫 미주에서 이전, 다음 쪽으로 이동, 마지막 미주에서 다음, 첫 쪽으로 복귀, Undo 빈 스택을 실제 메뉴로 확인했다. 각 동작 뒤 본문 위치와 쪽, 편집 창 포커스, 문서 버전과 원본 파일 바이트를 대조했다. 각주·미주 편집 모달과 메뉴 ID 3건, 엔진 래퍼 `rhwp::notes::tests` 3건도 통과했다.

## 재현

고정 엔진과 Windows GNU Rust 1.93.1, 격리 데스크톱 권한이 있는 Windows에서 실행한다. 이번 실행은 고정 의존성 캐시 기반 `rustc --test`로 빌드했다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/216-endnote-nav-validation --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native $filter -- --nocapture --test-threads=1
cargo test --offline --locked --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/216-endnote-nav-engine --lib 'rhwp::notes::tests' -- --nocapture --test-threads=1
```

로그는 `build/rhwp-wrap/win32-ea16d34/216-endnote-nav-*.log`에 있다. 실제 한글 앱은 `NOT_RUN`이다.
