# NR-15 · G022 Win32 수식 P 키 읽기 전용 범위

기준 `19c809bd`. P 키는 선택한 본문 직속 수식의 원래 스크립트와 조판 경계의 너비·높이를 읽기 전용 속성창에서 표시한다. 기존 제품 경로는 유지하고 이웃 수식의 실제 HWND 속성창을 추가로 열어 두 소유자의 스크립트와 치수가 각각 표시됨을 확인한다. 수식 스크립트 편집이나 다른 개체 기능은 추가하지 않았다.

HWP·HWPX 재열기에서 앱과 래퍼 공개 투영을 직접 비교한다. 물리 쪽의 두 직접 수식에 대해 구역·문단·개체 주소, 조판 치수, 지원되는 SVG 결과가 일치해야 한다. 기존 표 안 수식·일반 본문 선택의 거절, 리비전과 Undo 이력의 무변경, 원본과 저장본 바이트 검사를 유지한다.

```powershell
cargo test --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native native_equation_inspector_picks_visible_body_bounds_and_preserves_both_formats -- --test-threads=1 --nocapture
```

위 명령은 재현용이다. Windows GNU Rust 1.93.1과 공식 엔진 `14adbbf83c779371`의 255개 패치를 대조했다. 같은 소스의 기존 래퍼를 재사용하고 현재 앱의 좁은 Win32 표적만 컴파일했다. 산출물·폐기용 프로필은 `build/g022-equation-key`다. 전체 Cargo와 외부 한글 검증은 실행하지 않았다.

실행 결과는 격리 HWND 표적 1개 통과(실패 0, 필터 제외 468, 1.19초)다. HWP와 HWPX 모두 통과했다. 실행 로그는 `build/g022-equation-key/test.log`에 있다.
