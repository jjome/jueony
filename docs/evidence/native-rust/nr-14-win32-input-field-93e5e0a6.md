# NR-14 Win32 본문 입력 누름틀 편집

기준 main은 `93e5e0a6`이다. 단순 누름틀 포트 `c0b7b60a`를 독립적으로 재적용한 커밋은 `ab0e6d9e`다. Win32 메뉴와 모달 후보는 `a717caa226e99e3553023e8b90ed611341e65495`다. 책갈피 후보 커밋은 포함하지 않았다.

본문의 단순 입력 누름틀에 캐럿을 놓고 **캐럿 위치의 누름틀 편집**을 실행한다. 한 줄 모달이 현재 필드 이름과 값을 표시한다. 적용 직전 문서 버전과 필드 주소·기존 값을 재확인하고, 적용 후 캐럿을 필드 시작에 둔다.

격리 Win32에서 HWP·HWPX 각각의 실제 모달 소유자, 입력과 취소, U+FFFC 거부, 정상 한글·보조 평면 문자 입력, 본문 포커스·캐럿 복귀를 확인했다. 거부·취소는 리비전과 원본 바이트를 보존했다. 저장·재열기와 한 단계 Undo에서 필드 ID·이름, 주변 본문, 원래 값을 대조했다. 이 검사와 메뉴 ID, 각주·미주 모달 회귀는 4/4 통과했다. 래퍼에서는 빈 값 저장·재열기, 줄바꿈 거부, 동일 값의 변경 없음, 체크포인트 복원을 포함한 별도 테스트가 통과했다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/93-field-validation --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native native_body_input_field_modal_roundtrips_both_formats -- --nocapture --test-threads=1
cargo test --offline --locked --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/93-field-wrapper --lib 'rhwp::fields::tests' -- --nocapture --test-threads=1
```

실제 실행은 고정 엔진과 Windows GNU 1.93.1의 기존 의존성 캐시로 `rustc --test`를 사용했다. 로그는 `build/rhwp-wrap/win32-ea16d34/93-input-field-*.log`에 있다. 실제 한글 앱과 물리 키보드·IME는 `NOT_RUN`이다. 복합·중첩 필드와 메모는 별도 범위다.
