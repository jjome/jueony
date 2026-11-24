# NR-16 R12 문서 승인 및 적용

기준은 `62f0c52af28fbc4e73b4b080a58c8b64e01e0910`, 검증한 구현은 `c41c65913274646e9b0dfaba0ca35d4ae55b2b2c`다. 지정 worktree `C:/Users/jjome/.codex/worktrees/ecc9/jueony`의 `codex/jueony-parallel-01-tabs`에서 검증했다.

ModelSession의 문서 승인 모듈이 현재 문서 버전과 선택 확인, 적용 대상 확정, 승인 ID 확인과 소비를 맡는다. 적용은 기존 Preview 경로를 통해 현재 선택과 문서 버전을 재검사하고 동일 형식 사본 사전 검사를 거친다. Window는 네이티브 대화상자, 포커스 복구, 적용 메시지 게시, 파일 대화상자와 TSF 조합 상태 전달, 적용 뒤 TSF 및 화면 갱신을 담당한다.

## 검증

Windows GNU Rust 1.93.1 및 준비 엔진 `51a97fdb577378f1`의 기존 캐시를 사용했다. 일반 최적화 릴리스와 격리 Win32 테스트 바이너리 빌드가 종료 코드 0이었다.

```powershell
cargo build --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests --no-run
```

별도 비활성 데스크톱과 합성 프로필에서 11개 필터를 각각 `--nocapture --test-threads=1`로 실행해 모두 통과했다. 데스크톱 또는 루프백이 필요한 필터에는 `--ignored`를 적용했다.

| 필터 | 확인한 동작 |
| --- | --- |
| `native_agent_review_queue_integration` | 실제 HWP·HWPX 네이티브 비교 창의 7개 시나리오씩 총 14개. Esc와 창 닫기, 긴 비교, 문서 변경 후 도착한 승인, 파일 대화상자 상태에서 적용 차단과 차단 안내, 틀린 ID와 재전달, 승인 적용과 한 단계 Undo, 적용 전 부모 창 닫기. 비교 텍스트와 이전 포커스 복귀 확인. |
| `checked_approval_preserves_workspace_and_undo_on_copy_failure_in_both_formats` | 두 형식에서 사본 사전 검사에 실패를 주입해 원문·업무·Undo 보존 확인. |
| `native_openai_rewrite_wire_integration`, `native_claude_rewrite_winhttp_integration`, `native_gemini_rewrite_winhttp_integration`, `native_hyperclova_rewrite_winhttp_integration` | 네 공급자의 합성 Windows 루프백과 승인 흐름. |
| `native_model_agent_menu_integration`, `native_structured_errors_preserve_document_and_approved_chat`, `native_document_tabs_isolate_document_state` | 이전 업무 응답 및 구조화 오류 처리, 기존 탭 격리. |
| `native_institution_policy_guards_model_menu_dispatch`, `native_folderless_reference_dispatch` | N045 허용·거절·미설정과 임시 자료 전송 승인 범위. |

실 디스크 장애, 한글 조합 입력 중 승인, 실제 계정·외부 서비스 및 전체 Cargo 스위트는 미실행이다. 공급자 전송과 자격증명, 자료 승인 UI의 추가 분리는 이번 승인 적용 이관 범위 밖이다.

| `build/rhwp-wrap` 로그 | SHA-256 |
| --- | --- |
| `r12-approval-release.log` | `949eb8945f17f3fe06475ce8a14fa721ef3f76ca52019a9fedb394f524569e98` |
| `r12-approval-featured.log` | `61ade56e8becff61a0671cf16ff004d855c6ee0df55fdd468221992f852ca4a7` |
| `r12-approval-win32-status.log` | `437d2843d3fa3aa950d242a8c103dd608036b8b402ef86bc2a9f70f08a2a9942` |
| `r12-approval-review.log` | `a6f062ad5a8ad6131cc5fb57a36e57c06995246e83392e661c820c1746d3d54e` |
