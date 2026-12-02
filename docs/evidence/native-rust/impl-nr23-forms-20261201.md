# NR-23 기관 양식(N040)과 매크로·업무 템플릿 경계(R11) 구현 기록

2026-12-01 · 브랜치 `claude/nr23-forms-0ef9e6` · 기준 `e9481b385` · [업무 템플릿 계약](../../../apps/editor-native/.dosa/business_template.md)

이번 작업은 구현만 했다. `cargo` 빌드·체크·시험과 Windows 실행은 하지 않았다. 아래 시험은 기존 시험 형식으로 작성만 했고, 합본 빌드에서 처음 실행한다. 함수 시그니처와 타입은 저장소 코드를 읽어 맞췄다.

## N040 기관별 공식 양식·공문 업무 흐름

### 사용자 동작

**업무 → 기관 양식 업무 템플릿...**(메뉴 ID 1960)을 열면 현재 업무에 등록한 기관 양식 목록이 나온다.

1. **새 양식 등록**: `{{항목}}`·`{{본문:항목}}`이 있는 HWP·HWPX 파일을 고르고 이름·기관·문서 종류(공문·계획·결과 보고·기타)를 입력한다. 찾은 항목 목록을 보여 주고 확인을 받은 뒤 등록한다. 파일은 복사하지 않고 위치와 바이트 지문만 기억한다.
2. **기관 기본값 편집**: 기관명·부서·담당자·연락처처럼 매번 같은 일반 항목 값을 `항목=값` 줄로 저장한다. 서술형 항목과 양식에 없는 항목은 저장하지 않는다.
3. **채워서 사본 저장 / 채워서 새 탭에 열기**: 기본값이 미리 들어간 입력 창에서 나머지 값을 채운다. 빈 서술형 항목은 기존 로컬 모델 제안으로 이어진다.
4. **검토**: 한 화면에 템플릿·기관·종류·원본 파일·저장 형식·결과 지문, 항목별 값과 출처(기본값 / 기본값 수정 / 직접 입력), 양식 검사(빈 값·남은 자리표식·반영 안 된 입력), 입력 전 양식과 사본에 들어갈 본문을 나란히 보여 준다. 검사에 걸리면 승인 창을 열지 않고 목록으로 돌아가 이유를 표시한다.
5. **저장**: 승인하면 원본과 같은 형식의 새 파일로만 저장하고 새 탭에서 연다. 기존 파일, 원본 자리, 다른 형식은 거절한다. 같은 템플릿과 값이면 결과 지문이 같다.
6. **업무 템플릿 저장**: 사본을 저장한 뒤 이번 값이 기본값을 바꾸면(처음이면 일반 항목 전체) 기본값 저장을 한 번 묻고, 저장 전에 줄 단위로 고칠 수 있게 한다.
7. **등록 원본 읽기 전용 열기 / 양식 다시 연결 / 이름·기관·종류 / 템플릿 삭제 / 합성 연습 양식 만들기**.

원본이 같은 바이트의 다른 파일로 바뀌거나, 고쳐지거나, 없어지거나, 항목 목록이 달라지면 채우기·원본 보기를 막고 **양식 다시 연결**을 안내한다. 목록을 연 뒤 업무·개정·문서 탭이 바뀌면 동작을 멈추고, 목록과 사본 게시는 업무 상태를 고정한 잠금 안에서 쓴다. 업무 템플릿 목록은 업무마다 `BusinessTemplates/business-templates-<업무 ID>.json`에 따로 두며 기존 매크로 정의 파일을 건드리지 않는다.

### 바꾼 파일

새 파일: `apps/editor-native/src/business_template.rs`, `business_template_store.rs`, `business_template_review.rs`, `business_template_sample.rs`, `business_template_tests.rs`, `business_template_dialog.rs`, `window_business_templates.rs`, `window_business_templates_test.rs`, `apps/editor-native/.dosa/business_template.md`.

기존 파일(줄 추가 위주):

- `lib.rs`: `pub mod business_template;`
- `business_form.rs`·`business_form_fields.rs`: `BodyFormFields::field_names`·`prefilled_value_lines`, `valid_form_field_name`·`valid_form_field_value`. 자리표식 이름 검사를 `valid_form_field_name`으로 옮겼다(규칙 동일).
- `window_body_form_fields.rs`: 다른 흐름에서 연 양식으로 로컬 제안을 시작하는 `start_body_form_suggestions`.
- `model_dialog.rs`: 검토 창 `confirm_business_template_copy`, 제목 상수 `BUSINESS_TEMPLATE_REVIEW_TITLE`.
- `profile_directory.rs`: `ProfileArea::BusinessTemplates`.
- `document_menu.rs`: `MenuCommand::BusinessTemplates = 1960`과 업무 메뉴 한 줄.
- `window.rs`: `mod window_business_templates;`, `FileCommand::BusinessTemplates`, 명령 분기 두 줄, `independent_section_selection_menu` 목록에 한 단어.

### 작성한 시험(합본 빌드 실행 표적)

| 시험 | 내용 |
| --- | --- |
| `business_template::tests::n040_synthetic_official_letter_declares_plain_and_narrative_fields_in_both_formats` | 합성 공문의 항목 10개·서술형 1개, 새 파일 저장·기존 파일 거절·재열기 |
| `business_template::tests::n040_template_registers_prefills_reviews_and_saves_a_copy_in_both_formats` | 등록·이름 충돌·기본값 검증·다른 업무 격리·미리 채움·검토표 출처·결과 지문 재현·기본값 제안·사본 저장·원본 보존 |
| `business_template::tests::n040_changed_replaced_or_missing_form_is_refused_until_it_is_linked_again` | 같은 바이트 교체·삭제·수정 거절, 다시 연결과 기본값 정리, 낡은 목록 거절, 항목 목록 불일치 |
| `business_template::tests::n040_template_kinds_are_read_only_from_their_exact_labels` | 문서 종류 입력 해석 |
| `business_template_dialog::tests::n040_template_dialogs_refuse_a_missing_owner`, `n040_template_dialog_templates_are_dword_aligned_and_count_their_controls` | 소유 창 검사, 대화상자 템플릿 정렬 |
| `window_business_templates::tests::native_business_template_registers_prefills_reviews_and_saves_both_formats` (`native-isolated-desktop-tests`, `#[ignore]`) | 실제 메뉴로 HWP 파일 등록·HWPX 합성 양식 생성 등록, 기본값 저장, 미리 채움 확인, 검토 승인·사본 저장·새 탭·재열기, 바뀐 기본값 저장 제안, 검토 취소 무출력, 같은 바이트 교체 차단·다시 연결, 삭제 후 파일 보존, 기존 미저장 탭 보존 |

### 못 끝낸 것과 이유

- **외부 자료 필요**: 실제 기관의 공식 양식 원본과 사용 조건이 저장소에 없다. 실제 양식을 받아 등록하는 경로와 첫 줄에 "합성 연습 양식 · 실제 기관 서식이 아닙니다"를 적은 합성 공문만 만들었다. 실제 기관 양식으로의 검수는 양식 원본을 받은 뒤에 한다.
- 결재(전자결재 시스템 연동)와 공식 보존소 제출은 기관 시스템과 계정이 필요해 구현하지 않았다. 기존 검토 ZIP 저장·보관과 붙임 흐름은 그대로 쓸 수 있다.
- 채운 사본의 새 탭 열기와 로컬 제안 경로는 Win32 시험에 넣지 않았다(기존 양식 항목 채우기 시험이 같은 경로를 다룬다).
- 한글 2024 독립 비교, 빌드·실행 검증은 하지 않았다.

## R11 매크로와 업무 템플릿 경계 분리

### 사용자 동작

사용자가 보는 동작은 바뀌지 않는다. 업무 반복 치환 정의 창의 **열린 양식 사본 / 파일 사본 / 등록 양식 / 머리말·꼬리말 사본 / 기본 초안**과 정의에 연결한 양식이 모두 `business_template`의 경계 함수를 거친다. 매크로 파일의 기존 타입·함수는 이름·순서·위치를 바꾸지 않았고 기존 macro v1 정의 바이트는 그대로 읽고 쓴다.

### 경계 지점(커밋 하나에 하나)

| 커밋 | 경계 | 매크로 쪽 호출 지점 | 바꾼 파일 |
| --- | --- | --- | --- |
| `92c3a3559` | `form_link::hold_reviewed`, `form_link::storable` | `MacroStore::set_local_template`, 정의 해독 | `macro_store.rs`(가져오기 1줄·호출 2곳), 새 `business_template_link.rs` |
| `03c6b8494` | `form_link::inspect_candidate`, `form_link::open_linked` | 등록 양식 연결·원본 보기·사본 | `window.rs`(같은 분기 안 4곳) |
| `a712713e0` | `form_copy::replacement_form` | 열린 양식·파일·등록 양식 사본의 레시피 구성 | `window.rs`(7줄 → 3줄), 새 `business_template_copy.rs` |
| `67f8ef929` | `form_copy::open_source` | 열린 양식·파일 사본의 원본 열기 | `window.rs`(2곳) |
| `de3e77b17` | `drafts::review` | 기본 초안 검토·저장 | `window.rs`(초안 분기), 새 `business_template_drafts.rs` |

### 작성한 시험

| 시험 | 내용 |
| --- | --- |
| `business_template::tests::r11_business_templates_keep_their_own_workspace_snapshot_beside_macro_definitions` | 같은 프로필 폴더에서 매크로 정의 파일 바이트 보존, 업무별 목록, 이름·기관·종류 변경, 낡은 선택 거절, 스키마·업무 검증 |
| `business_template::tests::r11_macro_definition_links_a_form_only_through_the_form_link_boundary` | 정의의 양식 연결 스키마 2, 같은 바이트 교체 거절, 연결 해제 뒤 v1 바이트 복원 |
| `business_template::tests::r11_macro_definition_form_copy_is_built_through_the_form_copy_boundary` | 변수 이름·치환 정의 오류, 문자 그대로의 값, 사본 저장·재열기·원본 보존, 없는 문구, 원본 교체 거절 |
| `business_template::tests::r11_macro_library_drafts_are_reviewed_through_the_drafts_boundary` | 공문·계획 초안 검토 문구, 필수 변수 누락, HWPX 저장·재열기 |

기존 표적 `native_registered_business_form_reopens_and_rejects_changed_source`, `native_basic_drafts_review_save_and_reopen_hwpx`, `nr23_file_template_requires_approval_and_protects_the_bound_source_and_destination`, `macro_store_tests`의 양식 연결 시험이 바뀐 호출 지점을 함께 검사한다.

### 못 끝낸 것과 이유

- `macro_dialog.rs`·`macro_library_dialog.rs`는 `business_form::BasicDraft`·`BodyFormFields` 타입 경로를 그대로 쓴다. G088·N038 작업이 같은 파일을 확장하는 중이라 경로만 바꾸는 변경도 충돌 위험이 커서 미뤘다. 기능상 경계는 위 다섯 지점에서 이미 지난다.
- 매크로 재생 시험(`macro_replay.rs`, `preview.rs`의 시험 코드)은 `business_form::BusinessForm`을 직접 쓴다. 시험 코드라 그대로 두었다.
- 매크로 정의에 연결한 양식과 새 업무 템플릿 목록은 서로 다른 저장 파일이다. 둘을 합치거나 옮기는 이관은 하지 않았다.

## 통합 때 충돌할 수 있는 공유 파일

- `apps/editor-native/src/document_menu.rs`: `BusinessTemplates = 1960`(1960은 이 세션 사용), 업무 메뉴의 `MacroLibrary` 다음 줄.
- `apps/editor-native/src/window.rs`: `window_body_form_fields` 선언 다음 줄, `FileCommand`의 `FillBodyFormFields` 다음 줄, 명령 분기 두 곳(`FillBodyFormFields` 다음 줄), `independent_section_selection_menu`의 `FillBodyFormFields | …` 줄, 업무 반복 치환 정의의 `BasicDraft`·`CopyForm` 분기(약 9890–10090행).
- `apps/editor-native/src/macro_store.rs`: 가져오기 줄(11행), `set_local_template` 안 1줄, `decode_definitions`의 양식 연결 검사 1줄.
- `apps/editor-native/src/model_dialog.rs`: `confirm_body_form_copy` 바로 뒤.
- `apps/editor-native/src/profile_directory.rs`: `ProfileArea`의 `MacroDefinitions` 다음.
- `apps/editor-native/src/lib.rs`: `business_form` 다음 줄.
- `apps/editor-native/src/business_form_fields.rs`, `window_body_form_fields.rs`: 함수 추가.

## 2차

2026-12-01 · 통합 브랜치 `claude/native-integration-20261201`을 항목마다 먼저 합친 뒤 구현했다. 1차와 마찬가지로 빌드·시험·Windows 실행은 하지 않았고 시험은 작성만 했다. 1차 "못 끝낸 것"의 코드 항목 세 개를 처리했다.

### R11 매크로 대화상자의 타입 경로

| 커밋 | 내용 | 바꾼 파일 |
| --- | --- | --- |
| `efe3fe5eb` | 매크로 입력 창이 초안을 `business_template::drafts::BasicDraft`, 양식 항목을 `business_template::form_fields::{BodyFormFields, BodyFormSuggestionInput}`로 부른다 | `macro_dialog.rs`(6줄 경로만), 새 `business_template_fields.rs`, `business_template.rs` |
| `017c016ac` | 매크로 목록 창이 초안을 `business_template::drafts::BasicDraft`로 부른다 | `macro_library_dialog.rs`(2줄 경로만) |

두 파일은 nr23-recipes도 확장 중이어서 파일마다 직전에 통합 브랜치를 합치고 바로 커밋했다. 타입 자체는 같고 경로만 바뀌어 동작은 그대로다. 이제 매크로 쪽 제품 코드에서 `business_form`을 직접 부르는 곳은 없다. 시험 코드(`macro_replay.rs`, `preview.rs`)의 `business_form::BusinessForm`은 1차처럼 그대로 두었다.

### R11 정의에 연결한 양식과 업무 템플릿 목록의 이관

커밋 `b87d29815`. 사용자는 **업무 → 기관 양식 업무 템플릿... → 매크로 정의 양식 가져오기…**에서 현재 업무의 매크로 정의 가운데 양식을 연결한 것과 각 결과를 본다.

- 가져올 수 있음: `{{항목}}`이 있고 연결한 뒤 바뀌지 않은 양식. 정의 이름·기관 없음·기타 종류로 추가한다.
- 건너뜀: 자리표식이 없는 양식(정의의 등록 양식으로만 계속 사용), 같은 이름의 다른 템플릿, 이미 같은 파일로 등록된 이름, 바뀐 파일, 없는 파일, 읽을 수 없는 파일, 템플릿 이름으로 쓸 수 없는 정의 이름.
- **예(합치기)**: 목록에 한 번에 추가한다. 매크로 정의 파일은 쓰지 않는다.
- **아니요(옮기기)**: 정의 파일을 바이트 그대로 업무 템플릿 폴더의 `business-templates-<업무 ID>.macro-definitions-backup-<번호>.json`에 먼저 보관하고, 목록에 추가한 뒤 가져온 정의의 연결만 해제한다. 그사이 바뀐 정의는 연결을 유지하고 알림에 이름을 남긴다. 이전 백업은 덮어쓰지 않고 번호를 늘린다.
- **취소**: 아무것도 바꾸지 않는다.

미리 본 정의 목록이 적용 직전에 바뀌었으면 합치기·옮기기 모두 통째로 거절하고 사본도 만들지 않는다. 양식 파일은 연결이 게시될 때까지 잡아 둔다.

바꾼 파일: 새 `business_template_migration.rs`, `business_template_store.rs`(`register_all`, 오류 두 종류, 모듈 안 접근자), `business_template.rs`, `business_template_dialog.rs`(단추 713), `window_business_templates.rs`, `.dosa/business_template.md`. 매크로 파일은 고치지 않았고 기존 `MacroStore::list`·`set_local_template`만 부른다.

시험(작성만):

| 시험 | 내용 |
| --- | --- |
| `business_template::tests::r11_macro_definition_forms_merge_into_templates_without_writing_definitions` | 가져오기·자리표식 없음·바뀐 파일·이름 충돌·연결 없는 정의의 구분, 합치기 뒤 정의 파일 바이트와 연결 보존, 재실행 무추가, 미리 본 뒤 정의 변경 거절 |
| `business_template::tests::r11_macro_definition_forms_move_after_keeping_a_copy_of_the_definition_file` | 옮기기의 바이트 사본, 가져온 정의만 연결 해제, 다른 정의 유지, 재실행 무사본, 미리 본 뒤 변경 시 사본·해제 없음 |

### N040 새 탭 열기와 로컬 제안의 Win32 시험

커밋 `5bfd3e903`. `window_business_templates_test.rs`에 실제 메뉴 시험 두 개를 추가했다(`native-isolated-desktop-tests`, `#[ignore]`).

| 시험 | 내용 |
| --- | --- |
| `native_business_template_fills_into_an_untitled_tab_in_both_formats` | HWP·HWPX에서 **채워서 새 탭에 열기**의 검토 취소 무출력, 승인 뒤 제목 없는 같은 형식 탭·알림의 결과 지문, 저장 대화상자 미호출, 새 탭 저장·재열기 본문, 원래 미저장 탭과 원본 보존 |
| `native_business_template_suggests_a_blank_narrative_field_through_the_local_review` (`model-loopback-tests`도 필요) | 템플릿 입력 창의 미리 채운 기본값, 빈 서술형 항목의 로컬 제안 요청(메모·모델·전송 확인), 전송 문구에 항목 이름과 메모만 있음, 모의 응답 뒤 기존 양식 검토의 제안 문구, 같은 형식 사본 저장·재열기, 대기 요청 정리, 원래 탭과 원본 보존 |

시험 보조 함수 `run`을 `drive_steps`로 일반화했다. 1차 시험 `native_business_template_registers_prefills_reviews_and_saves_both_formats`의 동작은 같다.

### 2차 뒤 남은 것

- **외부 자료 필요**: 실제 기관 공식 양식 원본과 사용 조건. 받으면 등록·채우기·검토를 그 양식으로 검수한다.
- **외부 환경 필요**: 기관 전자결재 연동과 공식 보존소 제출, 한글 2024 독립 비교, 실제 로컬 모델 공급자.
- 합본 빌드에서 1·2차 시험 실행.

### 2차 ID별 상태

- N040: 부분. 로컬에서 만들 수 있는 흐름과 시험은 모두 작성했다. 남은 것은 외부 자료·환경과 실행 검증이다.
- R11: 구현 완료(미검증). 매크로 제품 코드는 업무 템플릿 경계만 부르고, 정의에 연결한 양식을 목록으로 합치거나 옮기는 경로가 있다.

### 2차 공유 파일

`macro_dialog.rs`(가져오기 줄과 `BasicDraft` 경로 5곳), `macro_library_dialog.rs`(`MacroLibraryAction::BasicDraft` 변형의 타입 경로, 초안 단추 분기의 `use` 한 줄). 그 밖의 변경은 이 세션의 새 파일 안에 있다.

## 3차 · A001·A031 검증 표적과 N040 로컬 범위

2026-12-01 · 통합 브랜치 `7b9ea39ba`를 합친 뒤 작성했다. 빌드·시험은 실행하지 않았다. 기존 표적(`a001_openai_menu_…`, `a001_approved_body_draft_…`, `a031_a032_new_table_and_cell_roundtrip_from_the_win32_menu`, `native_openai_a031_blank_table_menu`)은 모두 격리 Win32 데스크톱이 있어야 돌아서, 통합 실행이 확인할 수 있는 비GUI 표적을 ID 이름으로 추가했다. 기존 시험 이름은 바꾸지 않았다.

| ID | 커밋 | 시험(합본 빌드 표적) | 확인하는 완료 기준 |
| --- | --- | --- | --- |
| A001 | `d242ed18f` | `tests/a001_new_document.rs`의 `a001_new_document_is_blank_at_its_first_revision_and_reopens_in_both_formats`, `a001_new_document_defaults_set_paper_and_fonts_and_reopen_in_both_formats`, `a001_failed_new_document_preparation_returns_no_document_and_keeps_others`; `host::a001_tests::a001_failed_new_document_preparation_registers_no_host_session` | 새 문서의 리비전 0·빈 본문·A4·Undo 없음, 첫 편집 리비전과 낡은 버전, 용지·글꼴 기본값과 각각 따로 쓰기, HWP·HWPX 인코딩·새 파일 저장·재열기, 준비 실패 시 호스트 문서·파일 목록 불변과 다음 새 문서 정상 |
| A031 | `7492ff1dc` | `tests/a031_new_table.rs`의 `a031_new_table_keeps_its_structure_and_page_in_both_formats`, `a031_new_table_cell_ranges_take_only_exact_in_cell_text_in_both_formats`, `a031_default_width_table_on_the_first_page_reopens_in_both_formats` | 자연 쪽 경계 뒤 2×3·80mm 표가 둘째 쪽에만 있고 셀 영역이 표 안에서 행·열 순서를 지킴, 열 너비 합, 낡은 리비전·셀 밖·문자 중간·표 밖 범위 거절과 정확한 셀 교체, 두 형식 저장·재열기, Undo/Redo, 기본 너비 표 |
| N040 | `41729ebcf` | `business_template::tests::n040_approval_block_table_form_fills_and_saves_in_both_formats`, `n040_narrative_suggestion_request_carries_only_blank_names_and_the_memo`, `n040_filled_form_and_attachments_travel_in_a_verified_review_bundle_and_archive` | 결재란(기안·검토·결재) 표 양식의 기본값 채우기·검토·사본, 서술형 제안 요청에 항목 이름과 메모만 담기와 응답 검사, 채운 사본·붙임의 검토 묶음 저장·검증·열기·해시 보관 |

N040 가운데 실제 기관 양식이 있어야 하는 것: 기관이 배포한 공문·결재 양식 원본과 사용 조건, 그 양식의 실제 항목·서식으로 한 등록·채우기·검토, 기관 전자결재 연동과 공식 보존소 제출, 한글 2024 비교. 위 결재란 시험은 이 저장소에서 만든 연습용 양식이다.

## 4차 · G089 기본 초안의 AI Agent 연결

2026-12-01 · 통합 브랜치 `963dd78f1`을 합친 뒤 구현했다(커밋 `331a432aa`). 빌드·시험은 실행하지 않았다.

**AI → OpenAI 공문·계획·결과 보고 기본 초안 채우기…**(메뉴 ID 2310)는 표가 없는 빈 본문 문단의 처음에 캐럿이 있을 때만 시작한다. 초안 종류는 사용자가 고르고, 전송 확인 창에서 사실을 직접 입력·검토한다. 모델에는 초안 종류·항목 이름·그 사실만 보내며 문서 본문·파일·업무 이름은 보내지 않는다. 모델은 `fill_basic_draft` 엄격 도구 한 번으로 항목 값만 돌려준다. 응답은 항목이 정확히 일치하는 문자열이어야 하고, 필수 항목 비움·줄바꿈·제어·방향 문자·길이 초과·붙임 제목 규칙 위반은 버린다. 같은 형식 사본에 넣고 저장 형식으로 다시 열어 두 문단과 뒤 문단을 확인한 뒤, 추가할 두 문단을 구조 단위(본문 문단 추가)로 승인 창에 보여 준다. 승인 뒤 문서·탭·캐럿·리비전·편집 잠금을 다시 확인하고 한 번의 붙여넣기로 넣어 실행 취소 한 번으로 되돌린다. 넣은 뒤 결과가 다르면 그 편집을 되돌리고 오류를 알린다.

| 구분 | 파일 |
| --- | --- |
| 라이브러리(도구 정의·전송 문구·응답 검사·사본 검증·적용) | `business_template_draft_agent.rs` (`business_template::draft_agent`) |
| 창 흐름 | `window_basic_draft_agent.rs`(`window_agent_loop.rs`의 하위 모듈, 대기 요청 칸·차례 판별·완료 분기 각 1–2줄), `preview_agent_basic_draft.rs`, `document_menu.rs`·`window_menu_dispatch.rs` 각 1–2줄 |

시험(작성만): `tests/g089_agent_basic_draft.rs`의 `g089_agent_tool_payload_and_reply_keep_to_the_draft_fields`, `g089_agent_fills_reviews_and_inserts_one_undoable_draft_in_both_formats`, `g089_agent_refuses_stale_versions_moved_targets_and_failed_turns_in_both_formats`, `g089_agent_accepts_a_plan_from_an_injected_turn_port`(주입한 엄격 도구 포트와 일반 턴 포트), 실행 파일의 `window_basic_draft_agent::tests::g089_agent_review_lists_each_inserted_paragraph_as_a_structure_unit`. 실제 OpenAI 계정 호출과 Win32 메뉴 시험은 하지 않았다. 로컬 모델(127.0.0.1)은 엄격 도구 호출을 지원하지 않아 창 메뉴는 OpenAI만 쓰고, 같은 JSON을 돌려주는 일반 턴 포트는 라이브러리에서 받아들인다.

## 5차 · G089 통합 뒤 확인과 Win32 창 시험

2026-12-02 · 통합 브랜치 `222229d42`를 합친 뒤 작성했다(커밋 `ccfa4a259`). 빌드·시험은 실행하지 않았다.

합친 뒤 확인: `window_agent_loop.rs`에서 이 세션의 `draft_request`는 nr11-gallery의 `transfer_request` 옆에 그대로 있고, 바쁨 확인(`agent_loop_busy`)·차례 판별(`is_agent_loop_turn`)·완료 분기(`continue_agent_loop`) 세 곳 모두 두 요청을 따로 본다. `window_basic_draft_agent.rs`가 쓰는 `model_launch::strict_turn_port`(G131 도구 지원 확인 추가)와 나머지 호출 모양도 바뀌지 않아 고친 코드는 없다.

Win32 시험(작성만): `window_basic_draft_agent_window_test.rs`의 `g089_agent_window_fills_declines_approves_and_undoes_a_basic_letter_in_both_formats`(`window_model_agent_test.rs`에 모듈 선언 3줄). 격리 데스크톱에서 HWP·HWPX마다 메뉴 2310을 두 번 실행한다. 초안 종류 창에 「공문」, 전송 확인 창은 공용 검토 구동기로 넘기고, 모델 응답은 로컬 OpenAI 루프백 한 번이다. 보낸 요청이 초안 종류·항목 이름·사실만 담고 도구 정의가 `fill_basic_draft`와 같으며 뒤 문단·파일 이름이 없는지 본다. 첫 번째 구조 검토(제목 「AI 본문 변경 확인」, 본문 문단 추가 두 줄)는 거절해 문서가 그대로인지, 두 번째는 승인해 리비전이 하나 오르고 안내 문단·채운 공문·뒤 문단이 되는지 본다. 사본 저장 뒤 다시 열어 같은지, 실행 취소 한 번으로 빈 문단과 뒤 문단만 남는지, 연 원본 파일이 그대로인지 확인한다. 데스크톱 클로저는 일반 함수로 바뀌는 형태이고 공용 `ModalWatchdog`을 쓴다. 전송 사실은 창이 채워 주는 항목 이름 틀 그대로이며, 실제 OpenAI 계정 호출은 하지 않았다.

## 교차 검토 · nr23-recipes 시험 (2026-12-02)

통합 브랜치 `0d1c87e2d`를 합친 뒤(빨리감기) nr23-recipes(`claude/nr23-recipes-8cd1e0`)가 오늘 더한 시험을 현재 제품 코드와 맞춰 읽었다. 빌드·시험은 실행하지 않았다. 메서드 이름·시그니처·가시성, 오류 변형과 그 경로, 메뉴 니모닉·이름(병합된 `document_menu.rs` 기준), 두 호스트 사이의 `DocumentVersion` 비교, 변수를 잡는 Win32 클로저, 감시기 유무, 기능 게이트를 봤다.

| 시험 | 판단 |
| --- | --- |
| `document_menu.rs` `g012_top_level_menus_have_distinct_keyboard_mnemonics_and_named_items` | 맞음. 최상위 5개(F·E·V·W·A) 니모닉이 하나씩이고 겹치지 않으며, 탭 뒤 단축키 글이 빈 항목이 없다. |
| `window_tabs_test.rs` `g012_file_menu_shortcut_labels_reach_the_file_commands_of_their_items` | 맞음. 8개 항목 이름의 단축키가 `file_shortcut`의 분기와 같다. 클로저는 변수를 잡지 않는다. |
| `workspace_dialog.rs` `g014_workspace_split_is_reached_moved_and_saved_from_the_keyboard` | 맞음. 채팅 목록 다음 탭 정지가 분할선이고, `DLGC_WANTARROWS`·위아래 한 칸·Home(몫 0 저장)·리비전 그대로가 `workspace_folder_split.rs`와 맞다. 감시기를 쓴다. |
| `window_tabs_test.rs` `g018_table_commands_without_a_cell_are_greyed_and_refused_without_a_change` | 맞음. 7개 명령이 편집 메뉴에 있고 표 셀이 없으면 흐리며, 메뉴 분기에 사용 가능 검사가 없어 각자의 거절 문장(문자 그대로 일치)을 남긴다. 대화상자를 열지 않는다. |
| `tests/native_g018_agent_refusal.rs` 5개, `native_n031_agent_loop.rs`·`native_r10_agent_context.rs`의 바뀐 기대 | 맞음(하위 에이전트 검토, `agent_loop.rs`의 미적용 전 `UnknownAction`→`Unsupported` 경로는 직접 확인). |
| `tests/native_g087_agent_recipe.rs` 5개 | 맞음(하위 에이전트 검토). 판정 순서 UnknownRecipe→VariableMismatch→InvalidText→Recipe, 개수 34>32, 응답 16KB 한도 모두 제품과 같다. |
| `window_agent_recipe_test.rs` `g087_agent_window_menu_reruns_a_saved_recipe_through_its_review_and_undo_in_both_formats`, `g018_agent_window_refusals_show_no_success_and_change_nothing` | 맞음. 대화상자 제목 6개, `NOT_RUN`·승인 알림, `RecipeAgentEnd::describe`, `presented_answer`, 실행 기록 요약의 시작 문장, `RunEnd::describe`(`&'static str`)가 제품과 같다. 모듈은 `model-loopback-tests`로 막혀 있고 클로저는 `desktop`만 받는다. 감시기를 쓴다. |

고친 시험: 없음. 시험 16개와 기존 시험 두 곳의 바뀐 기대를 읽었다.

의심되는 제품 결함(제품 코드는 고치지 않음): `agent_recipe::decode_recipe_reply`와 `agent_context::decode_action`은 응답을 바로 serde 구조체로 읽는다. serde는 구조체를 위치 배열로도 받으므로 `["unsupported",null,null,"이유"]` 같은 배열 응답이 "JSON 객체 하나만" 받는다는 주석과 달리 통과할 수 있다(`macro_store.rs`의 내보내기 가져오기는 같은 이유로 객체인지 따로 본다). 영향은 작다. 고른 정의는 여전히 요청에 실린 것이어야 하고 검토·승인을 지난다. 고치려면 먼저 `Map<String, Value>`로 읽어 객체인지 확인한다. 이를 드러내는 시험은 아직 없다.

## 6차 · G089 거절 알림이 보이지 않던 결함 수정 (2026-12-02)

nr23-recipes 교차 검토(`7bfa34e25`)가 찾은 제품 결함을 통합 `5fc5af67d`를 합친 뒤 고쳤다(커밋 `843e77227`). 빌드·시험은 실행하지 않았다.

`window_basic_draft_agent.rs`의 거절 세 곳이 `self.preview.borrow()`를 쥔 채 `set_notice`를 불렀다. 69행과 202행은 `match` 대상의 임시값이 갈래 끝까지 살고, 74행은 `preview` 바인딩이 살아 있었다. `set_notice`는 `try_borrow_mut`가 실패하면 아무것도 하지 않으므로(`window.rs`) 이 거절들은 알림 없이 끝났다. 세 곳 모두 결과를 먼저 `let`에 받아 빌림을 끝낸 뒤 알린다. 같은 파일의 다른 빌림(`if` 조건, `current` 클로저 꼬리, `let` 문)은 알림 전에 이미 풀려 있다.

Win32 시험(작성만): `window_basic_draft_agent_window_test.rs`의 `g089_agent_window_refusals_before_sending_show_their_notices_in_both_formats`. HWP·HWPX마다 글이 있는 문단 처음의 캐럿과 글자 선택으로 메뉴 2310을 실행해, 각 거절 알림이 그대로 보이고 대화상자가 열리지 않으며 요청이 없고 리비전과 원본 파일이 그대로인지 본다. 응답 뒤 사본 준비가 실패하는 세 번째 거절은 응답 처리기가 바로 앞에서 같은 리비전·캐럿으로 통과시킨 대상 검사를 되풀이하므로, 보통 문서로는 창에서 일으킬 방법이 없어 읽어서만 확인했다.

## 교차 검토 2 · nr18-selection 12-02 커밋 (2026-12-02)

통합 `8d35ffcbf`를 합친 뒤(빨리감기) nr18-selection이 12-02 0시 이후 올린 커밋을 합친 코드와 맞춰 읽었다. 빌드·시험은 실행하지 않았다. 이름·시그니처, 오류 변형, `set_notice`·모달 호출을 가로지르는 빌림, 변수를 잡는 Win32 클로저, 감시기, 실행 취소 뒤 `DocumentVersion`(새 리비전), 메뉴 ID를 봤다.

| 대상 | 판단 |
| --- | --- |
| `window_agent_table_geometry_test.rs`의 `g047_…`, `g048_…`, `g049_agent_window_…_decline_approve_and_undo` (`1d8799669`, `734810808`, `b0b548002`) | 맞음. 메뉴 1976–1978과 ID 표, 도구 이름, 세 고정 요청 문구, `OpenAI 열 너비(mm) 제안` 제목, HWP 거절 문장(`ProtectedRange`, `AGENT_COLUMN_WIDTH_HWPX_ONLY`)이 제품과 같다. 선택 키는 `equal_table_sizes_target`의 조건(교차 축이 0부터)에 맞는다. 사본 저장은 `saved_version`만 바꾸므로 승인 뒤 리비전 +1이 맞고, 실행 취소 뒤에는 리비전 대신 저장한 크기를 비교한다. 데스크톱 함수는 일반 함수이고 감시기를 쓴다. 모듈은 `model-loopback-tests`로 막혀 있다. |
| `agent_review/table_geometry_tests.rs`의 G047·G048·G049 도구 계약 3개와 흐름 3개 (`322bbe5e1`, `1d8799669`에서 공용 고정물로 옮김) | 맞음. 실행 취소는 돌려받은 버전으로 읽고, `PageLayout`에는 버전이 없어 되돌린 배치 비교가 성립한다. `a781418b9`의 `supports_strict_tool` 기본값 변경은 `StrictTurnPort`만 묻기 때문에 이 시험의 주입 포트에는 닿지 않는다. 고정물(`tests/support/table_geometry_fixture.rs`)의 엔진 호출과 `zip`·`roxmltree` 의존성도 있다. |
| `tests/g044_table_protection.rs` 고침 (`62c94ac5a`) | 맞음. `rhwp.rs`의 `collect_table_cells`가 `cell_protect()`인 병합 셀을 건너뛰므로 병합 영역이 비고 일반 셀 6개만 남는다. 보호 없는 대조 문서는 그대로 `[(0, 0)]`이다. |
| 제품 변경: G049 연결(`322bbe5e1`), G048 HWP 입력 전 거절(`734810808`) | 메뉴·분기·라우터·도구가 이어져 있고, 거절은 빌림을 끝낸 뒤 알린다. |

시험 9개, 시험 고침 1개, 제품 변경 2개를 읽었다. 고친 시험: 없음. 의심되는 제품 결함: 없음.

## 7차 · N040 기관 양식 채우기의 AI Agent 연결 (2026-12-02)

통합 `eab55fb02`를 합친 뒤 구현했다(커밋 `fb56f99c0` 라이브러리·통합 시험, `2f9368772` 창 메뉴·창 시험). 빌드·시험은 실행하지 않았다. 양식은 모두 이 저장소에서 만든 합성 양식이고, 실제 기관 양식 원본 수집·대조는 외부 자료가 필요한 후속으로 남긴다.

**AI → AI로 열린 문서의 기관 양식 항목 채우기(OpenAI·로컬)…**(메뉴 ID 2320)는 열린 문서의 `{{항목}}`·`{{본문:항목}}` 자리표식을 기존 양식 규칙 그대로 찾는다(본문, 직접 평면 표, 병합 셀, 두 문단 셀, 직접 머리말·꼬리말). 찾기 코드는 `business_form_fields.rs`의 `discover`로 떼어 템플릿 파일 경로와 함께 쓴다(동작은 같다). 편집 잠금이 있으면 읽기 전에 거절한다. 전송 확인 창에서 사람이 사실을 입력·검토하고, 모델에는 항목 이름·단답/서술 구분·그 사실만 보낸다. OpenAI는 항목마다 문자열 하나인 엄격 도구 `fill_form_fields`로, 로컬 모델(127.0.0.1)은 같은 JSON 객체를 글로 답한다. 응답은 항목과 정확히 같은 키의 JSON 객체 하나여야 하며(위치 배열 거절), 값은 한 줄 180자·자리표식 없음·방향 제어 문자 없음이어야 한다. 같은 형식 사본에 채우고 저장·재열기한 뒤 모든 양식 문단과 표 격자·머리말 소유를 다시 확인하고, 바뀌는 문단마다 구조 단위(본문 문단·표 셀·머리말/꼬리말 변경)로 승인 창에 보인다. 승인 뒤 탭·리비전·캐럿·업무(디렉터리, 활성 업무, 리비전)를 다시 확인하고, 엔진의 새 묶음 편집 `fill_form_markers`로 본문·셀·병합 셀·머리말 치환을 체크포인트 하나에서 한 리비전·한 실행 취소로 넣는다. 치환 하나라도 실패하면 체크포인트로 되돌려 리비전·기록이 그대로이고, 넣은 뒤 다시 읽은 결과가 다르면 바로 실행 취소한다.

| 구분 | 파일 |
| --- | --- |
| 엔진 묶음 편집 | `domain/services/form_fill_edits.rs`(편집 서비스 하위 모듈), `host_form_fill.rs`, `jueony_form_fill.rs`(각 허브에 모듈 선언 2–3줄) |
| 라이브러리 Agent | `business_form_agent.rs`(`business_form::agent`, Windows 전용) |
| 창 흐름 | `window_form_agent.rs`(`window_agent_loop.rs` 하위 모듈, 대기 요청 칸·바쁨·차례·완료 분기 각 1–2줄), `preview_agent_form_fill.rs`, `document_menu.rs`·`window_menu_dispatch.rs` 각 1–3줄 |

시험(작성만):
- `tests/n040_agent_form_fill.rs`: `n040_agent_tool_payload_and_reply_keep_to_the_form_fields`, `n040_agent_fills_body_table_merged_two_paragraph_and_story_forms_through_one_undo_in_both_formats`, `n040_agent_refuses_failed_turns_stale_reviews_and_locks_and_keeps_the_original_in_both_formats`(주입한 엄격 도구 포트), `n040_agent_local_loopback_model_fills_the_form_over_127_0_0_1_in_both_formats`(127.0.0.1 합성 chat completions 서버, `#[ignore]`).
- `src/window_form_agent_window_test.rs`(`window_model_agent_test.rs`에 선언 3줄, `model-loopback-tests`): `n040_agent_window_fills_declines_approves_and_undoes_a_form_in_both_formats`, `n040_agent_window_refuses_a_locked_form_and_a_workspace_change_in_both_formats`(OpenAI 루프백, 공용 감시기, 일반 함수 데스크톱 클로저). 검토 창 구동 도우미는 G089 창 시험의 것을 `pub(super)`로 열어 같이 쓴다.

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --test n040_agent_form_fill -- --include-ignored
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --features "native-isolated-desktop-tests model-loopback-tests" --bin jueony-editor-native n040_agent_window -- --ignored --test-threads=1
```

남은 것: 실행은 캐럿이 본문에 있을 때만 한다(선택·표 셀·머리말 편집 중이면 안내만). 로컬 모델 경로는 창 시험이 없고 통합 시험 하나만 있다. 실제 기관 공문·결재 양식 원본과 그 항목으로 한 채우기·한글 2024 비교는 외부 자료가 필요하다.

## 8차 · N040 교차 검토 결함 두 가지 수정 (2026-12-02)

nr23-recipes 교차 검토가 찾은 제품 결함 두 가지를 통합 `08778d679`를 합친 뒤 고쳤다(커밋 `0c1cb5560`, 대응표 `562a60bf4`). 빌드·시험은 실행하지 않았다.

1. **정책 확인 오류 구분.** `check_document_edit_policy`는 오래된 버전이면 `StaleVersion`, 편집 잠금이면 `ProtectedDocument`를 돌려준다. 전에는 어떤 오류든 잠금 안내를 냈다. 이제 `ProtectedDocument`만 잠금, `StaleVersion`·`DocumentNotFound`는 "문서가 바뀌었다"(`ChangedContext`), 그 밖의 채우기 실패는 확인 실패(`Readback`)로 알린다. 양식 읽기(`capture`)와 적용(`apply`)이 같은 구분을 쓴다.
2. **다시 읽기 확인을 체크포인트 안으로.** 전에는 적용 뒤 다시 읽어 다르면 `undo`를 불러, 호출자가 받은 적 없는 리비전으로 가고 채운 내용이 다시 실행 기록에 남았다. 이제 엔진 묶음 편집 `fill_form_markers`가 치환 뒤 기록하기 전에 같은 체크포인트 안에서 양식을 다시 읽고(본문 문단 전체, 직접 평면 표 양식, 직접 머리말·꼬리말 양식 중 하나), 승인 쪽 확인이 거절하면 체크포인트로 되돌린다. 그러면 새 리비전·기록 항목이 생기지 않고 실행 취소·다시 실행 기록도 그대로다(`record_projected_change`와 같은 계약). 검토 사본도 같은 경로로 채운다.

시험(작성만): 단위 시험 `business_form::fields::agent::tests::n040_agent_read_back_mismatch_keeps_the_revision_history_and_bytes_in_both_formats`(검토가 다른 글을 기대하게 바꿔 적용 → `Readback`, 리비전·인코딩 바이트 그대로, 실행 취소·다시 실행 없음, 같은 검토로는 한 번 적용), `n040_agent_stale_policy_check_reports_a_changed_document_not_a_lock`. 통합 시험 `n040_agent_refuses_failed_turns_stale_reviews_and_locks_and_keeps_the_original_in_both_formats`에 오래된 리비전의 `capture`·`apply`가 잠금이 아니라 `ChangedContext`이고 안내에 "잠금"이 없음을 더했다.

대응표: 새 규칙 `app-form-agent`가 N040 Agent 원본(`business_form_agent.rs`, `domain/services/form_fill_edits.rs`, `host_form_fill.rs`, `jueony_form_fill.rs`, `preview_agent_form_fill.rs`, `window_form_agent.rs`, `window_form_agent_window_test.rs`)을 `app-unit-business-forms`·`app-unit-agent-review`·`app-unit-editing-core`·`app-it-agent-context`에 연결한다. 이 가운데 `host_form_fill.rs`·`jueony_form_fill.rs`는 전에는 어느 규칙에도 맞지 않았다. 새 시험 파일은 없고 `n040_agent_form_fill`은 이미 `app-it-agent-context`에 있다. JSON은 PowerShell로 읽어 형식만 확인했다.

## 9차 · N040 병합 셀 양식 검토 사본 실패 수정 (2026-12-02)

25차 통합 회귀(`f44063f2a`)에서 `n040_agent_fills_body_table_merged_two_paragraph_and_story_forms_through_one_undo_in_both_formats`가 본문 두 형식 뒤 `merged hwp`의 `stage`(시험 321행)에서 `Readback`으로 실패했다. 통합 `9fb808af2`를 합친 뒤 제품 코드를 고쳤다(커밋 `eb0f42f9f`). 빌드·시험은 실행하지 않았다.

원인: 검토 사본을 저장·재열기한 문서를 채우기 전 사본의 표·머리말 양식과 `preserves_structure`로 비교했다. 이 비교에는 자원 상태(HWP 추가 스트림, HWPX 보조 항목, DocInfo)가 들어가는데, 글이 바뀐 문서를 저장하면 미리보기 글 같은 스트림을 다시 쓰므로 표·머리말 양식에서는 늘 달라진다. 본문만 있는 양식은 글만 비교해 통과했고, 첫 표 양식인 병합 셀 HWP에서 처음 실패한 것과 맞는다. 셀 주소·병합 스팬·문단 수 쪽의 차이는 아니었다. 템플릿 경로(`BodyFormFields::preview`)는 저장본을 `same_grid`·`same_story_owners`와 행으로만 확인하고, 구조 전체 비교는 같은 문서의 편집 전후에만 쓴다.

수정: 저장·재열기본은 행과 표 격자·머리말 소유만 비교한다(`persisted_rows`, 기존 `same_owners`). 같은 문서 안의 구조 비교는 그대로다. `0c1cb5560`의 체크포인트 안 다시 읽기도 같은 문서 안에서 비교하므로 템플릿 경로와 같은 판정을 한다. 시험은 고치지 않았다. 같은 시험이 병합 셀·두 문단 셀·머리말 양식을 두 형식으로 다시 확인한다.
