# 9e7dd12a 위의 네 기능 통합 재검증

기준은 `9e7dd12a`이고 브랜치는 `codex/jueony-parallel-03-four-way-9e7dd12a`다. 이전 네 기능 후보 `335c4193b735c47dfc4a1d427c01611f491963ad`의 변경만 이식했다.

| 범위 | 새 기준 커밋 |
| --- | --- |
| G045 HWPX 셀 여백 | `f92b01b7` |
| G054 그러데이션 | `a25df168` |
| A022 머리말·꼬리말 직접 선언 삭제, 증거 | `4703ffea`, `471e3b0c` |
| G022 글상자 P | `cb1d0492` |
| 이전 기준의 검증 근거 | `b111805f`, `8f8525ee` |

`window_tabs_test.rs`와 `page_background.rs`는 Git이 자동 병합했다. 탭 테스트 파일의 이식분은 기존 두 도우미의 접근 범위 변경뿐이며, 기준의 백업·보기 재시작 테스트는 그대로다. 배경 구현은 공통 체크포인트 경로를 사용하되 단색의 `token`과 그러데이션의 `gradientToken`을 따로 검증한다. 단색은 `solid_fill`에서 기존 `read_color` 검사를 받는다. 기준의 단색 업무 메뉴 종단간 검사와 그림·그러데이션 거절 시험을 보존했다. 기존 글자 스타일과 모양 복사 및 새 메뉴 ID는 이전 통합 후보의 값을 유지했다.

이전 일반 릴리스와 Cargo 403건은 `5469218a` 기준이며 [이전 증거](native-four-way-5469218a.md)에 있다. 새 기준 검증 로그는 별도의 `build/rhwp-wrap/rebase-9e7d`에 기록한다.

## 재현 환경

Rust 1.93.1 Windows GNU, 동일한 준비 엔진 `51a97fdb577378f1` 및 로컬 의존성 캐시를 사용한다. `build.ps1`로 `native-isolated-desktop-tests,model-loopback-tests`를 켜 앱 테스트 바이너리를 직접 빌드하고 `wrapper.ps1`로 래퍼 테스트를 빌드한다. 각 Win32 실행에 합성 파일, 전용 `LOCALAPPDATA`, `APPDATA`, `TEMP`, 비활성 데스크톱을 사용한다. PDF 그룹은 기존 검증된 Poppler 26.07.0과 합성 `hwpx-1-2.pdf`를 사용한다.

래퍼의 배경·테두리 표적 5개가 통과했다. `solid_recording_port_refuses_gradient_and_image_without_changing_bytes`는 HWP·HWPX에서 단색 포트가 그러데이션 및 이미지 레코드를 변경하지 않는지 확인한다. 그러데이션의 원형·그림 거절, 첫 쪽·테두리 영역, 홀짝 단색 체크포인트와 테두리 표시 회귀도 통과했다. 로그는 `wrapper.log`다.

## 검증 명령

Win32 각 묶음은 동일한 새 바이너리에서 별도 프로세스로 실행한다. PDF 그룹은 `JUEONY_PDFTOTEXT`, `JUEONY_PDF_UI_FIXTURE`와 Poppler DLL 경로를 프로세스에 지정한다.

```powershell
$bin = 'build/rhwp-wrap/rebase-9e7d/editor.exe'
$flags = '--include-ignored', '--test-threads=1', '--nocapture'
& $bin native_hwpx_cell_padding direct_story_delete_preserves inherited_story_edits_restore native_selected_textbox_modal native_equation_inspector native_selected_png_resize_modal native_selected_png_placement_modal native_table_cell_size_modal native_date_fill_rejections native_page_border_policy_menu win32_menu_ids_match @flags
& $bin native_two_color_background_menu @flags
& $bin startup_view_modes_preserve_open_tabs_and_restart_after_backup native_startup_view_backup_menu native_document_view_restores_only_for_the_bound_file_and_workspace @flags
& $bin native_background_recording_menu_round_trip native_business_form_menu_saves_only_approved_new_paths nr23_win32 @flags
& $bin solid_background_menu_preserves @flags
& $bin native_character_style_menu native_body_format_copy native_question_reference_dispatch native_institution_policy_guards native_current_file_session native_document_tabs_isolate native_folderless_reference_dispatch native_dropped_reference_dispatch native_synthetic_pasted_reference_dispatch native_pdf_chat_model_dispatch native_word_reference_dispatch native_excel_reference_dispatch native_ranked_office_reference_dispatch native_version_conflict_and_insufficient_evidence native_model_agent_menu_integration native_agent_review_queue native_openai_dirty_snapshot_context @flags
& 'build/rhwp-wrap/rebase-9e7d/wrapper.ps1'

$target = 'build/rhwp-wrap/native-six/cargo-target'
cargo test --release --locked --offline --jobs 3 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir $target -- --test-threads=1
cargo build --bins --release --locked --offline --jobs 3 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir $target
```

## Win32 실측

| 로그 | 통과 | 범위 |
| --- | ---: | --- |
| `features.log` | 11 | 셀 여백, 직접 선언 머리말·꼬리말 삭제와 상속 편집, 글상자 P, 수식·그림 P, 표 크기, 날짜 거절, 테두리 및 메뉴 고유성. |
| `gradient.log` | 1 | 그러데이션 실제 메뉴, 두 형식의 렌더링과 저장·재열기. |
| `view.log` | 3 | 시작 보기 백업, 열린 탭의 표시와 리비전 보존, 업무·문서별 보기, 자식 프로세스 재시작 복원. |
| `recipe.log`, `solid.log` | 4 | 업무 메뉴의 단색 배경 기록·재실행·다른 구역 거절·Undo 및 기존 직접 배경과 업무 양식 회귀. |
| `cross.log` | 17 | 글자 스타일, 모양 복사, 질문 검색과 참고 자료 승인, 기관 정책, 현재 탭·파일, 로컬 Agent 대기열과 미저장 문맥. 미저장 문맥에서 HWP·HWPX 각각 6가지 승인·거절 사례를 검사했다. |

앱 표적 36개와 래퍼 5개가 통과했다. 드롭·붙여넣기는 합성 HDROP을 사용했다. 독립 한컴 한글, 물리 입력과 앱 간 클립보드, 실제 사용자 프로필·계정 및 외부 모델 전송은 미실행이다.

## 새 기준의 기본 Cargo와 일반 릴리스

새 `cargo.log`에서 기본 기능 최상위 테스트 실행 52개는 통과 404, 실패 0, 무시 27이었다. 새 `release.log`는 위 명령의 별도 일반 Windows 릴리스 성공을 기록한다. 이 기준에서 새로 만든 `jueony-editor-native.exe`, `jueony-doc.exe`, `jueony-workspace.exe`를 확인했다. 두 종료 코드는 새 `cargo-exits.log`에서 모두 0이다. 설치 패키지는 만들지 않았다.
