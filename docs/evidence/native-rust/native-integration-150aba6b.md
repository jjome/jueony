# 네이티브 PNG·미주·승인 원복·재실행 이력·책갈피 통합

기준은 `f0f2950c`, 검증 제품은 `150aba6ba38d38dfddad783938d89c58405681b8`다. PNG 화면·PDF `2d9c9026`, 미주 선택 `8bd9f0ab`, 후보 렌더 실패 원복 `38c2ad15`, 재실행 Undo `0a64b1ec`, OpenAI 책갈피 배포 `ab16400f`를 결합했다. 배포 책갈피 명령은 1599에 등록하고 이전 시험 ID 900은 디스패치에서 제거했다.

배포 메뉴는 일반 빌드의 AI 메뉴에 표시된다. 실행은 선택된 OpenAI `gpt-4.1-mini`, 지원하는 본문 캐럿, 전송 검토·정책 및 별도 편집 승인을 요구한다. 기존 시험 전용 문구는 제거됐다. Win32 합성 시험은 포트를 제공하는 테스트 빌드에서만 실행했다.

## 재현

Windows GNU Rust 1.93.1, 준비 엔진 `51a97fdb577378f1`과 로컬 오프라인 캐시를 사용했다.

```powershell
cargo build --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target
cargo test --release --all-targets --no-fail-fast --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target -- --test-threads=1
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests --no-run
```

격리 앱 테스트 바이너리에 비활성 데스크톱과 필터별 임시 프로필을 주고 `--nocapture --test-threads=1`로 실행했다. 기본 제외 검사는 `--ignored`를 추가했다. PNG 검사에서 `JUEONY_G055_VISUAL_OUTPUT`을 worktree의 새 아티팩트 디렉터리로 지정하고 생성된 양형식 PDF를 Windows PDF 래스터 필터에 전달했다. 기존 자료 PDF 검사는 해시가 검증된 Poppler 26.07.0 및 합성 PDF를 사용했다.

| 필터 | 범위 |
| --- | --- |
| `native_openai_bookmark_release_menu`, `native_institution_policy_guards_model_menu_dispatch`, `win32_menu_ids_match_only_genuine_menu_commands` | 양형식 배포 메뉴, 합성 `gpt-4.1-mini`, 다른 제공자·모델 차단, 전송·편집 승인과 N045, 같은 형식 사본·stale·Undo, 이전 시험 ID 없음 |
| `native_first_page_png_background_approval_repaints_and_reopens`, `native_png_windows_print_raster`, `native_background_png_picker_selects_and_cancels_on_private_desktop` | 실제 HWND 그리기, D2D DIP 표본, 양형식 PNG·PDF·Undo·두 번째 쪽 보존, 파일 선택·취소 |
| `endnote_view_win32_preserves_and_isolates_note_selection_after_restart`, `window_footnote_test` | 두 형식 미주·각주 선택의 독립 상태와 재실행, 캐럿·소유자 |
| `g067_agent_render_failure_keeps_dirty_view_and_both_history_stacks`, `g068_`, 사본 검사 | 합성 후보 렌더 실패를 Preview 검증 경계에 주입해 페이지·문서·선택·dirty·양방향 이력과 원본 복원 |
| `saved_history_restart_starts_empty_in_both_formats`, `forced_editor_exit_restores_both_native_formats` | 같은 프로세스의 이력, 새 프로세스의 빈 이력 및 강제 종료 후 복구 초안과 원본 |
| HTML 붙여넣기, 사각형 겹침, PNG·글상자·수식, 본문 승인·입력 단축키, 기존 자료 PDF·N045 | 최신 사용자 진입점 회귀 |

실제 GPU 고장을 유발하는 검사는 실행하지 않았다. 후보 페이지 오류는 동일 Windows 앱 테스트 바이너리의 Preview 경계에서 주입했다. 실제 한국어 IME·운영 계정·사용자 프로필·외부 공급자·기관망은 사용하지 않았다.

기본 릴리스 실행 파일의 SHA-256은 `d43b2b148556ac08fc1460e5492a5d9931aa6fa115480a79b9cb549c441fffa8`다. UTF-16 데이터에는 ‘OpenAI 점 책갈피 제안…’이 있었고 ‘OpenAI 점 책갈피 제안 (시험)’은 없었다. PNG 실험의 합성 PDF 8개는 단계별로 HWP·HWPX에서 같은 SHA-256이었고 각 형식의 원본·Undo PDF도 바이트가 일치했다.

| `build/rhwp-wrap` 로그 | SHA-256 |
| --- | --- |
| `integration-2149-release.log` | `5f33a0ebfaa528403ef072d1909e0ad99edd4550587883a10a7b5f564a2db5e9` |
| `integration-2149-featured.log` | `be6fdf64768ef4bffac3c724c7e536fa58463b13e8f9af8be995541047b2ecaa` |
| `integration-2149-release-menu-pe.log` | `f54136e8dcc6423bd8b48643690eaf45259ca24663f5bee0ed0a4be6075c30c6` |
| `integration-2149-png-pdf.log` | `e40e74a6b76a30a98d0e9321197e3b98efd87a1cc1764f25bac9832d4514994c` |
| `integration-2149-g055-pdf-sha256.txt` | `e596f3f5adf593786bdcbfa6676c308a7602beaba5a2dbfea7f34ecc9c51d0cd` |

## 실행 결과와 작업 트리 복구

최초 일반 릴리스의 종료 코드는 0이었다. 격리 실행에서 47개 필터의 62건이 통과했다. 기존 채팅 너비 재시작 검사는 두 번, 중첩 자식의 검사가 끝난 뒤 SetThreadDesktop 복귀가 HRESULT 0x800700AA (ERROR_BUSY)로 실패했다. 예약된 프로필과 동일한 보존 시험 바이너리를 새 비활성 데스크톱에서 단독으로 다시 실행해 통과했다. 두 검사를 합치면 48개 필터에서 63건이 통과했다. 최초 전체 Cargo는 worktree 제거 도중 tests/native_page_setup.rs를 읽지 못해 종료 코드 101이었다. 이 실행에서 전체 테스트 결과를 집계할 수 없다.

| 복구 전후 격리 로그 | SHA-256 |
| --- | --- |
| integration-2149-win32-status.log | 55524df1d4a901339824f910278bec509400cb07275d2d47431c23db93fe5bd6 |
| integration-2149-cargo-all.log | de0f8efb46035da6ea972d0f6a416c0c0583de65ec02baeb90e8b435b4440645 |
| integration-2149-pane-retry-pane.log | 24e3c92a93f66366bf678692f1ebbb6ea9368719789f32b1968b273e03056313 |
| integration-2209-pane-win32-status.log | 10c14dddbeeea6a67e8bbf8d84bb38da3908fac48f237128f81bd1ef2261315d |

## 독립 경로 재검증

기존 ecc9 첨부는 제거 중단 상태라 원위치 복원에 실패했다. 전용 관리 worktree jueony-01-recovery를 만들고 제품 SHA와 근거만 포함하는 codex/jueony-01-recovery를 체크아웃했다. 원래 로그와 PDF 검증 아티팩트는 새 worktree의 build/rhwp-wrap/recovery-evidence에 복사했다.

제품 SHA를 Git tar로 내보내 별도 소스 경로 integration-2209-source를 준비했다. tar의 Git 주석은 150aba6ba38d38dfddad783938d89c58405681b8, SHA-256은 8f5bf9e428a40f841ed56e50fa6314ae3befa022dc92c8db4140f27cf2b43538이다. 준비 엔진 51a97fdb577378f1의 패치 수 254개를 확인하고 엔진과 빌드 캐시를 별도 경로로 복사했다. 경로 변경으로 엔진 일부를 다시 컴파일했다.

위 명령의 일반 릴리스와 전체 오프라인 Cargo는 모두 종료 코드 0이었다. 상위 타깃 56개에서 421건 통과, 0건 실패, 28건 기본 제외였다. 자식 프로세스의 테스트 출력을 중복 합산하지 않았다. 기본 빌드 메뉴 검사도 통과했다.

| 새 worktree의 build/rhwp-wrap/recovery-evidence 로그 | SHA-256 |
| --- | --- |
| recovery-release.log | 653bf0250f08a812b831119e8fb14db7a2416a7066927fdfd78c2f21c88a1d43 |
| recovery-cargo-all.log | f64ca6d7a58f12bdc3e64c0708f352d5440d16a6cf445f09d51c9a64ba8626ea |
