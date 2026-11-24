# NR-16 R12 참고 자료 승인 경계

고정 기준은 `780f029d8cea3a0f189ccf80a31fb9a2ede19f64`, 구현은 `55f9fe7c563dc6671c12ecb67341eb7e82d9b06a`다. 지정 worktree `C:/Users/jjome/.codex/worktrees/ecc9/jueony`의 `codex/jueony-parallel-01-tabs`에서 검증했다.

참고 자료 승인 모듈은 업무 폴더 자료와 임시 HWP·HWPX·TXT·MD 자료의 검토 캡처, 취소 결과 처리, 모달 뒤 업무 상태·연결 원본 해시 확인 및 모델에 전달할 데이터 생성을 맡는다. Windows 호출부에서 기존 검토창을 콜백으로 제공한다. 임시 자료의 업무 리비전 확인은 검토 전후에 계속 수행한다. 전송 승인, N045 정책, 키 처리, 자료 승인, 채팅 검증, 워커 시작의 기존 순서를 유지했다. PDF·Word·Excel은 기존 형식별 검토·소비 포트를 사용한다.

## Windows 검증

Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`의 로컬 캐시를 사용했다.

```powershell
cargo build --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests --no-run
```

두 빌드 모두 종료 코드 0이었다. 같은 테스트 바이너리에서 필터별 임시 프로필과 비활성 데스크톱을 사용했고 14개 필터가 모두 통과했다. 모든 필터는 `--nocapture --test-threads=1`로 실행했고 기본 제외 Win32·루프백 필터에는 `--ignored`를 추가했다.

| 필터 | 검증 범위 |
| --- | --- |
| `native_openai_rewrite_wire_integration`, `native_claude_rewrite_winhttp_integration`, `native_gemini_rewrite_winhttp_integration`, `native_hyperclova_rewrite_winhttp_integration` | 네 공급자 합성 WinHTTP 전송·취소 및 승인 경로 |
| `native_folderless_reference_dispatch` | 실제 모달에서 HWP·HWPX·TXT·MD 자료 중 선택 인용만 전송. 자료 교체·업무 또는 채팅 변경·검토 취소 때 워커 없음. 검토 중 Ctrl+Tab을 보냈을 때 현재 탭 유지. 자료 교체 시나리오를 제외한 원본 바이트 동일 |
| `approved_workspace_source_is_rechecked_for_external_changes` | 연결 자료에 승인 콜백으로 파일 교체 또는 업무 상태 변경을 주입했을 때 승인 거절. 정상 승인 및 취소도 확인 |
| `native_institution_policy_guards_model_menu_dispatch` | 합성 N045 허용·거절·미설정. 거절 때 워커 미시작 및 열린 원본 보존 |
| `native_word_reference_dispatch`, `native_excel_reference_dispatch` | 기존 형식별 자료 선택·검토·전송 |
| `native_model_agent_menu_integration`, `native_agent_review_queue_integration`, `native_structured_errors_preserve_document_and_approved_chat`, `checked_approval_preserves_workspace_and_undo_on_copy_failure_in_both_formats`, `native_document_tabs_isolate_document_state` | 업무 변경과 오래된 승인, Windows 본문 승인과 양형식 Undo·사본 보호, 구조화 오류, 탭 격리 |

실제 계정·키·기관 정책·외부 네트워크, 물리 IME, PDF 모달과 전체 Cargo 스위트는 이번 실행 범위에서 제외했다.

| `build/rhwp-wrap` 로그 | SHA-256 |
| --- | --- |
| `r12-transfer-final-release.log` | `08fed3039660b661a01bfa6452624eb49eec9f3b2922d03acdf74779de9f7d54` |
| `r12-transfer-final-featured.log` | `6652ad4a456b31d7f1dccc75e2ad788adc7c15fcf8a80e0182cfac985435750c` |
| `r12-transfer-final-win32-status.log` | `296bad0696a5d58f31eb169abc4333bd1e60c7d0353292803e309c35d38eea53` |
| `r12-transfer-final-folderless.log` | `fd40235ad69d4992546479ea0e7b4b5b941baf2dfc92cfc23b4694ca22a6a750` |
