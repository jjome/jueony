# NR-11 N013 스타일 번호 확인 중 문서 탭 전환

기준 `005ee8fe0`. Portable 스타일마당 JSON v1의 Win32 메뉴와 CLI 진입은 읽기 전용 미리보기다. 파일과 업무 범위를 확인하고 정의 지문·참조를 표시하지만, 번호 배정이나 네이티브 문서 스타일 내보내기로 넘기는 입력은 없다. 이 기준에서 스타일마당 v1 JSON을 내보내는 제품 명령은 확인되지 않았다. 네이티브 문단 스타일 내보내기는 동형식 HWP/HWPX 사본을 만드는 별도 메뉴로, 기존 실제 왕복 표적을 사용한다.

수동 Ctrl+숫자 배정은 문서 목록에서 고른 스타일을 확인창에 표시한다. 승인 뒤 기존 `formatting_target_matches`가 탭·본문 대상·업무·파일 소유를 대조하고 저장 범위와 정의도 검증한다. 이번 시험은 원본 두 개를 유지하면서 실제 확인창 안에서 시험용 탭 전환 훅으로 탭을 바꾼다. 두 파일은 같은 스타일 이름·ID를 가지며 다음 문단 스타일 정의가 다르다. 첫 파일로 열었던 확인에 Yes를 보내도 두 파일의 설정과 문서 리비전이 바뀌지 않아야 한다. 두 번째 문서에서 새로 정확히 승인한 뒤 Ctrl+2를 적용해 한 번 Undo, 두 번째 Undo 무효, 두 원본 바이트 일치를 확인한다. 기존 확인 거절, 본문/세션/재시작, IME와 다른 story 보호는 제품 경로 변경 없이 유지한다.

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests window::window_body_style::tests::n013_native_user_style_digits_require_confirmation_and_preserve_scope -- --exact --test-threads=1
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests window::window_body_style::tests::n013_native_gallery_preview_is_read_only -- --exact --test-threads=1
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests window::window_body_style::tests::native_style_export_save_dialog_and_import_roundtrip -- --exact --test-threads=1
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --test n013_style_gallery_preview -- --test-threads=1
```

후속 탭 경합은 HWPX 시료 한 건이며 기존 표적 안의 양형식 대조를 남겼다. Cargo/링크/Win32 실행은 공유 슬롯 조율에 따라 수행하지 않았다.
