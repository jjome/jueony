# NR-13 · G062와 A041 통합 검증

기준은 `725395e14d0e083b0660f5aed023305e5c3c6ef2`이고 원래 G062 후보는 `356a5b76d3fcbc1b1ea6d8de4cdd41ec12cebb00`이다. `host.rs`에서 A041의 대상 조회·적용과 G062의 서식 호환 검사를 모두 유지했다. 앱 `lib.rs`에서는 `PageHideFlags`, `PageHidePreview`와 `BodyPageWeightCopyPreview`를 모두 공개한다. 래퍼의 A041과 G062 포트도 유지했다. 명령의 지원 범위를 변경하거나 메뉴를 추가하지 않았다.

Windows Rust GNU 1.93.1과 llvm-mingw에서 현재 래퍼·앱 소스를 직접 `rustc`로 컴파일하고 읽기 전용 오프라인 의존성 캐시를 링크했다. 준비 엔진 `51a97fdb577378f1`의 패치 254개 이름·개수·SHA-256을 대조했다. 산출물과 합성 프로필, 실행 로그는 `build/g062-a041`에 뒀다.

```powershell
cargo build --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --bin jueony-doc
cargo test --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test native_body_page_text_copy --test native_page_hide -- --test-threads=1
cargo test --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path engine/rhwp-wrap/Cargo.toml --lib page_hide_flags_reopen_update_and_rollback
```

위 Cargo 명령은 재현용이다. A041 검증 대상은 기존 HWPX 쪽 감추기 포트다. G062는 기존 동일 문서의 보통·굵게 복사 포트다. 전체 Cargo 회귀와 Win32 실메뉴 재시험은 이번 통합 범위에서 실행하지 않았다.

통합 소스에서 일반 GUI `jueony-editor-native.exe`와 CLI `jueony-doc.exe`를 링크했다. 앱 `native_body_page_text_copy.exe`의 G060/G061/G062 3건(11.38초), 앱 `native_page_hide.exe`의 A041 1건(4.13초), 래퍼 `wrapper-tests.exe page_hide_flags_reopen_update_and_rollback` 1건(4.84초)이 모두 통과했다. 로그는 `native_body_page_text_copy.log`, `native_page_hide.log`, `wrapper-page-hide.log`, `gui-build.log`, `cli-build.log`다.
