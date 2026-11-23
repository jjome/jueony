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

## 81d2abc5 중첩 셀·인쇄 통합

고정 main `81d2abc5fa886362090fc178f4889d2f0aaf2c29`를 이전 후보 `9fa73aabecb042fbcd05dc654e20f3d3e91982cf`에 병합했다. 병합 커밋은 `66346a41ec92829e5d036b2d7c931d3b21aea6c7`이다. 겹친 어댑터는 자동 병합됐고, `ContentLoss` 매핑과 새 중첩 셀 해석 포트를 함께 유지한다. 이 기준에 대한 공유 Window 소스의 후보 변경은 없다.

중첩 AUTO 시료에서 변환 거절 전후와 HWPX 복구 후 동일한 중첩 셀 경로의 페이지와 선택 사각형을 대조한다. 원본 바인딩 및 SHA-256과 기존 대상 SHA-256 검사도 함께 실행한다. 로그 경로는 `build/nr-17/integration-81d2`다.

현재 `rhwp-wrap`, 앱 라이브러리 및 Win32 테스트를 Windows GNU 캐시 의존성에 링크해서 다시 빌드했다. 파일·복구·변환 9개와 별도 Win32·인쇄 표적 5개가 통과했다. `isolated-recovery.log`는 양형식 강제 종료 복구를 기록한다. `isolated-f5.log`는 두 형식의 중첩 셀 캐럿과 F5 블록 재열기를 기록한다. `isolated-print-dialog.log`, `print-order.log`, `print-memory.log`는 인쇄 옵션 선택·취소, 승인 범위 내 홀짝·역순, 스풀 없이 메모리 DC에서 페이지 순서가 유지되는 것을 기록한다.

후보 `89a94b44915ed3dc4b267f38845ae14e805425dd`의 기본 기능 전체 오프라인 Cargo 실행이 종료 코드 0으로 끝났다. 상위 테스트 스위트 25개를 집계해 269개 통과, 0개 실패, 17개 기본 제외를 확인했다. 강제 종료와 F5는 위의 별도 격리 실행으로 확인했다. `build/nr-17/integration-81d2/cargo-offline.log` SHA-256은 `42884acb0b7d35a2b0f64518ce826f1ad96a968c1aa05d79857e9c520d4199a7`이다.

```powershell
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr-17/target
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr-17/target --features native-isolated-desktop-tests --bin jueony-editor-native -- window::window_tabs_test::native_nested_caret_and_f5_block_restore_in_both_formats --exact --nocapture
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr-17/target --features native-isolated-desktop-tests --bin jueony-editor-native -- print_dialog::tests::page_order_dialog_accepts_radio_checkbox_and_cancel_clicks --exact --nocapture
```

## f71f6bae 셀 찾기와 복원 사본 통합

고정 main `f71f6bae3e2a8f7ab5c6d71443886e1aa2f509c1`을 병합한 커밋은 `7532c0301542b2c5383cdf6e4379a3a20f2dc8e5`이다. 어댑터와 계약이 자동 병합됐다. 이 기준에 대한 공유 Window 파일의 후보 변경은 없다.

중첩 AUTO 시료에서 `ContentLoss` 전후와 HWPX 복구 뒤 검색 결과의 중첩 주소·문자 범위와 셀 보기 사각형이 일치했다. 거절 뒤 기존 경로에서 일반 저장을 확인하고, 새 HWPX 사본에 바인딩한 다음 이전 경로의 바이트와 새 사본의 디스크 지문을 비교했다.

고정 엔진을 사용한 오프라인 Cargo 라이브러리 및 파일 경로 표적 실행에서 116개 통과, 0개 실패, 2개 기본 제외였다. 별도 비표시 데스크톱에서 셀 찾기, 중첩 캐럿·F5, 양형식 강제 종료 회귀가 통과했다. 강제 종료 회귀는 복원 자식에서 원본 바인딩이 없는 상태를 확인하고 새 이름으로 저장한 뒤, 부모에서 이전 경로의 외부 변경 바이트와 새 사본의 편집 내용을 확인한다. 로그는 `build/nr-17/integration-f71`의 `cargo-targeted.log`, `isolated-cell-find.log`, `isolated-f5.log`, `isolated-recovery-save.log`다.

```powershell
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr-17/target --lib --test native_file_flow --test native_recovery_flow --test native_conversion_loss --test native_multipage_storage
```

## af6a8b3a · 작업 01의 파일 소유 교차 검증

고정 main `af6a8b3a7a0f8346cbd13d6dd5d390bb0485a93b`가 포함된 작업 01 병합 `71ea27431ea0e8f93c834eba0d789f043ad20195`에서 `codex/jueony-parallel-08-storage-af6-check`를 만들었다. `ea16d34..af6a8b3a`의 OpenAI/PDF 변경과 `ea16d34..580915e7`의 파일 후보 변경 경로 교집합은 0개다.

HWP와 HWPX 모두 직접 연 파일을 다른 경로로 옮긴 뒤 기존 경로에 동일 바이트의 새 파일을 넣었다. 기존 편집 세션의 경로 지문 조회와 일반 저장은 `ExternalChange`로 실패했다. 직접 다시 연 세션은 새 파일을 읽었고 기존 편집의 새 사본 저장 후에는 편집 내용이 재열렸다. 기존 대상에 대한 저장은 `TargetExists`였다. 기존 경로 파일, 이동한 이전 파일, 기존 대상의 바이트가 모두 유지됐다.

오프라인 Cargo 표적은 130개 통과, 0개 실패, 5개 기본 제외였다. 비표시 Win32 창에서 문서·업무별 직접 경로 재열기와 양형식 강제 종료 후 이전 경로 보존 및 새 복원 사본 재열기가 통과했다. 로그는 `build/nr-17/integration-af6`의 `cargo-targeted.log`, `isolated-direct-path.log`, `isolated-recovery-save.log`다.

```powershell
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr-17/target --lib --bin jueony-doc --test native_file_flow --test native_recovery_flow --test native_conversion_loss --test native_multipage_storage
```

### 손실 거절 안내

공용 Window의 파일 오류 매핑에 `FileError::Document(DocumentError::ContentLoss)`를 추가했다. 저장 중단의 이유를 알리고, 형식 변환을 시도했다면 현재 문서 형식과 새 이름으로 재시도하도록 안내한다. 실제 변환 실패를 `Preview`에서 받아 안내를 대조했다. 안내에 따라 HWPX 사본을 저장한 뒤 중첩 셀 텍스트를 다시 읽었고, 원본 바이트와 거절된 대상의 부재를 확인했다. 로그는 `build/nr-17/integration-af6/loss-notice-retry.log`에 있다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr-17/target --features native-isolated-desktop-tests --bin jueony-editor-native -- window::recovery_process_test::loss_notice_explains_the_rejection_and_same_format_save_as_works --exact
```

## 1248b38f Win32 손실 안내 후보

고정 기준은 `1248b38f8159bce950c0f741eded51e910bf960c`이고 파일 보호 병합 `c3b4fa7f39ba653676c17eed17572d5159daa9f0`를 포함한다. 이 기준에 안내 후보 `878cb189`만 반영했다. 오프라인 파일 보호 표적 9개가 통과했다. HWP·HWPX 원본과 기존 대상 보호, 중첩 표 사본·복구, 손실 변환 차단을 포함한다. 비표시 Win32에서 양형식 강제 종료 후 실제 시작 복구 모달, 새 이름 저장과 재열기도 통과했다. 로그 디렉터리는 `build/nr-17/integration-1248`이다.

손실 안내 회귀는 실제 HWP 변환에서 발생한 `FileError::Document(DocumentError::ContentLoss)`를 Win32 메시지 상자에 전달한다. 비표시 데스크톱의 테스트 UI 스레드에서 메시지 상자의 문자열을 읽고 닫은 뒤 기존 HWPX 형식으로 새 사본을 저장했다. 거절된 HWP는 생성되지 않았고, 기존 대상에 대한 별도 시도는 `TargetExists`를 반환했다. 기존 대상과 원본 바이트가 유지됐고, 사본에서 중첩 셀 텍스트를 확인했다. `isolated-loss-dialog-final.log`가 안내와 재시도 결과를, `cargo-file-protection.log`가 표적 9개 결과를 기록한다.

NR-17의 후속 검증은 여러 겹침 개체의 페이지 간 배치와 독립 한글 복합 코퍼스, 실제 권한 조합, Word·PDF의 HWPX 변환 사본을 포함한다.
