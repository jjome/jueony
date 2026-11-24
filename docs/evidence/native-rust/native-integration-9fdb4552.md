# 네이티브 채팅 너비·각주 선택·복구 승인 통합

고정 기준은 `3fe2845982e7ccdb8cb68a1bb2346d7007aa534f`, 검증 제품은 `9fdb455240813b4f10572b8634430f6487618c64`다. 채팅 너비 `c78a143a`, 각주 선택 복원 `393a8089`, 복구 렌더 승인 회귀 `d232023c`를 합쳤다. 병합 후 컴파일에서 채팅 패널과 문단 스타일 이름 변경이 메뉴 ID 1582를 함께 사용함을 확인했다. 문단 스타일 1582, 표 기본 여백 1583, 머리말·꼬리말 가운데 정렬 1584·1585를 유지하고 채팅 패널을 1586으로 옮겼다.

## 재현

Windows GNU Rust 1.93.1, 준비 엔진 `51a97fdb577378f1`, 기존 오프라인 캐시를 사용했다.

```powershell
cargo build --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target
cargo test --release --all-targets --no-fail-fast --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target -- --test-threads=1
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests --no-run
```

위 기능 플래그의 테스트 바이너리에 각 필터와 `--nocapture --test-threads=1`을 전달했다. 기본 제외 Win32·루프백 테스트에는 `--ignored`를 적용했다. 필터마다 프로필을 분리한 비활성 데스크톱을 사용했다.

일반 릴리스와 기능 플래그 테스트 바이너리 빌드는 종료 코드 0이었다. 앱 바이너리의 격리 필터 24개에서 33건이 통과했다. 최초 실행에서 앱 바이너리로 지정한 각주 저장소 필터는 0건이어서 제외하고 다시 실행했다. 해당 각주 저장소 검사는 아래 전체 Cargo의 라이브러리 타깃에서 통과했다.

전체 오프라인 Cargo는 종료 코드 0이었다. 상위 타깃 54개에서 407건 통과, 실패 0건, 기본 제외 27건이었다. 자식 프로세스가 출력한 결과는 상위 집계에 중복 합산하지 않았다. 질문 검색 코퍼스와 독립 변형 검사도 통과했다.

| 필터 | 검증 범위 |
| --- | --- |
| `native_chat_pane_width_keyboard_mouse_and_restart`, `native_response_history_requires_separate_save_confirmation`, `native_agent_receipt_history_and_save` | 채팅 패널 드래그·복원·탭과 포커스, 기존 기록·저장 확인 모달, 승인 기록 |
| `window_footnote_test`, `footnote_view_rejects_other_scope_revision_and_composite_notes_in_both_formats` | HWP·HWPX 각주·미주 캐럿과 탭, 선택 재실행 및 업무·파일·버전 경계 |
| `g068_`, `checked_approval_preserves_workspace_and_undo_on_copy_failure_in_both_formats` | 두 형식의 이전 복구 바이트를 새 편집의 증거로 거절. 원본·복구본·선택·Undo 보호 |
| `startup_view_modes_preserve_open_tabs_and_restart_after_backup`, `native_document_tabs_isolate_document_state`, TSF 컨텍스트·기하 필터 | 문서 탭별 보기와 재실행, TSF 좌표 격리 |
| `native_table_default_padding_reflows_only_inheriting_cells`, `window_inherited_story_test`, `win32_menu_ids_match` | 표 기본 여백, 상속 머리말·꼬리말, 신규 명령 ID |
| `native_folderless_reference_dispatch`, `native_question_reference_dispatch`, `native_institution_policy_guards_model_menu_dispatch` | R12 참고 자료 승인, 질문 검색, N045의 합성 허용·거부·미설정 |
| 네 공급자 합성 WinHTTP, `native_model_agent_menu_integration`, `native_agent_review_queue_integration`, 구조화 오류·미저장 스냅샷 검사 | 요청 취소와 오래된 응답, 승인 적용·Undo와 원본 보호 |

G068은 앱 도메인과 Preview의 재검사이며, Win32 패널에서 디스크 사본을 교체하는 시나리오를 별도로 실행하지 않았다. 물리 IME·스크린리더, 실제 기관 및 외부 모델 계정은 사용하지 않았다.

| `build/rhwp-wrap` 로그 | SHA-256 |
| --- | --- |
| `integration-1929-release.log` | `77f53126e56f2ef576611679284683b2683e7f5568cd27bf50f388aa50d5ef74` |
| `integration-1929-final-featured.log` | `054df4fd7de376daefe3c929ab496acd214640e2c3bb016ae2e0d96db48ef4dd` |
| `integration-1929-verified-win32-status.log` | `9bdeba13b7169ca7e95c048af71611b5496aa987af8bc952571cab112265ae55` |
| `integration-1929-verified-recovery-approval.log` | `1c870b3eb96d7bb34ad13a1acfcb6b78f516b645ece876fd147fceb4fdd2ccc4` |
| `integration-1929-cargo-all.log` | `4a4395e99df0b4cfd6df26857fb53f847be94eb16b13d51434dae6e691c58e52` |
