# NR-11 A010 저장 모양을 공유하는 문단 스타일 생성

기준 `a7b81141f55beab7a75eb11c9c9d5147ac123ee5`, 고정 엔진 `14adbbf83c779371`(255패치). 새 정의는 원본 문단·글자 모양 ID를 그대로 참조한다. 기존 이름 변경과 같은 NFC 정규화로 로컬·영어 이름의 동일 및 모호 충돌을 거절한다. 글자 정의는 원본이 될 수 없다. 가져오기, 공용 레지스트리와 A008 메뉴는 변경하지 않았다.

```powershell
cargo test --offline --locked -j 2 --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/a010-target --lib new_paragraph_style_reuses_stored_shapes_in_both_formats -- --nocapture
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/a010-target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native -- body_style_creation_and_popup_application_have_separate_history native_next_paragraph_style_enter_and_history_roundtrip native_openai_a008_next_style_release_menu --include-ignored --nocapture --test-threads=1
```

Windows GNU 캐시와 `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0`을 사용했다. 로그는 `build/rhwp-wrap/a010-wrapper.log`, `build/rhwp-wrap/a010-win32.log`, `build/rhwp-wrap/a010-memory.log`다. 별도 A010 제품 승인과 한컴 한글 직접 비교는 후속 범위다.

래퍼 1건과 Win32 3건 통과. 래퍼에서 원본과 새 정의의 모양 ID, 원본 이름과 다음 링크, 본문 참조, 모양 레코드 개수를 양형식 재열기에서 대조했다. 동일·NFC 동등 이름 및 글자 스타일 원본의 거절 전후 저장 바이트와 복원 바이트가 일치했다. 기존 Win32 생성·적용의 별도 Undo, 두 형식 저장 재열기, A008 실제 Enter와 AI 승인 회귀가 통과했다. 링크 검사는 각각 가용 5,394,076 KiB와 3,614,816 KiB에서 시작했다.
