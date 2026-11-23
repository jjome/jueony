# NR-17 파일 포트 통합 후보

2026-11-24 · Windows x64 GNU · 작업 08

- 기준 커밋 `0d3a8d4a7ad1994925a66c06b0670c08adeec841`
- 저장·복구 원본 커밋 `c947973e2f0c367fa28555543d6c88e57781de50`
- 로컬 후보 브랜치 `codex/jueony-parallel-08-storage-integration`
- 엔진 기준 `1a76570e833917d15817415a53c09ad61ab3203f`, 준비 소스 ID `1bf746d86ab660f6`

고정 기준에 저장·복구 커밋 일곱 개를 순서대로 적용했다. 계약과 어댑터는 충돌 없이 병합됐다. 기준에서 통합 후보까지 `window.rs`와 공용 UI의 차이는 없다.

`EncodeDocumentError::ContentLoss`는 어댑터에서 `DocumentError::ContentLoss`로 매핑된다. 인코딩과 복구본 캡처에서 이 타입을 그대로 반환하고, 저장 포트는 `FileError::Document`에 담아 전달한다. `SerializationFailed`는 `EngineFailure`를 유지한다. 공용 창은 기존 `FileError::Document(_)` 분기를 사용한다.

중첩 표 검사는 구조 지문을 대조하면서 새 파일 포트 `view_source`가 원본과 저장한 사본의 정규 경로 및 실제 디스크 SHA-256을 반환하는지 확인한다. 복구 직후의 미연결 문서는 `NoFileBinding`을 반환한다. 변환을 거절한 뒤 원본 경로·해시와 기존 대상 해시가 유지되는지도 확인한다.

## 결과

통합 후보의 `rhwp-wrap`, 앱 라이브러리 및 Win32 테스트 실행 파일을 Windows GNU의 캐시된 외부 의존성에 링크해 다시 빌드했다. `jueony-doc` 테스트 소스는 타입 검사를 통과했다. 통합 테스트 9개가 통과했다. 비표시 Win32 데스크톱에서 HWP·HWPX의 타이머 게시, 잠금 실패, 외부 변경 거절, 작성 자식 강제 종료, 시작 모달 복원이 통과했다. 같은 방식으로 실행한 문서·업무별 창 상태 복원 검사도 통과했다.

`build/nr-17/integration` 아래의 `native_file_flow.log`, `native_recovery_flow.log`, `native_conversion_loss.log`, `native_multipage_storage.log`, `isolated-recovery.log`, `isolated-file-port.log`에 결과가 있다. 중첩 표 지문은 `3286a72ab5a64a52be064c443adbdb77b5775e156d1ffa22a4a68512a453aa0b`다. 별도의 오프라인 Cargo 실행은 외부 의존성 `write-fonts` 컴파일 중 중단했으며 전체 Cargo 경로는 미검증이다.

## 재현

준비된 Windows GNU 도구와 고정 엔진을 설정하고, `TEMP`와 `TMP`를 이 worktree 안의 테스트 프로필 경로로 지정한다. 격리 창 검사에는 비표시 데스크톱을 만들 수 있는 Windows 창 스테이션 권한이 필요하다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr-17/target --test native_file_flow --test native_recovery_flow --test native_conversion_loss --test native_multipage_storage
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr-17/target --bin jueony-editor-native -- window::recovery_process_test::forced_editor_exit_restores_both_native_formats --exact --ignored --nocapture
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr-17/target --features native-isolated-desktop-tests --bin jueony-editor-native -- window::window_tabs_test::native_document_view_restores_only_for_the_bound_file_and_workspace --exact --nocapture
```
