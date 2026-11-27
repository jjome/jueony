# R04 레거시 Agent 명령 46종 대조

비교 기준은 레거시 `664736607`의 `apps/editor/src/modules/document/public/wire-schema.mjs`와 네이티브 `185772952c5463fbe40fe0692b2f07a5a7d322e6`이다. 레거시 스키마의 `bodyKinds` 4개와 `controlKinds` 42개를 사용했다. 후속 레거시 `eb2c010ee`에는 47개가 있다. 아래 표는 명령과 네이티브 메뉴·요청·승인·이력 경로의 대응을 소스에서 대조하고, 실행 기록이 남아 있는 범위를 따로 설명한다.

| 범위 | 레거시 명령 | 네이티브 확인 범위와 남은 검증 |
| --- | --- | --- |
| 본문 4종 | `create_document`, `insert_body_paragraphs`, `replace_body_text`, `delete_body_text` | 네 명령의 운영 메뉴를 확인했다. 교체·삭제는 양형식 승인, 취소, 오래된 승인 거절, 단일 Undo와 원본 보호 기록이 있다. 초안·삽입은 이전 배치에서 실행했다. |
| 문단·스타일·목록 13종 | `set_next_paragraph_style`, `rename_paragraph_style`, `create_paragraph_style`, `set_paragraph_outline`, `set_basic_numbering`, `clone_paragraph_numbering`, `set_basic_bullet`, `set_paragraph_list`, `format_paragraph_decoration`, `set_paragraph_tabs`, `format_characters`, `format_paragraph`, `apply_paragraph_style` | 스타일·개요·번호·본문 서식의 운영 분기가 있다. 번호 복제와 글자·문단 서식은 속성과 선택 범위별 대조가 남았다. 문단 장식과 문단 탭은 로컬 입력과 편집 승인 메뉴가 있다. 모델 제공자 경로와 레거시 전체 속성의 대응이 남았다. [문단 장식 승인](nr-11-a016-local-paragraph-background-review.md) · [문단 탭 양형식 승인](nr-11-a017-win32-menu-roundtrip.md) |
| 표 10종 | `merge_table_cells`, `set_table_header`, `set_table_pagination`, `create_table`, `set_table_cell`, `format_table_cells`, `insert_table_row`, `insert_table_column`, `delete_table_row`, `delete_table_column` | 대응 분기가 있다. 제목행, 행 삽입·삭제, 셀 서식은 제품에서 대상별 메뉴로 나뉜다. 임의 직사각형의 서식과 행·열 전체 대상의 양형식 정상·실패 동등성은 미확인이다. |
| 책갈피 3종 | `add_bookmark`, `rename_bookmark`, `delete_bookmark` | 각 명령의 운영 분기와 승인 시험이 있다. 최신 기준의 세 표적 실행은 남았다. |
| 머리말·꼬리말 5종 | `create_header_footer`, `delete_header_footer`, `format_header_footer_paragraph`, `format_header_footer`, `set_header_footer_text` | 텍스트, 정렬, 굵게의 좁은 Agent 경로가 있다. 로컬 승인 메뉴는 빈 머리말·꼬리말 생성과 직접 선언 삭제를 지원한다. 생성·삭제의 제공자 응답 연결과 레거시의 나머지 글자·문단 속성은 미확인이다. [양형식 생성·삭제](nr-14-a021-a022-cb2179f2.md) |
| 구역·쪽 11종 | `merge_sections`, `remove_empty_section`, `split_section`, `set_page_setup`, `set_columns`, `set_page_hide`, `set_section_tabs`, `set_line_numbers`, `set_page_background`, `set_master_page_text`, `delete_master_page` | 빈 구역 삭제의 독립 Agent 대응을 찾지 못했다. 줄 번호는 HWPX 적용과 HWP 원본 보존 거절, 배경은 단색, 바탕쪽은 기본 한 줄의 기존 근거가 있다. |

네이티브 운영 진입점은 `window.rs`의 `ModelCommand`와 메뉴 분기 및 `model_job.rs`의 `OpenAiEditRequest`다. 편집 승인과 배치 원복은 `agent_review.rs`에서 문서 도메인을 호출한다. 레거시 스키마는 `git show 664736607:apps/editor/src/modules/document/public/wire-schema.mjs`로 재현할 수 있다.

- `native_agent_review_queue_integration`과 `native_openai_body_range_deletion`에서 양형식 승인·취소·오래된 승인 거절·한 단계 Undo·원본 보호를 확인했다. [본문 편집 통합 실행](native-integration-60ed15e5.md)
- `native_agent_receipt_history_and_save`는 양형식 승인 이후 파일 잠금에서 오류, 같은 리비전, Undo/Redo, 원본 바이트를 확인했다. `agent_review::tests::batch_rolls_back_earlier_tool_when_a_protected_target_fails`는 앞 명령을 수행한 뒤 보호 대상에서 실패하는 별도 배치 원복 표적이다. [승인 실패 검수](g018-menu-agent-verdict-audit-348e5884e.md)
- 77차 `94d3242a`는 줄 번호·구분자·쪽 테두리 타입 이관 전 파일 수명과 이력 검수다. 78차 `0237bc42`에서는 해당 타입 이관 후 파일 2건과 메뉴·표 변환 5건이 통과했다. G091 2건은 TSF 시험 준비 단계에서 실패했다. [77차 기록](nr-26-batch77-windows.md) · [78차 기록](nr-26-batch78-windows.md)

최신 동결 소스에서 수동 저장·리비전(`native_current_file_session_preserves_failed_saves_and_rebinds_both_formats`, `native_next_paragraph_style_enter_and_history_roundtrip`), Agent 승인·부분 실패(위 승인 큐·저장·원복 3건), 타입 이관 후 Agent 경로(`native_openai_a043_line_numbers_winhttp`, `native_openai_a010_style_create_rejects_moved_selection`) 순서로 다시 실행한다. 이 대조에서는 새 실행을 하지 않았고 R04 판정은 부분 검증이다.
