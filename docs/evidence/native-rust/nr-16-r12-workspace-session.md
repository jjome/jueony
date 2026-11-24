# NR-16 R12 업무·활성 채팅 Session

로컬 기준은 `0f7f45b512b254e3895abad343a2b91b3a0384d9`, 검증한 소스는 `77e1300a63835428926dc1321294b4f2604e6ce2`다. 브랜치 `codex/jueony-parallel-01-tabs`의 기존 worktree를 같은 경로에 복원해 작업했다.

`WorkspaceSession`이 업무 관리의 쓰기 가능한 저장소 열기, 기록 조회의 기존 저장소 열기, 활성 업무·채팅 조회, 모델 승인 전 스냅샷 캡처를 조정한다. Window는 기존 메뉴, 모달 전달 및 오류 표시를 담당한다. 업무 창의 명시적 변경은 기존 `WorkspaceStore`를 통해 저장한다. 모델 승인 시에는 기존 리비전 검사와 승인된 설정 확인을 그대로 사용한다.

## Windows 검증

Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`의 패치 254개를 사용했다. 잠금된 오프라인 기본 기능 `cargo build`와 격리 기능의 테스트 빌드가 모두 종료 코드 0이었다. 다음 구성의 테스트 실행 파일에서 별도 비활성 Win32 데스크톱과 임시 프로필로 필터를 한 개씩 실행했다.

```powershell
cargo build --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests --no-run
```

| 테스트 필터 | 결과 |
| --- | --- |
| `native_model_agent_menu_integration` | 실제 업무·채팅 전환 및 기록 모달 닫기, 업무별 기록 격리, 두 탭과 활성 문서·배율 보존. 승인 중 다른 업무로 바뀌면 오래된 리비전 안내를 표시하고 합성 요청을 시작하지 않았다. 다른 업무에 모델 설정을 남기지 않았다. |
| `modal_commands_restore_and_edit_exact_workspace_and_thread_ids` | 이름이 같은 업무 사이의 정확한 ID 전환과 저장·재열기 통과. |
| `native_document_view_restores_only_for_the_bound_file_and_workspace` | HWP·HWPX를 연 창의 업무·파일별 보기와 선택 복원 통과. |
| `native_document_tabs_isolate_document_state` | 양형식 탭 전환·닫기 취소·Undo·UIA/TSF·복구본 격리 통과. |
| `same_approved_chat_receives_both_strings` | 승인된 채팅에만 기록을 저장하고 오래된 스냅샷의 기록을 거절했다. |
| `native_agent_review_queue_integration` | 합성 승인·취소와 소유 창 닫기 회귀 통과. |

여섯 검사 모두 종료 코드 0이다. 비활성 데스크톱의 테스트 기동 시 `--nocapture --test-threads=1`을 사용했고 모델·업무 모달·Agent 검토 필터에는 `--ignored`를 추가했다. 실제 계정·키·외부망·물리 입력, 최적화 릴리스와 전체 Cargo 모음은 이번 변경에서 미실행이다. 모델 전송 자체와 Window의 모델 요청 생명주기는 R12 후속 범위다.

| `build/rhwp-wrap` 로그 | SHA-256 |
| --- | --- |
| `r12-workspace-default-build.log` | `b05d0a2fdb6ce9c1470bc27817c8a88bd415f85deee96a0042576dd7cbe436ef` |
| `r12-workspace-featured-build.log` | `793d9cf6a6f83a6c8f9a752eee7e49067f7fede9df0d02d2622c50d6acb49e6c` |
| `r12-workspace-win32-status.log` | `d101198988a341053367f72cc19ee238e1b35632ca718ce43643a8561106f56c` |
| `r12-workspace-model-workspace.log` | `7a851022b1a571c1f4ac6a063b9b13de1c240ebccd5e64875c5d677517f06f1f` |
