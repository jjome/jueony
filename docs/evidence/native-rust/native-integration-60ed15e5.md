# 네이티브 승인·책갈피·본문 삭제 통합

검증 대상은 `60ed15e5d6a45adebdd35d55182e509575cd0951`이다. `1d894db1` 기준에 문서 승인·적용 모듈 `dedbf568`, 현재 탭 기준 점 책갈피 `53b466a7`, 승인 본문 삭제 Win32 검사 `7d7e8e9e`를 병합했다. 네 커밋이 모두 검증 대상의 조상임을 Git으로 확인했다.

Windows GNU Rust 1.93.1, 준비 엔진 `51a97fdb577378f1`, 지정 worktree의 기존 오프라인 캐시를 사용했다. 모든 Cargo 실행은 `apps/editor-native/Cargo.toml`, `x86_64-pc-windows-gnu`, `build/rhwp-wrap/target`, 잠금 파일과 최대 2개 작업을 사용했다.

```powershell
cargo build --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target
cargo test --release --all-targets --no-fail-fast --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target -- --test-threads=1
cargo test --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests --no-run --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target
```

일반 릴리스와 기능 플래그를 사용한 테스트 바이너리 빌드는 종료 코드 0이었다. 표적 검사도 모두 통과했다. 위 기능 플래그로 빌드한 동일한 `src/main.rs` 테스트 바이너리를 비활성 Win32 데스크톱과 필터별 임시 프로필에서 실행했다. 15개 필터에 `--nocapture --test-threads=1`을 전달했다. 기본 제외 Win32·루프백 필터에는 `--ignored`를 추가했다.

| 필터 | 검증 범위 |
| --- | --- |
| `native_agent_review_queue_integration`, `native_openai_body_range_deletion` | 실제 HWP·HWPX 모달에서 승인·취소, 오래된 승인, 열린 대화상자로 인한 차단, 승인한 변경·삭제와 한 단계 Undo, 원본 바이트 보존 |
| `native_point_bookmark`, `native_document_tabs_isolate_document_state` | HWP·HWPX의 책갈피 추가·이름 변경·삭제, 동일 문서 버전의 다른 탭에서 오래된 편집 대상 거절 및 탭 격리 |
| `agent_review::tests`, `preview::tests::stale_disk_approval`, `checked_approval_preserves_workspace_and_undo_on_copy_failure_in_both_formats` | 사본 검사 전 및 검사 중 원본 변경, 사본 검사 실패와 문서·선택·캐럿·기존 Undo 보존 |
| `native_folderless_reference_dispatch`, `native_institution_policy_guards_model_menu_dispatch` | 임시 자료 승인 범위, 합성 N045 허용·거절·미설정 |
| 공급자별 네 필터, `native_model_agent_menu_integration`, `native_structured_errors_preserve_document_and_approved_chat` | OpenAI·Claude·Gemini·HyperCLOVA X 로컬 루프백, 오래된 업무 응답, 구조화 오류 뒤 문서와 승인된 채팅 보존 |

외부 Windows ACL, 물리 IME 입력, 실제 기관 정책·계정과 외부 네트워크는 검증 범위에서 제외했다.

오프라인 전체 Cargo 실행도 종료 코드 0이었다. 상위 Cargo 타깃 50개에서 392건이 통과했고 27건이 기본 제외 상태였다. 자식 프로세스가 출력한 결과는 상위 테스트 집계에 중복 합산하지 않았다.

| `build/rhwp-wrap` 로그 | SHA-256 |
| --- | --- |
| `integration-1709-release.log` | `0394aa0ce1660820ac6ae5faddbda95649cdbe8aa04d111346a6631e526e270b` |
| `integration-1709-featured.log` | `b908165a23e0aeeb52fc05903cce1d584eb5f2f2af5b00eef3551f12489d8041` |
| `integration-1709-win32-status.log` | `42952996badb95b9ac015bee8953652fb46715c9cae89c824b3ac4689fb93d39` |
| `integration-1709-cargo-all.log` | `a982609985c7df1b5a81227c14df481fa049499cd54e10d9bda4741cdad71245` |
