# 업무별 기관 양식 템플릿

## 자기 계약과 사용 계약

`BusinessTemplateStore`는 호출자가 넘긴 프로필 폴더에서 업무마다 `business-templates-<업무 ID>.json` 하나를 읽고 쓴다. 템플릿 하나는 이름, 기관, 문서 종류, 등록한 HWP·HWPX 양식 파일의 위치·바이트 지문·세대, 그 양식에서 찾은 `{{항목}}`·`{{본문:항목}}` 목록과 다시 쓸 기관 기본값을 담는다. 양식 파일은 복사하지 않는다. [저장소](../src/business_template_store.rs) · [검토표](../src/business_template_review.rs) · [합성 시료](../src/business_template_sample.rs) · [모듈 경계](../src/business_template.rs)

`InspectedForm::open`은 후보 파일을 고치지 않고 읽어 항목을 찾는다. `register`와 `relink`는 그 파일을 잡고 있는 동안에만 목록을 게시한다. `save_defaults`·`relabel`·`relink`·`remove`는 목록을 읽었을 때의 항목과 저장 파일 지문이 그대로일 때만 적용하고, 달라졌으면 `ChangedTemplate`으로 거절한다. 기본값은 일반 항목에만 둘 수 있고 서술형 항목, 양식에 없는 항목, 자리표식이 든 값은 `InvalidDefault`로 거절한다.

`BusinessTemplate::open_form`은 등록한 파일의 신원·바이트·항목 목록이 모두 같을 때만 입력 가능한 양식을 돌려준다. 같은 바이트의 다른 파일, 고친 파일은 `ChangedForm`, 없는 파일은 `MissingForm`, 항목 목록이 달라진 경우는 `ChangedFields`다. 이때는 양식을 다시 연결해야 한다.

`TemplateReviewSheet::build`는 검토 화면에 보일 두 글을 만든다. 왼쪽은 템플릿·기관·종류·원본 파일·저장 형식·결과 지문, 항목별 값과 출처(기본값·기본값 수정·직접 입력), 양식 검사 결과와 입력 전 양식이다. 오른쪽은 사본에 저장될 본문이다. 빈 값, 양식에 없는 항목, 남은 자리표식, 반영되지 않은 입력은 `blocking`에 들어가며 호출자는 승인 창을 열지 않는다. 결과 지문은 저장 형식과 채운 본문의 SHA-256이라서 같은 템플릿과 값으로 다시 채우면 같다.

`synthetic_official_letter`와 `save_synthetic_official_letter`는 연습용 합성 공문 양식을 만든다. 첫 줄에 실제 기관 서식이 아님을 적는다. 저장소에는 실제 기관의 공식 양식 원본이 없다.

## 창 흐름

**업무 → 기관 양식 업무 템플릿...**은 현재 업무의 템플릿 목록을 연다. [목록·기본값 입력 창](../src/business_template_dialog.rs) · [창 흐름](../src/window_business_templates.rs)

| 선택 | 동작 |
| --- | --- |
| 새 양식 등록 | 파일 선택 → 이름·기관·종류 입력 → 항목 목록 확인 → 등록 |
| 채워서 사본 저장 / 새 탭에 열기 | 기본값이 채워진 항목 입력 → 검토표 승인 → 같은 형식의 새 파일 저장 또는 제목 없는 탭 |
| 기관 기본값 편집 | 일반 항목의 `항목=값` 줄 편집. 비운 항목은 저장하지 않음 |
| 등록 원본 읽기 전용 열기 | 등록한 바이트 그대로 읽기 전용 탭 |
| 양식 다시 연결 | 새 파일 확인 뒤 연결 교체. 새 양식에 없는 항목의 기본값은 버림 |
| 이름·기관·종류 / 템플릿 삭제 | 확인 뒤 목록만 변경. 양식 파일은 그대로 둠 |
| 합성 연습 양식 만들기 | 새 HWPX 연습 양식을 저장한 뒤 등록으로 이어짐 |
| 매크로 정의 양식 가져오기 | 정의에 연결한 양식의 가져오기 결과 확인 → 합치기 또는 옮기기 |

목록을 연 뒤 업무나 문서 탭이 바뀌면 동작을 멈춘다. 사본을 저장한 뒤 이번 입력이 기본값을 바꾸면(첫 사용이면 일반 항목 전체) 기본값 저장을 한 번 묻는다. 빈 서술형 항목의 로컬 제안은 기존 **기관 양식 항목 채우기**의 검토·저장으로 이어진다.

## 매크로와의 경계

반복 작업 매크로는 정의·기록·재생을 `macro_store`·`macro_replay`에 둔다. 양식 파일과 업무 양식에 관한 판단은 이 모듈의 경계 함수만 거친다. 매크로 파일의 기존 타입과 함수 이름은 그대로 두고 호출 지점만 바꿨다.

| 경계 | 매크로 쪽 호출 지점 | 경계 함수 |
| --- | --- | --- |
| 정의에 연결한 양식 파일 고정·저장 가능 여부 | `MacroStore::set_local_template`, 정의 목록 해독 | `form_link::hold_reviewed`, `form_link::storable` |
| 등록 양식 후보 읽기·연결 파일 열기 | 업무 반복 치환 정의의 **등록 양식** 관리·사본 | `form_link::inspect_candidate`, `form_link::open_linked` |
| 정의의 찾을·바꿀 템플릿으로 양식 사본 만들기 | **열린 양식 사본**·**파일 사본**·**등록 양식** | `form_copy::replacement_form` |
| 한 번 쓰는 양식 원본 열기 | **열린 양식 사본**·**파일 사본** | `form_copy::open_source` |
| 연습용 기본 초안 검토 | **공문·계획·결과 보고 기본 초안** | `drafts::review` |

[양식 연결](../src/business_template_link.rs) · [양식 사본](../src/business_template_copy.rs) · [기본 초안](../src/business_template_drafts.rs)

매크로 입력 창(`macro_dialog.rs`)과 목록 창(`macro_library_dialog.rs`)은 초안과 양식 항목 타입을 `business_template::drafts`·`business_template::form_fields`로 부른다.

### 정의에 연결한 양식의 이관

`MacroFormImport::preview`는 현재 업무의 매크로 정의 가운데 양식을 연결한 것을 모두 읽어 결과를 나눈다. `{{항목}}`이 있고 연결한 뒤 바뀌지 않은 양식만 가져올 수 있다. 자리표식이 없는 양식은 정의의 등록 양식으로만 남고, 같은 이름의 다른 템플릿·바뀐 파일·없는 파일·쓸 수 없는 이름은 건너뛴다. 이미 같은 파일로 등록된 이름은 다시 넣지 않는다.

- `merge_macro_forms`(합치기): 가져올 수 있는 양식을 정의 이름·기관 없음·기타 종류로 한 번에 추가한다. 매크로 정의 파일은 쓰지 않는다.
- `move_macro_forms`(옮기기): 정의 파일을 바이트 그대로 `business-templates-<업무 ID>.macro-definitions-backup-<번호>.json`에 먼저 보관하고, 합치기를 한 뒤 가져온 정의의 연결만 해제한다. 그사이 바뀐 정의는 연결을 유지하고 결과에 이름을 남긴다.

두 동작 모두 미리 보기에서 본 정의 목록이 그대로일 때만 적용한다(`ChangedMacroDefinitions`). 목록 창의 **매크로 정의 양식 가져오기…**에서 결과를 보여 주고 예(합치기)·아니요(옮기기)·취소를 고른다. [이관](../src/business_template_migration.rs)

## 로컬 IPR

| 의도 | 의사 코드 | 구현 |
| --- | --- | --- |
| 검토한 양식만 연결한다 | 파일을 읽어 지문과 항목을 얻고, 그 파일을 잡은 채 목록을 한 번 게시한다. | `InspectedForm::open`, `register`, `relink` |
| 본 목록에만 적용한다 | 선택 항목과 저장 파일 지문을 다시 읽어 같을 때만 고친다. | `edit_selected`, `update`, `publish` |
| 바뀐 양식을 채우지 않는다 | 등록 지문으로 다시 열고 항목 목록을 대조한다. | `open_form`, `open_original` |
| 저장 전에 무엇이 들어가는지 보인다 | 값의 출처와 검사 결과, 입력 전후 본문을 한 화면에 만든다. | `TemplateReviewSheet::build` |
| 업무 상태를 고정하고 게시한다 | 업무와 개정을 확인한 잠금을 잡고 목록이나 사본을 쓴다. | `TemplateScope::guarded`, `publish` |

이 계약의 시험은 작성만 했고 실행하지 않았다. 대상은 `business_template::tests`의 `n040_`·`r11_` 시험, `business_template_dialog::tests`와 격리 데스크톱 시험 `native_business_template_registers_prefills_reviews_and_saves_both_formats`다.
