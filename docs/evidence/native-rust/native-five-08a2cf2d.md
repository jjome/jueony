# 08a2cf2d 후속 네이티브 기능 통합

| 기능 | 원본 | 통합 |
| --- | --- | --- |
| G132 중첩 표 병합·분할 | `6ed0666a` | `e98679e9` |
| G058 HWPX 본문 줄 번호 | `5645f054` | `d29d8f32` |
| G065 승인된 편집의 동일 형식 사본 검사 | `ea3f2644` | `83886a79` |
| G112 최근 글꼴 | `d2d304cd` | `25b5c058` |
| G089 업무 기본 초안 | `e746efd8` | `f621438c` |

기존 각주 삽입 1565와 메뉴·파일·탭·업무 세션을 유지했다. HWPX 줄 번호에는 1566을 배정하고 두 명령의 실제 메뉴 내 유일성과 디스패치를 회귀 시험에 포함했다. 개별 기능 문서는 원본 커밋의 근거를 함께 보존한다.

캐시 기반 Win32 실행 파일은 `build/rhwp-wrap/five-08a2/editor.exe`다. `native-isolated-desktop-tests` 및 `model-loopback-tests`와 분리된 시험 프로필을 사용한다. 표적 로그는 `win32.log`, 전체 기본 Cargo 릴리스 단일 스레드 로그는 `cargo.log`다.

같은 통합 실행 파일에서 **14건 통과**. 중첩 셀 단어 삭제와 병합·분할, 기관 정책과 같은 형식 사전 검사·Agent 검토, 채팅 전환·임시 Word 자료와 기본 초안, 최근 글꼴과 다음 스타일, HWPX 줄 번호, 메뉴 ID와 기존 파일·탭 세션을 확인했다. 실행한 Win32 필터는 다음과 같다.

```powershell
$d = 'build/rhwp-wrap/five-08a2'
$env:LOCALAPPDATA = (New-Item -ItemType Directory -Force "$d/profile").FullName
& "$d/editor.exe" --include-ignored --test-threads=1 --nocapture nested_horizontal_span_menus_round_trip_both_formats native_word_delete_preserves_exact_body_and_cell_boundaries native_line_number_menu_cancels_rejects_and_saves_to_hwpx checked_approval_preserves_workspace_and_undo_on_copy_failure_in_both_formats native_institution_policy_guards_model_menu_dispatch native_agent_review_queue_integration native_model_agent_menu_integration native_word_reference_dispatch native_basic_drafts_review_save_and_reopen_hwpx font_menu_recent_fonts_round_trip_through_win32 native_next_paragraph_style_enter_and_history_roundtrip native_current_file_session_preserves_failed_saves_and_rebinds_both_formats native_document_tabs_isolate_document_state win32_menu_ids_match_only_genuine_menu_commands
```

일반 Windows GNU 릴리스 바이너리 빌드와 오프라인 Cargo 기본 전체 시험이 모두 종료 코드 0을 반환했다. 전체 시험은 합성 ACL을 검증할 수 있는 Windows 환경에서 별도 프로필 및 임시 파일 경로를 사용했다. 본체 165건, 라이브러리·CLI·통합·문서 시험이 통과했다. 자체적으로 무시되는 시험 전체, 실제 계정 또는 기관 환경, 독립 한컴 한글 비교는 실행하지 않았다.

```powershell
$target = 'build/rhwp-wrap/native-six/cargo-target'
cargo build --bins --release --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir $target
cargo test --release --locked --offline --jobs 3 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir $target -- --test-threads=1
```

빌드 로그는 `build/rhwp-wrap/five-08a2/release.log`다.
