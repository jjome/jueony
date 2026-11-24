# Windows 네이티브 일곱 기능 통합 검증

기준은 `8f354f30c5b24c2544df648c1194dc3464385d11`이고, 로컬 ref는 `refs/heads/codex/jueony-parallel-03-seven-way-8f354f30`이다.

| 기능 | 입력 | 통합 커밋 |
| --- | --- | --- |
| G121 날짜 채우기 승인 대상 | `6e16dda9` | `1f2c0ac5` |
| G053 현재 구역 쪽 테두리 | `e7d59497` | `5d9801e5` |
| G120 오래된 서식 적용 대상 | `f65e2f5b` | `063810e4` |
| G066 승인 사본과 원본 지문 | `b6d77912` | `5702b684` |
| G116 대표 글꼴 | `fe0d01c5` | `6216f3a9` |
| G009 참고 파일 드롭·붙여넣기 | `70c003e1` | `efd7ad0b` |
| N039 본문 선택 치환 기록·재생 | `895fdea9` | `18323e6a` |
| G067 게시 전 부분 쓰기 검증 | `9d9d7d5c` | `4a4f5f16` |

책갈피 찾기가 사용 중인 1567을 유지하고 쪽 테두리에 1572를 배정했다. 명령의 양방향 매핑과 전체 네이티브 명령 ID 고유성을 검사한다. 기존 ModelSession과 WorkspaceSession의 업무·채팅·문서 탭 경로를 유지했다. G066 후보의 참고 근거에 포함된 G067의 기존 편집기 저장소 게시 전 검사도 해당 저장소 파일에 한해 포함했다.

## 격리 Windows

Rust 1.93.1 Windows GNU, 로컬 LLVM-MinGW 및 준비 ID `51a97fdb577378f1`의 검증된 고정 엔진을 사용했다. 기준에서 엔진 패치 목록이 변하지 않았다. 직접 Windows 테스트 빌드에서 래퍼와 네이티브 앱을 다시 컴파일했고 검증된 의존성 캐시를 읽었다. 실행은 격리 데스크톱 및 전용 `LOCALAPPDATA`, `TEMP`, `TMP`를 사용했다. 아래 로그는 작업 트리의 `build/rhwp-wrap/seven-8f354`에 있다.

| 로그 | 실측 |
| --- | --- |
| `build.log`, `list.log` | `native-isolated-desktop-tests`, `model-loopback-tests` 기능의 Windows 테스트 실행 파일 생성. |
| `target.log` | 21개 통과. 날짜의 잘못된 시작값, 달 단위 넘침, 오래된 승인, 취소 및 이력 보존. 쪽 테두리와 대표 글꼴의 실제 메뉴, 원본 보존, HWP·HWPX 별도 저장 및 재열기. |
| `target.log` | 서식 모달의 편집기·버전·선택·탭·업무 대상 변경 거절. 대표 글꼴의 설정 변경·미등록 글꼴 거절 및 같은 선택에서 재시도. Agent 사본 검증 도중과 승인 뒤의 원본 변경, 잘린 사본 및 묶음 후속 실패에서 원본·선택·이력 보존. |
| `target.log` | 수식 P 검사기, F3 범위, 탭·파일 세션과 실패 저장, 기본 초안, N045 기관 정책 메뉴, 로컬 루프백 Model 메뉴·DOCX 참고·임시 참고 자료, 선택 치환 모달. |
| `macro.log` | 2개 통과. 기존 매크로 V1 양형식과 오래된 선택의 거절. N039 신규 양형식의 취소·승인·한 번 Undo·업무 기록·사본 재열기는 `target.log`의 `nr23_win32`에 포함된다. |
| `format.log` | 13개 통과. 날짜 성공과 F5·Undo·재열기, 글꼴·문단 스타일·번호·글머리표·탭 회귀. 스타일 가져오기에서 HWP→HWP, HWPX→HWPX와 두 교차 형식의 취소·거절·Undo/Redo·재열기. |
| `cross.log` | 5개 통과. 실제 Agent 승인 창의 포커스·활성 승인·대기열, 두 형식의 한 번 Undo, 줄 번호 메뉴, 두 형식의 표 수식 채우기. |
| `legacy-storage.log` | 15개 통과. Windows GNU `rustc --test --edition=2024`로 `storage.rs`를 단독 빌드했다. 짧거나 동길이로 손상된 임시 파일의 게시를 막고 원본 및 바인딩 기준을 보존하는지 검사했다. |
| `wrapper.log` | 2개 통과. 두 형식의 홀짝·첫 쪽 테두리 렌더링 및 재열기와 기존 쪽 배경 보존. |
| `clipboard.log` | Windows `CreateWindowStationW`에서 `0x80070005` 접근 거부. 전용 창 스테이션을 쓰는 OS 클립보드 경로는 클립보드 읽기에 도달하지 않았다. |
| `cargo.log` | 기본 기능 Windows 오프라인 Cargo의 최상위 테스트 실행 49개 합계는 통과 394, 실패 0, 무시 27이다. 별도 PDF UI는 대화형 환경과 픽스처가 필요해 기본 실행에서 무시됐다. |
| `release.log`, `cargo-exits.log` | 일반 Windows 릴리스 빌드 성공. `jueony-editor-native.exe`, `jueony-doc.exe`, `jueony-workspace.exe` 생성 확인. 전체 Cargo와 일반 빌드 종료 코드는 모두 0이다. |

서식 팝업 취소와 대표 글꼴 설정 저장 시 문서 리비전과 선택이 유지됐다. Agent의 원본 외부 변경은 실제 합성 파일을 덮어쓰는 Review·Preview 테스트로 재현했다. 사본 검증 중에는 테스트 콜백을 썼고, 승인 후에는 승인 토큰을 만든 직후 외부 저장을 했다.

임시 참고 파일의 실제 Win32 선택 창에 합성 `WM_DROPFILES`를 보냈고, 붙여넣기 버튼 경로에는 Win32 메모리로 만든 합성 HDROP을 넣었다. HWP·HWPX·TXT·MD에서 승인한 발췌만 루프백에 전달됐다. 취소, 원문 교체, 업무·채팅 전환, 여러 파일 및 미지원 형식을 검증했다. 물리 앱 사이 OS 클립보드와 마우스 드래그는 미검증이다. 실제 사용자 프로필·키, 실제 외부 서비스, 독립 한글 앱, N045 오프라인 배포 키트와 물리 장애는 이 검증에서 사용하지 않았다.

첫 전체 Cargo 빌드에서 PDF 참고 창 통합 테스트의 모듈 연결 누락이 발견됐다. 해당 테스트는 앱 소스 파일을 별도 크레이트에서 사용하므로, 새 붙여넣기 동작이 참조하는 기존 클립보드 모듈을 해당 테스트에도 연결했다(`82fc7da5`, 초기 오류는 `cargo-initial.log`).

## 재현

준비한 Windows GNU 도구 및 캐시로 테스트 실행 파일을 빌드한다(`build.ps1`). Cargo를 사용해 같은 기능의 바이너리를 재현하려면 `cargo test --release --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native --no-run`으로 빌드한 뒤 Cargo가 출력한 실행 파일 경로를 `$bin`에 넣는다. 각 그룹은 격리 프로필에서 `--include-ignored --test-threads=1 --nocapture`로 실행한다.

```powershell
$bin = 'build/rhwp-wrap/seven-8f354/editor.exe'
& $bin date_fill_rejections page_border_policy_menu stale_targets source_changed_during stale_disk_approval checked_approval_preserves batch_rolls_back representative_fonts native_dropped_reference_dispatch native_folderless_reference_dispatch native_synthetic_pasted_reference_dispatch nr23_win32 basic_drafts_review equation_inspector_picks f3_and_ctrl_delete current_file_session document_tabs_isolate model_agent_menu_integration institution_policy_guards win32_menu_ids native_word_reference_dispatch --include-ignored --test-threads=1 --nocapture
& $bin native_macro_v1_preview_cancel_approve_and_reopen_both_formats reviewed_macro_updates_two_paragraphs_once_and_refuses_a_stale_view --include-ignored --test-threads=1 --nocapture
& $bin date_fill_menu_flow font_menu body_style native_character_bullet native_paragraph_numbering native_paragraph_tab_dialog --include-ignored --test-threads=1 --nocapture
& $bin native_agent_review_queue_integration owned_agent_review_returns_focus opens_both_native_formats_and_applies native_line_number_menu formula_fill_menu_flow --include-ignored --test-threads=1 --nocapture
& $bin native_pasted_reference_dispatch --include-ignored --test-threads=1 --nocapture
```

기본 기능의 전체 테스트와 일반 실행 파일은 아래 명령으로 같은 작업 트리의 오프라인 타깃에 빌드한다. `$targetDir`은 기존 검증 캐시를 사용한 `build/rhwp-wrap/native-six/cargo-target`이다.

```powershell
cargo test --release --locked --offline --jobs 3 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir $targetDir -- --test-threads=1
cargo build --bins --release --locked --offline --jobs 3 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir $targetDir
```
