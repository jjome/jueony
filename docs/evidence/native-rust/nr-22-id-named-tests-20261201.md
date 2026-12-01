# NR-22 R07·G009·G084·N034·G126 — ID 이름 시험

2026-12-01 · 통합 브랜치 `7b9ea39ba`를 합친 뒤 ID마다 커밋했다. 빌드·시험은 실행하지 않았다. 제품 코드는 바꾸지 않았다.

공통 완료 기준은 "검색 정답·무답·구본·표 좌표·실제 모델 비교"이다. 실제 모델 비교는 외부 계정이 필요하므로 이번 시험에 넣지 않았다. 나머지 기준은 로컬 합성 파일로 확인한다. 시험 함수 이름은 모두 소문자 ID와 `_`로 시작한다.

## ID별 시험

| ID | 커밋 | 위치 | 시험 |
| --- | --- | --- | --- |
| G084 | `3cc723170` | `src/reference_native_selection.rs` (bin `reference_selection_dialog::native::tests`) | `g084_selected_search_cites_only_the_chosen_source_and_reports_no_answer`<br>`g084_selected_search_refuses_an_old_citation_after_the_source_changes`<br>`g084_selected_search_cites_the_table_cell_of_a_whole_number_in_both_formats`<br>`g084_selected_question_leaves_out_a_superseded_edition_unless_the_old_one_is_asked` |
| G009 | `fffab972b` | `src/reference_selection_dialog.rs` (bin `reference_selection_dialog::g009_drop_tests`) | `g009_a_drop_or_file_paste_gives_exactly_one_path`<br>`g009_only_hwp_hwpx_txt_and_md_files_attach_without_a_folder`<br>`g009_the_selection_window_takes_one_pasted_file_and_refuses_the_rest` |
| G009 | `fffab972b` | `src/temporary_references_tests.rs` (lib `temporary_references::tests`) | `g009_folderless_hwp_hwpx_txt_and_md_attachments_cite_the_exact_excerpt`<br>`g009_folderless_attachment_refuses_a_changed_file_and_its_old_citation`<br>`g009_folderless_hwp_and_hwpx_cite_the_table_cell_of_a_whole_number`<br>`g009_folderless_question_leaves_out_a_superseded_attachment_unless_asked` |
| G126 | `fd18261b5` | `src/pdf_reference_tests.rs` (lib `pdf_reference::tests`) | `g126_pdf_text_is_cited_by_page_and_refused_after_the_file_changes`<br>`g126_reviewed_ocr_text_is_searched_only_on_its_own_page`<br>`g126_poppler_extracts_every_page_of_a_pdf_for_search` (`#[ignore]`, `JUEONY_PDFTOTEXT` 필요) |
| G126 | `fd18261b5` | `src/model_runtime/word_reference_data_tests.rs`·`excel_reference_data_tests.rs` (lib) | `g126_word_reference_cites_a_table_cell_paragraph_and_refuses_a_changed_file`<br>`g126_excel_reference_cites_the_sheet_and_cell_and_refuses_a_changed_workbook` |
| R07 | `00bd97712` | `src/reference_native_selection.rs` (bin `reference_selection_dialog::native::tests`) | `r07_linked_search_reads_only_the_active_workspace_folder`<br>`r07_an_open_unsaved_tab_is_searched_instead_of_its_saved_file`<br>`r07_an_approved_table_cell_citation_is_rechecked_against_its_original_before_it_leaves` |
| N034 | `745e52bed` | 새 `src/model_runtime/n034_reference_data_tests.rs` (lib `model_runtime::reference_data::n034_tests`) | `n034_table_number_is_cited_only_from_its_exact_cell_with_wire_coordinates`<br>`n034_excel_same_amount_keeps_the_selected_sheet_and_cell_and_refuses_a_changed_workbook` |

- 기능 플래그는 필요 없다. 기본 `cargo test`의 lib·bin 대상에서 돈다. 예: `cargo test -p jueony-editor-native g084_`.
- `reference_native_selection.rs`와 `reference_selection_dialog.rs`는 `tests/win32_pdf_reference_dialog.rs`가 `#[path]`로 포함한다. 그래서 G084·G009(창)·R07 시험은 그 대상에서도 한 번 더 돈다. 시험 안에서는 두 대상에 모두 있는 모듈만 쓴다.
- G009 창 시험은 숨은 비모달 선택 창을 만든다. 파일 붙여넣기는 시험용 합성 HDROP으로 넣으며, OS 클립보드는 읽지 않는다.
- 공용 도우미는 기존 것을 썼다: `write`, `Fixture`, `package`/`XML`, `workbook_fixture::fixture`, `document`. 새로 만든 도우미 `linked_workspace`, `g009_file`, `table_document`는 각 시험 모듈 안에 있다.

## 제품에 없는 부분(외부 환경 없이 구현할 범위가 아니라고 판단)

- 무답은 빈 인용 목록과 수동 "근거 부족" 버튼이다. 자동 판정 기준은 없다. 시험은 빈 결과를 확인한다.
- 구본 제외는 질문 검색(HWP·HWPX·TXT·MD)에만 있다. 문자열 검색, 그리고 PDF·DOCX·XLSX 검색은 판본을 가리지 않는다.
- 표 좌표가 있는 형식은 HWP/HWPX 셀과 XLSX 시트·셀이다. PDF는 쪽, DOCX는 표 안 문단을 포함한 문단 순번만 준다.
- 정수 경계("147,500"의 "47,500" 거절)는 HWP/HWPX 표 셀의 숫자 질의에만 적용된다. XLSX와 본문은 부분 문자열로 찾는다. 기존 시험이 이 동작을 단언하고 있어서 바꾸지 않았다.
- G009 확장자 검사는 선택 창에만 있다. `TemporaryReferences::attach`는 확장자를 보지 않는다. 폴더 없는 첨부의 변경 감지는 내용 SHA-256만 비교하고 파일 ID는 보지 않는다.
- R07의 열린 미저장 탭 우선은 정해진 조합에서만 적용된다. 창 연결부(`select_open_set` 등)는 격리 데스크톱 기능 시험으로만 다룬다.
- Poppler 추출과 Windows OCR 인식은 외부 도구가 필요하다. 그래서 Poppler 시험은 `#[ignore]`이다. OCR 시험은 검토를 마친 OCR 쪽 문자열부터 시작한다.
