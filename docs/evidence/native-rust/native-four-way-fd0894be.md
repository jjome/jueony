# fd0894be 기반 문단 개요·머리말 굵기·자료 갱신·셀 레시피 통합

기준은 `fd0894be`, 브랜치는 `codex/jueony-parallel-03-four-way-fd0894be`다.

| 기능 | 입력 | 통합 |
| --- | --- | --- |
| NR-11 문단 개요 | `15ef030696c4cf18c4cf5f12541f81ca0a6c407b` | `50438771` |
| NR-14 머리말·꼬리말 굵기 | 구현 `62fd3e4e`, 증거 `e6655c0bc4c9aaa91bf37f1ae3cdf6556c120118` | `ea689a91`, `760f52d4` |
| NR-22 선택 자료 증분 갱신 | `af646fde850dcb2d26d238d3e9829662906e9a51` | `cfc2f227` |
| NR-23 셀 레시피 재생 | `ea93021c5cacf331ff6dd13afff0c05cfcb65777` | `954f65c0` |

채팅 1586과 문단 개요 1594를 유지했다. 꼬리말 굵기 1587과 머리말 굵기 1588을 실제 메뉴 디코딩·고유성 검사에 추가했다. 머리말 굵기의 원래 1586 충돌만 재배정했다. `7905d408`은 기준의 조상이다. HWPX mm 회귀 소스와 근거 파일은 기준 대비 차이가 없다.

## 검증 환경

Rust 1.93.1 Windows GNU와 준비 엔진 `51a97fdb577378f1`의 로컬 캐시를 사용했다. `build/rhwp-wrap/four-fd08`에서 `build.ps1`로 `native-isolated-desktop-tests,model-loopback-tests`를 활성화한 앱 테스트를 만들고, `wrapper.ps1`로 엔진 표적을 빌드했다. Win32 그룹은 각각 합성 문서, 별도 테스트 프로필과 비활성 데스크톱을 사용했다. 참고 자료의 모델 전송은 로컬 루프백이며 PDF에는 지문을 확인한 로컬 Poppler와 합성 픽스처를 사용했다.

아래 실행 전에 전용 `LOCALAPPDATA`, `APPDATA`, `TEMP`, `TMP`를 설정한다. PDF 그룹에는 `JUEONY_PDFTOTEXT`, `JUEONY_PDF_UI_FIXTURE`와 Poppler DLL 경로가 필요하다.

```powershell
$out = 'build/rhwp-wrap/four-fd08'
$bin = "$out/editor.exe"
$flags = '--include-ignored', '--test-threads=1', '--nocapture'
& $bin native_paragraph_outline native_character_style_menu representative_fonts_win32 font_menu_recent_fonts native_hwpx_table_size_axes native_table_cell_size_modal native_table_default_padding native_hwpx_cell_padding win32_menu_ids_match @flags
& $bin window_inherited_story_test @flags
& $bin footnote_view_win32_preserves native_body_footnote_modal native_footnote_navigation_moves @flags
& $bin native_chat_pane_width_keyboard native_model_agent_menu_integration native_document_tabs_isolate native_current_file_session @flags
& $bin native_cell_recording_replays native_blank_table_recipe native_background_recording_menu_round_trip native_business_form_menu_saves_only_approved_new_paths @flags
& $bin native_linked_reference_refresh_dispatch linked_native_refresh_withdraws approved_workspace_source_is_rechecked native_institution_policy_guards native_question_reference_dispatch native_folderless_reference_dispatch native_dropped_reference_dispatch native_synthetic_pasted_reference_dispatch native_pdf_chat_model_dispatch native_word_reference_dispatch native_excel_reference_dispatch native_ranked_office_reference_dispatch native_version_conflict_and_insufficient_evidence @flags
& "$out/wrapper.ps1"

$target = 'build/rhwp-wrap/native-six/cargo-target'
cargo test --release --locked --offline --jobs 3 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir $target -- --test-threads=1
cargo build --bins --release --locked --offline --jobs 3 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir $target
```

엔진 표적 13개가 통과했다. 양형식의 저장 개요 정의와 머리말·꼬리말 소유자·정렬·굵기·이웃 보존을 확인했다. 로그는 `wrapper.log`다.

## 격리 Win32 실측

| 로그 | 통과 | 범위 |
| --- | ---: | --- |
| `format.log` | 9 | 저장 개요 정의와 양형식 재열기, 글자 스타일, 최근·대표 글꼴, 메뉴 ID, HWPX mm 및 기존 크기·셀/표 여백. |
| `stories.log` | 4 | 머리말·꼬리말 굵기와 기존 가운데 정렬·삭제·상속 편집, 소유자, 양형식 저장·Undo·본문 복귀. |
| `footnotes.log` | 3 | 각주 선택 방향과 캐럿을 새 프로세스에서 복원하고, 소유자와 페이지 간 이동을 확인. |
| `chat.log` | 4 | 채팅 패널 너비·키보드·합성 마우스·재실행, 모델 메뉴와 문서 탭·파일 바인딩. |
| `recipes.log` | 4 | 양형식 셀 레시피의 승인 재생·복합 셀 거절, 빈 표·단색 배경·업무 양식 회귀. |
| `refs.log` | 13 | 선택 자료 증분 갱신과 원본 교체 방어, 질문 검색, N045, PDF·DOCX·XLSX·임시 자료 및 업무·채팅 변경 시 승인 거절. |

앱 표적 37개가 통과했고 `target-exits.log`의 각 그룹 종료 코드는 0이다. 미선택 원본의 읽기 방지와 철회·복구 순서는 자료 갱신의 별도 단위 표적을 포함한다. 독립 한컴 한글, 물리 입력과 앱 간 클립보드, 실제 사용자 프로필·키 및 외부 모델 전송은 미실행이다.

## 기본 Cargo와 일반 릴리스

기본 기능 오프라인 Cargo의 최상위 실행 52개 합계는 통과 411, 실패 0, 무시 27이다. 별도 일반 릴리스 명령으로 `jueony-editor-native.exe`, `jueony-doc.exe`, `jueony-workspace.exe`를 새로 빌드했다. `cargo.log`, `release.log` 및 두 종료 코드가 0인 `cargo-exits.log`는 같은 후보의 결과다. 설치 패키지 제작은 미실행이다.
