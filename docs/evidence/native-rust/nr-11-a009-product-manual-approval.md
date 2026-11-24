# NR-11 / NR-21 A009 수동 제품 승인 연결

기준은 `15567e33`, 준비 엔진은 `14adbbf83c779371`(255패치)이다. 기존 **문단 스타일 관리…**에서 활성 탭의 현재 본문 스타일을 선택하고 이름을 입력하면, 참조를 완전히 열거할 수 있는 문서에서 사본 검증을 실행한다. 이어 실제 확인 창에서 이름 전후, 정의 ID, 본문 주소와 다음 스타일 링크를 보여 준다. 승인 객체는 한 번만 소비하며 탭·리비전·선택과 디스크 바인딩을 검증한다. 다른 정의를 선택했거나 참조 열거를 지원하지 않는 문서는 기존 수동 관리 동작을 유지한다.

```powershell
cargo check --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --bin jueony-editor-native
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native -- native_paragraph_style_rename a009_synthetic_style_rename --nocapture --test-threads=1
```

Windows GNU 고정 엔진 캐시를 사용하며 로그는 `build/rhwp-wrap/a009-product-check.log`, `build/rhwp-wrap/a009-product-win32.log`다. 제품 AI 전송 및 메뉴 연결은 별도 범위다.

**일반 바이너리 검사 통과, Win32 표적 2건 통과.** HWP·HWPX에서 실제 이름 입력과 후속 확인 창을 열었다. 후속 확인 취소와 다른 실제 탭으로 전환한 뒤 확인을 거절했고, 정상 확인을 두 번 보내도 한 단계만 기록됨을 확인했다. 저장한 사본 재열기, 한 번 Undo, 원본과 다른 스타일 연결 보존을 검사했다.
