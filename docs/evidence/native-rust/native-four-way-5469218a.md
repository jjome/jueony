# 5469218a 기반 셀 여백·그러데이션·머리말/꼬리말 삭제·글상자 P 통합

기준은 `5469218a8aca221d88584f8e3b13fb6eb7c64185`이고 로컬 브랜치는 `codex/jueony-parallel-03-four-way-5469218a`이다.

| 범위 | 입력 | 통합 |
| --- | --- | --- |
| NR-12 G045 HWPX 셀 안 여백 | `869507a5e94182fc647f8c3fe3abacbda7e8e5de` | `bb9e79e0` |
| NR-13 G054 두 색 그러데이션 | `28ed6ed3f1cc1cd1f06acc35fbdf7c9646d0914a` | `c0355c4f` |
| NR-14 A022 직접 선언 머리말·꼬리말 삭제 | 구현 `4443cd2e`, 지정 증거 `769766d35c547d6edc0da94490146a31953cfc5d` | `991e9be4`, `0cec4307` |
| NR-15 G022 선택된 본문 글상자 P | `a93ab158e9ab291e44fe849c8a70ded93b3d1033` | `1208bbab` |

글자 스타일 1575와 모양 복사 1741·1742를 보존했다. 홀수·짝수 그러데이션은 1576·1577, 셀 여백은 1578, 구역 그러데이션은 1579, 머리말·꼬리말 삭제는 1580·1581을 사용한다. 전부 네이티브 메뉴 구성과 메시지 매핑 검사에 넣었다. 글상자 P는 기존 속성 경로를 호출하고 기존 메뉴 ID를 사용한다. 개별 근거 문서의 ID는 각 원본 후보 기준이다.

09 보기 변경 `8bd265ad`는 합류 기준에 없으므로 가져오지 않았다. Git의 읽기 전용 3방향 점검에서 공유 `window_tabs_test.rs`는 서로 다른 위치를 수정했고 충돌 표식이 없었다.

## 검증 환경

Rust 1.93.1 Windows GNU와 기존 검증 엔진 준비 ID `51a97fdb577378f1`의 로컬 캐시를 사용했다. 엔진 패치 입력은 바뀌지 않았다. Win32는 별도 테스트 프로필과 임시 경로 및 비활성 데스크톱을 사용했다. 참고 자료는 합성 파일과 로컬 루프백을 사용하며, PDF에는 Poppler 26.07.0의 기존 SHA-256 `1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f`를 대조했다.

모든 로그는 작업 트리의 `build/rhwp-wrap/four-5469`에 있다. `build.ps1`로 래퍼와 앱을 직접 빌드해 `editor.exe`를 만든다. Cargo에서 재현하려면 `cargo test --release --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native --no-run`의 실행 파일을 쓴다.

## 재현 명령

작업 트리 아래의 전용 `LOCALAPPDATA`, `APPDATA`, `TEMP`, `TMP`를 사용한다. 참고 자료 묶음은 `JUEONY_PDFTOTEXT`에 Poppler의 절대 경로, `JUEONY_PDF_UI_FIXTURE`에 검증된 합성 `hwpx-1-2.pdf`를 지정하고 Poppler DLL 폴더를 자식 `PATH`에 넣는다.

```powershell
$bin = 'build/rhwp-wrap/four-5469/editor.exe'
& $bin native_hwpx_cell_padding direct_story_delete_preserves inherited_story_edits_restore native_selected_textbox_modal native_equation_inspector native_selected_png_resize_modal native_selected_png_placement_modal native_table_cell_size_modal native_date_fill_rejections native_page_border_policy_menu win32_menu_ids_match --include-ignored --test-threads=1 --nocapture
& $bin native_two_color_background_menu --include-ignored --test-threads=1 --nocapture
& $bin native_character_style_menu native_body_format_copy native_question_reference_dispatch native_institution_policy_guards native_current_file_session native_document_tabs_isolate native_folderless_reference_dispatch native_dropped_reference_dispatch native_synthetic_pasted_reference_dispatch native_pdf_chat_model_dispatch native_word_reference_dispatch native_excel_reference_dispatch native_ranked_office_reference_dispatch native_version_conflict_and_insufficient_evidence native_model_agent_menu_integration native_agent_review_queue --include-ignored --test-threads=1 --nocapture

$target = 'build/rhwp-wrap/native-six/cargo-target'
cargo test --release --locked --offline --jobs 3 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir $target -- --test-threads=1
cargo build --bins --release --locked --offline --jobs 3 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir $target
```

그러데이션은 최초 표적 묶음 실행에서 `CloseDesktop` 정리 오류가 나 같은 바이너리의 별도 프로세스로 다시 실행했다. `features.log`에 초기 오류와 나머지 11개 통과가, `gradient-standalone.log`에 그러데이션 1개 통과가 기록돼 있다.

## Win32 실측

| 로그 | 결과 |
| --- | --- |
| `features-final.log` | 11개 통과. HWPX 셀 여백의 현재 셀·기본값 복귀·선택·이력·재열기, 직접 선언 머리말·꼬리말 삭제의 양형식 상속 거절·별도 저장·Undo, 글상자 P의 양형식 실제 모달과 그룹·TSF 거절을 확인했다. 수식·그림 P, 표 크기, 날짜 거절, 테두리 및 메뉴 ID 회귀도 통과했다. |
| `gradient-standalone.log` | 1개 통과. 구역·홀짝 두 색 그러데이션의 취소·잘못된 입력·Direct2D 표시·양형식 저장·재열기·Undo 및 원본 보존을 확인했다. |
| `cross.log` | 16개 통과. 글자 스타일·모양 복사, 질문 검색과 정확 문자열 인용, PDF·DOCX·XLSX 및 혼합 Office의 승인, 근거 부족·판본 충돌·원본 교체 거절, N045 기관 정책, Agent 대기열, 현재 파일과 문서 탭을 확인했다. |

드롭과 붙여넣기는 실제 선택 창에 합성 HDROP을 전달했다. 실제 한컴 한글, 물리 입력 및 앱 간 클립보드, 실제 사용자 프로필·키와 외부 모델 전송은 미실행이다.

## 오프라인 Cargo와 일반 릴리스 실측

`cargo.log`의 기본 기능 최상위 테스트 실행 52개 합계는 통과 403, 실패 0, 무시 27이다. 양형식 그러데이션과 머리말·꼬리말, 기존 글자 스타일, 단독 PDF 통합 테스트 크레이트의 참고 자료 승인 검사도 통과했다. `release.log`에서 일반 Windows 릴리스 빌드가 성공했으며 `jueony-editor-native.exe`, `jueony-doc.exe`, `jueony-workspace.exe` 생성 결과를 확인했다. `cargo-exits.log`에 두 종료 코드가 0으로 기록돼 있다.
