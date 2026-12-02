# NR-11 스타일 정의·저장 표현 구현 기록 (N011, N012)

> **4차 작업 목록**(외부 환경이 아닌 남은 코드 항목, 결과는 맨 끝 '4차' 절):
> 1. N011 그림 채우기 테두리의 그림 자산 복사. 그림 글머리표는 HWPX 기록기가 원시 머리 없이는 이미지 참조를 쓰지 못해 엔진 확인이 필요하다.
> 2. N011 여러 구역 문서에서 사용자가 고른 구역으로 개요 정의 이동
> 3. N011 portable 가져오기에서 대상에 없는 글꼴 이름의 선언 추가
> 4. N011 portable 가져오기에서 개요 연결 문단 스타일 구성
> 5. N011 같은 형식 HWPX의 인증되지 않은 번호 정의를 원시 머리째 복사

2026-12-01. 브랜치 `claude/nr11-style-defs-fe15e9`, 기준 `e9481b385`. 구현만 했다. Cargo 빌드·테스트와 Windows 실행은 하지 않았다. 아래 시험 이름은 합본 빌드에서 실행할 표적이다.

## N011 스타일 가져오기·내보내기

### 사용자 동작

- **다른 형식 사이의 테두리 재사용.** HWP 스타일을 HWPX로, HWPX 스타일을 HWP로 가져올 때 원본 번호에 같은 테두리가 없어도 대상에 같은 실선 테두리가 정확히 하나 있으면 그 번호를 쓴다. 비교할 때 HWP의 투명 단색 붓과 HWPX의 빈 붓을 같은 값으로 본다. 후보가 없거나 둘 이상이면 이전처럼 거절한다.
- **없는 참조 자원 복사.** 가져오기에서 대상에 같은 자원이 없으면 원본 자원을 대상에 추가한다. 엄격한 기존 가져오기를 먼저 시도하고, 지원하지 않는 내용으로 거절될 때만 추가 경로로 넘어간다. 추가하는 자원은 다음과 같다.
  - 기본 실선 테두리. 같은 테두리를 쓰는 글자·문단 모양은 추가한 테두리 하나를 같이 쓴다.
  - 사용자 탭 정의(최대 32개, 기존 탭 검증 규칙과 같다)
  - 문단 모양과 글자 모양
  - 기본 십진·괄호 번호 정의. 번호 문단은 카운터를 공유하므로 항상 독립된 새 정의를 만든다.
  - 기본 문자 글머리표. 같은 정의가 있으면 재사용한다.
- **추가 경로의 경계.** 글꼴은 추가하지 않으며 대상에 선언돼 있어야 한다. 구역 개요, 그림·체크 글머리표, 점선·무늬·그림 테두리, 잠긴 정의, 원본 레코드와 다른 저장 바이트는 거절한다. 원본에서 확인되지 않는 다음 스타일 연결도 이전처럼 거절한다. 추가한 레코드는 대상 형식으로 저장한 뒤 다시 열어 같은 값인지 확인한다. 일치하지 않으면 편집 전 상태로 복원한다.
- **내보내기.** 앱의 스타일 사본 내보내기(새 HWPX)와 문서 간 가져오기가 어댑터를 거쳐 새 래퍼 경로를 쓴다. 테두리·탭·번호·글머리표가 빈 HWPX에 없는 스타일도 사본으로 저장할 수 있다.

### 바꾼 파일

- `engine/rhwp-wrap/src/rhwp/paragraph_alignment.rs`: 테두리 지문, 투명 붓 판정, 기본 선 테두리 판정을 함수로 분리했다. 교차 형식 유일 일치를 허용했고, 문단 모양 재배정 조건을 '두 형식을 아는 경우'로 넓혔다. 새 모듈 선언을 추가했다.
- `engine/rhwp-wrap/src/rhwp/style_resource_copy.rs`(새 파일): 자원 복사 가져오기와 시험
- `engine/rhwp-wrap/src/lib.rs`: `Document::import_paragraph_style_with_resources`, `Document::import_character_style_with_resources`
- `apps/editor-native/src/adapters/rhwp_wrap.rs`: `import_paragraph_style`·`import_character_style`가 새 래퍼 함수를 부른다(두 줄).

### 시험 표적

새 시험(`rhwp::paragraph_alignment::style_resource_copy::tests::`):

- `n011_cross_format_styles_reuse_a_uniquely_matching_line_border`
- `n011_resource_copy_appends_a_missing_line_border_and_shapes_in_four_transfers`
- `n011_resource_copy_appends_missing_tabs_and_refuses_ambiguous_borders`
- `n011_resource_copy_gives_a_numbered_style_an_independent_basic_definition`

회귀 확인 대상:

- 래퍼: `n011_styles_reuse_a_uniquely_matching_character_border_in_both_formats`, `n011_hwp_style_reuses_paragraph_border_at_a_different_id`, `n011_hwpx_style_reuses_paragraph_border_at_a_different_id`, `cross_format_style_reuses_target_resources_without_ignoring_mismatches`, `imported_style_remaps_colliding_font_tab_and_shape_ids`, `n011_probe_hwpx_style_copy_into_hwp_body_style`, `tests/paragraph_alignment.rs`의 `n011_character_definition_keeps_dotted_paragraph_border_in_four_transfers`
- 앱: `tests/native_paragraph_style_import.rs`와 `tests/n011_style_copy_next_link.rs` 전체, `window_body_style.rs`의 N011 Win32 시험

### 통합 때 확인할 동작 변화

이전에는 대상에 없는 기본 테두리·탭·번호·글머리표·문단 모양·글자 모양 때문에 거절되던 앱 가져오기가 이제 성공한다. 정적으로 찾은 기존 거절 시험(글꼴 불일치, 개요 스타일, 다음 스타일 불일치, 이름 충돌)은 새 경로에서도 같은 오류를 낸다. 다만 Win32 시험 중 이런 자원 누락을 거절 사례로 쓴 것이 있으면 기대값을 바꿔야 한다.

### 못 끝낸 것

- 구역 개요 정의가 다른 문서로 옮기는 경우. 개요는 대상 구역 정의에 속하므로 기존 엄격 경로(같은 정의만 허용)를 유지했다.
- 비기본 번호 형식, 그림·체크 글머리표, 고급 테두리(점선·무늬·그러데이션·그림·3D·대각선)
- 대상에 없는 글꼴 선언의 추가
- portable v1 JSON 패키지 가져오기는 바꾸지 않았다.
- 한글 2024 설치본에서 연 결과 대조: 외부 환경 필요

## N012 범위 글자 스타일의 영구 정의 연결

### 직접 서식과 이름 있는 스타일을 구분하는 방법

HWP·HWPX의 글자 런에는 스타일 ID가 없다. 런은 글자 모양 ID만 저장하므로 정의와의 연결은 그 레코드 자체다. 고정 엔진 패치 `engine/patches/style-z-character-range-references.patch`가 두 가지를 보장한다.

- 직접 서식(`find_or_create_char_shape`)은 글자 스타일이 선언한 ID를 재사용하지 않는다. 겉모양이 같아도 다른 ID를 받는다.
- 엔진의 글자 스타일 생성은 자기 레코드를 따로 받는다.

이에 따라 다음 규칙을 확정했다.

- **Owned.** 글자 스타일이 선언한 ID를 다른 스타일 선언(문단 스타일 포함)도, 번호 머리·글머리표도 쓰지 않는다. 이 ID를 저장한 모든 런은 이 스타일의 적용 범위다.
- **SharedWithStyles.** 같은 ID를 다른 스타일이 선언한다. 두 이름 있는 스타일의 범위를 구분할 수 없으므로 정의 변경을 거절한다. 이때 `dedicate_character_style_shape`로 스타일에 새 레코드를 준다. 기존 런은 출처를 증명할 수 없으므로 이전 레코드에 남는다.
- **ReferencedByResources.** 번호 머리나 글머리표가 같은 ID로 그려진다. 정의 변경을 거절한다.

한글 원본 파일에서 직접 서식이 스타일 레코드를 재사용했다면 한글에서도 정의를 바꿀 때 그 글자가 함께 바뀐다. 저장 표현이 같기 때문이다. 이 동작의 한글 실기 대조는 외부 환경이 필요하다.

### 사용자 동작(래퍼·편집기 API)

- **연결 조회.** `character_style_link`가 선언 ID, 정의 지문, 소유 상태, 연결된 본문·표 셀 범위(UTF-8 범위와 원문), 옮길 수 없는 참조 수를 돌려준다.
- **소유 레코드 부여.** `dedicate_character_style_shape`는 한 번의 Undo 단계다.
- **정의 변경.** `set_character_style_definition`이 굵게, 기울임, 밑줄, 취소선, 크기(1–200pt), 글자색을 바꾼다. 새 레코드를 추가하고 선언과 연결된 모든 본문·표 셀 범위를 한 편집에서 옮긴다. 같은 모양의 직접 서식은 바뀌지 않는다. 조회 때 받은 정의 지문이 현재 문서와 다르면 바뀐 내용 없이 거절한다. 공유 정의나 머리말·각주·글상자 등 옮길 수 없는 이야기에 참조가 남아 있으면 지원하지 않는 내용으로 거절한다. 편집 뒤 이전 ID 참조가 하나라도 남아도 복원하고 거절한다.
- **편집기 공개 API.** `Jueony::{character_style_link, dedicate_character_style_shape, set_character_style_definition}`는 리비전과 Undo/Redo에 묶여 있다. 연결된 파일은 기존 이름 변경처럼 원본을 잡은 채 편집한다.

### 바꾼 파일

- `engine/rhwp-wrap/src/rhwp/character_style_link.rs`(새 파일)
- `engine/rhwp-wrap/src/rhwp.rs`: 모듈 선언 한 줄
- `engine/rhwp-wrap/src/lib.rs`: `CharacterStyleOwnership`, `CharacterStyleLinkedRange`, `CharacterStyleLink`, `CharacterStyleDefinitionChange`, `CharacterStyleDefinitionEdit` 타입과 세 메서드
- `apps/editor-native/src/domain/services/character_style_definition.rs`(새 파일)와 `editing.rs`의 모듈 선언 세 줄
- `apps/editor-native/src/host_character_style_definition.rs`(새 파일)와 `host.rs`의 모듈 선언 세 줄
- `apps/editor-native/src/jueony_character_style_definition.rs`(새 파일)와 `jueony.rs`의 모듈 선언 세 줄
- `apps/editor-native/tests/n012_character_style_definition.rs`(새 파일)

### 시험 표적

래퍼(`rhwp::character_style_link::tests::`):

- `n012_owned_definition_edit_follows_linked_ranges_after_reopen_in_both_formats`
- `n012_definition_edit_refuses_references_outside_rewritable_text`
- `n012_definition_edit_reaches_a_linked_range_in_a_table_cell`

앱 통합: `--test n012_character_style_definition n012_definition_edit_follows_linked_ranges_with_one_undo_in_both_formats`

회귀: `rhwp::character_style::n012_repointed_character_definition_preserves_existing_shape_references`

### 못 끝낸 것

- **Win32 메뉴·대화상자.** 글자 스타일 정의를 편집하는 메뉴는 만들지 않았다. 해당 UI 파일 `window_body_style.rs`를 다른 세션이 맡고 있어서다. 공개 API는 바로 연결할 수 있다.
- **Agent 경로.** 연결하지 않았다.
- **새로 만든 글자 스타일의 기본 상태.** 앱의 `create_body_character_style`과 가져오기는 기존 레코드를 재사용하므로 새 스타일은 Shared로 시작한다. 정의를 편집하려면 먼저 소유 레코드를 부여해야 한다. 생성 때 자동으로 부여할지는 UI 담당과 정할 일이다.
- **본문·표 셀 밖의 연결 범위.** 머리말·꼬리말·각주·미주·글상자·캡션·바탕쪽의 연결 범위는 옮기지 않고 거절한다. 이야기별 소유 범위 계약이 필요하다.
- **한글 2024 비교.** 정의 변경 뒤 한글 2024 설치본에서 여는 대조는 외부 환경이 필요하다.

## 컴파일 위험(미실행)

다음은 기존 패턴과 고정 엔진 원본을 읽고 확인했다.

- 엔진 API: `set_char_shape_id_native`, `set_char_shape_id_in_cell_by_path`, `find_or_create_char_shape`
- 모델 직렬화 필드명: `char_shapes`, `char_shape_id`, `char_shape_ids`
- 모듈 가시성: 자식 모듈에서 부모의 비공개 필드와 메서드 접근

다음 두 가지는 실행해 봐야 안다.

- 표 셀 편집 뒤 구역 모델 지문이 엔진의 셀 재조판으로 달라지면, `n012_definition_edit_reaches_a_linked_range_in_a_table_cell`은 안전하게 거절(EditFailed)로 끝나 시험이 실패한다.
- HWP 저장 뒤 새로 추가한 탭·번호 레코드의 지문이 저장 표현 차이로 달라지면, 자원 복사가 `EditFailed`로 거절된다.

## 2차 작업

통합 담당의 2차 지시에 따라 1차의 '못 끝낸 것' 중 코드로 할 수 있는 항목을 이어서 구현했다. 항목마다 통합 브랜치를 먼저 합친 뒤 시작했다. 이번에도 빌드·실행은 하지 않았다.

### N012-2a 새로 만든·가져온 글자 스타일의 소유 레코드

- **사용자 동작.** 선택한 본문으로 만든 글자 스타일은 처음부터 자기 글자 모양 레코드를 가진다. 다른 문서에서 가져오거나 portable v1 파일에서 가져온 글자 스타일도 같다. 그래서 첫 정의 변경 전에 따로 소유 레코드를 부여할 필요가 없다.
- **선택 범위 연결.** `link_selection`을 켜면 스타일을 만드는 같은 편집(한 번의 Undo 단계)에서 선택 범위가 새 레코드로 옮겨져 첫 연결 범위가 된다.
- **기존 동작 유지.** 기존 `create_body_character_style`·`import_character_style`은 레코드를 공유하는 동작 그대로 둔다. 메뉴는 nr11-gallery가 `window_body_style.rs`에서 새 API로 연결한다.
- **래퍼.** `engine/rhwp-wrap/src/rhwp/owned_character_style.rs`(새 파일, `style_resource_copy.rs`의 자식 모듈). `lib.rs`에 `Document::create_owned_body_character_style(range, name, link_selection)`, `import_owned_character_style`, `import_owned_portable_character_style`를 추가했다.
  - 같은 레코드가 이미 있으면 그 사본을 새로 추가해 선언한다. 문서 간 가져오기는 1차의 자원 복사 경로를 쓴다.
  - 문서 간 가져오기는 두 문서의 형식을 알아야 한다. 저장한 적 없는 새 문서가 대상이면 거절한다.
- **앱.**
  - `adapters/character_style_calls.rs`(새 파일, `rhwp_wrap.rs`에 모듈 선언 세 줄)
  - 기존 N012 파일 세 개에 편집·호스트·공개 API를 추가했다: `Jueony::create_owned_body_character_style`, `import_owned_character_style`, `import_owned_portable_character_style(version, path)`
- **시험 표적.**
  - `rhwp::paragraph_alignment::style_resource_copy::owned_character_style::tests::n012_created_character_style_owns_its_record_and_links_the_selection`
  - `...::n012_imported_character_styles_own_their_records_in_both_formats`
  - 앱 `--test n012_character_style_definition n012_owned_style_from_selection_is_linked_in_one_undo_step_in_both_formats`

### N012-2b 이야기별 소유 범위 계약

1차의 '본문·표 셀 밖의 연결 범위는 거절'을 대체한다.

- **계약.** 소유 레코드(Owned)는 그 스타일의 글자만 참조한다. 글자가 어느 이야기에 있든 같다: 본문 문단, 표 셀, 머리말, 꼬리말, 각주, 미주, 숨은 설명과 필드 메모, 글상자, 표·그림·그리기 캡션, 바탕쪽. 문단 끝 표시와 겹친 글자의 참조도 포함한다.
- **정의 변경.** 새 레코드를 추가한 뒤 모든 이야기에서 옛 레코드 참조를 새 레코드로 옮기고 문서를 한 번 다시 조판한다. 원문, 런 경계, 다른 레코드 ID는 바꾸지 않는다.
- **거절 조건.** 옛 참조가 하나라도 남으면 거절한다. 순회가 닿지 않는 위치는 직렬화한 모델 전체를 세어 확인한다. 원래 저장 바이트를 모델에서 다시 만들 수 없는 구역이 있어도 거절한다.
- **검증.**
  - 바뀌지 않은 구역은 모델·원시 바이트·봉인이 같아야 한다.
  - 바뀐 구역은 줄 배치 필드(`line_segs` 등)를 뺀 모델이 계획과 같아야 한다.
  - 열린 형식으로 저장했다가 다시 열었을 때 연결 범위 목록과 새 레코드 내용이 같아야 한다.
- **조회.** `CharacterStyleLinkedRange`에 `story`(Body·Header·Footer·Footnote·Endnote·Memo·TextBox·Caption·MasterPage)를 추가했다. `other_references`는 이제 '목록 밖 참조 수'(문단 끝 표시, 겹친 글자, 바탕쪽 중복 사본)를 뜻하며 정의 변경을 막지 않는다.
- **바꾼 파일.**
  - `engine/rhwp-wrap/src/rhwp/character_style_link.rs` 전면 개편. 범위별 setter 경로를 모델 단위 ID 이동으로 바꿨다.
  - `engine/rhwp-wrap/src/lib.rs`: `CharacterStyleStory`, 필드와 문서 설명
  - 앱 `domain/model.rs`(같은 타입과 필드), `lib.rs` 재노출 한 줄, `adapters/engine_calls.rs` 변환
- **시험 표적**(`rhwp::character_style_link::tests::`): 기존 세 개(이름 하나는 `n012_definition_edit_refuses_shapes_shared_with_numbering_or_bullets`로 바뀜)와 새 `n012_definition_edit_reaches_a_linked_header_story_in_both_formats`
- **위험.** `set_document`의 전체 재조판이 줄 배치 밖의 모델 필드를 고치면 안전하게 거절(EditFailed)된다. 그러면 시험이 실패하므로, 합본 실행에서 이 시험이 실패할 경우 먼저 이 원인을 확인한다.

### N012-2c Agent 경로(검토 단계)

- **사용자 동작.** 모델이 '글자 스타일 이름 + 바꿀 속성'(굵게·기울임·밑줄·취소선·크기·글자색)을 제안하면 다음 순서로 처리한다.
  1. 앱이 스타일 ID, 연결 상태, 모든 이야기의 연결 범위를 고정한다.
  2. 같은 형식 사본에 먼저 적용하고 저장·재열기로 대조한다.
  3. 승인 창 비교문에 이야기별 범위(예: '본문 · 구역 1 문단 1: 나다')와 변경 요약을 보여준다.
  4. 승인 뒤 문서·리비전·탭·스타일 이름·연결이 그대로일 때만 한 번 적용한다.
  - 공유 레코드 스타일은 `ProtectedRange`, 없는 이름은 `OutsideScope`로 거절한다. 변경이 없는 요청은 사전 검증에서 거절한다.
- **바꾼 파일.**
  - `apps/editor-native/src/agent_review/character_style_definition.rs`(새 파일): 도구 스키마 `CHARACTER_STYLE_DEFINITION_TOOL`, 인자 해석 `CharacterStyleDefinitionCall::parse`, `CharacterStyleDefinitionReview::{capture, check, approve, structure_units}`, `ApprovedCharacterStyleDefinition::apply`
  - `agent_review.rs` 모듈 선언 네 줄
- **시험 표적**(앱 이진 크레이트 시험):
  - `agent_review::character_style_definition::tests::n012_agent_call_parsing_refuses_unknown_or_empty_changes`
  - `...::n012_agent_definition_edit_is_reviewed_preflighted_and_applied_once_in_both_formats`
- **남은 연결.** 모델 런타임의 도구 등록, `model_job`의 작업 종류, `agent_edit_controller`의 준비·적용, 승인 창·메뉴 연결은 하지 않았다. Agent 루프 담당(nr21-agent-loop) 파일들이어서다. A009 이름 변경(`style_rename`)과 같은 모양이라, 위 공개 함수를 그 자리에 연결하면 된다.

### N011-2a 고급 테두리·확인 글머리표·비기본 번호·없는 글꼴

- **사용자 동작.** 자원 복사 가져오기(`import_*_style_with_resources`, 앱의 문서 간 가져오기와 스타일 사본 내보내기)가 다음 자원도 대상에 추가한다.
  - 테두리: 실선 외의 선 종류(점선 등)와 굵기, 대각선, 가운데선, 3D, 단색·무늬·그러데이션 채우기
  - 확인 글머리표: 체크 문자가 있는 글머리표
  - 비기본 번호: 엔진 번호 목록이 '편집 가능'으로 인증한 번호 정의. 형식 문자열·시작값·머리 속성이 기본형과 달라도 된다.
  - 글꼴: 대상 언어 슬롯에 없는 글꼴 선언(같은 이름이 이미 있으면 모호하므로 거절)
  - 추가한 레코드는 형식별로 저장·재열기한 뒤 지문(교차 형식 정규화)이 같은지 대조한다.
- **바꾼 파일.** `engine/rhwp-wrap/src/rhwp/style_resource_copy.rs`만 고쳤다.
  - `copy_border`: 기본 실선 제한을 그림 채우기 제외로 바꿨다.
  - `plan_copied_numbering`: 엔진 카탈로그의 편집 가능 정의를 받는다.
  - `plan_copied_bullet`: 체크 문자 허용, 그림 글머리표 거절
  - `copy_character_shape`: 없는 글꼴을 추가한다.
  - `OriginalCounts`·설치·검증에 글꼴 슬롯을 더했다.
  - 엄격 가져오기 함수(`paragraph_alignment.rs`)는 건드리지 않았다.
- **시험 표적**(`rhwp::paragraph_alignment::style_resource_copy::tests::`):
  - `n011_resource_copy_appends_dotted_patterned_borders_and_missing_fonts_in_four_transfers`
  - `n011_resource_copy_carries_check_bullets_and_non_basic_numbering`
- **못 한 것.**
  - 그림 글머리표와 그림 채우기 테두리: 이진 자산(BinData) 복사 계약이 필요하다. 자산 목록, HWPX 매니페스트, 자산 ID 재배정을 함께 다뤄야 해서 거절로 남겼다.
  - 엔진 카탈로그가 편집 불가로 표시하는 번호 정의: HWPX 확장 머리 8–10이 표준 표현과 다른 경우 등

### N011-2b portable v1 JSON 가져오기 확장

- **사용자 동작.** 기관·사용자 스타일 파일(portable v1)의 스타일이 대상 문서의 어느 모양과도 정확히 맞지 않아도 가져올 수 있다.
  - 대상 문서의 바탕글 모양을 바탕으로 문단 모양·글자 모양·사용자 탭·기본 실선 테두리와 단색 배경을 새로 만든다.
  - 정렬, 백분율 줄 간격, 좌우 여백·첫 줄, 줄 나눔·쪽 나눔 플래그, 탭, 문단·글자 테두리, 글꼴·크기·색·밑줄·취소선·그림자·장평·자간 등을 반영한다.
  - 만든 레코드는 다시 portable 값으로 투영해 파일 값과 완전히 같을 때만 설치한다. 그 뒤 형식별 저장·재열기로 대조하고, 한 번의 Undo 단계가 된다.
  - 글꼴은 이름으로 찾으며 대상에 선언돼 있어야 한다. 개요 연결 문단 스타일은 기존 엄격 규칙을 따른다.
- **기존 동작과의 관계.** 기존 `import_portable_styles`(기관 스타일마당과 서식 메뉴가 쓰는 경로)는 바꾸지 않았다. 새 경로는 따로 연다: 래퍼 `Document::import_portable_styles_constructing`, 앱 `Jueony::import_portable_styles_building_shapes(version, path)`. 스타일마당이나 메뉴에서 새 경로로 바꿀지는 nr11-gallery가 정한다.
- **바꾼 파일.**
  - `engine/rhwp-wrap/src/rhwp/portable_construction.rs`(새 파일)
  - `style_resource_copy.rs`: 여러 스타일을 한 편집으로 설치하는 `install_copied_styles`로 일반화했고, 기존 `install_copied_style`이 이를 부른다.
  - `lib.rs` 메서드 한 개
  - 앱의 N012 파일 네 개(어댑터·편집·호스트·공개 API)에 각 함수 한 개
- **시험 표적.** `rhwp::paragraph_alignment::style_resource_copy::portable_construction::tests::n011_portable_package_builds_missing_paragraph_and_character_shapes_in_both_formats`

### N011-2c 구역 개요 정의의 다른 문서 이동

- **사용자 동작.** 개요 수준 문단 스타일(예: '개요 1')을 다른 문서로 가져올 때 두 문서의 구역 개요 정의가 다르면, 원본 개요 정의를 대상에 새로 추가하고 대상의 단일 구역이 그 정의를 쓰게 한다.
  - 대상에서 개요 문단 모양을 쓰는 문단이 하나라도 있으면(모든 이야기 포함) 그 번호가 바뀌므로 바꾼 내용 없이 거절한다.
  - 개요 문단 모양·글자 모양·테두리·탭·글꼴은 2a의 복사 규칙을 따르고, 한 번의 Undo 단계다.
  - 저장·재열기에서 구역의 개요 ID, 추가한 개요 정의 지문, 추가 레코드를 대조한다.
- **기존 동작과의 관계.** 기존 가져오기는 그대로 두었다. 같은 정의만 허용하고 문서의 구역 정의를 바꾸지 않는다. 이 동작은 구역 정의를 바꾸므로 별도 API로 열었다.
  - 래퍼: `Document::import_outline_paragraph_style_with_definition`
  - 앱: `Jueony::import_outline_paragraph_style_with_definition(version, source_bytes, style, name)`
  - 메뉴 연결은 nr11-gallery가 한다.
- **바꾼 파일.**
  - `engine/rhwp-wrap/src/rhwp/outline_move.rs`(새 파일)
  - `style_resource_copy.rs` 모듈 선언
  - `lib.rs` 메서드
  - 앱 N012 파일 네 개에 각 함수 한 개
- **시험 표적.** `rhwp::paragraph_alignment::style_resource_copy::outline_move::tests::n011_outline_style_moves_its_section_outline_definition_when_the_target_has_no_outline_text`
- **못 한 것.** 여러 구역 문서는 거절한다. 구역마다 개요 정의가 달라 어느 구역에 둘지 사용자 선택이 필요하다.

### 통합 시험 실패 수정 · G038 HWP 평문 스타일 이동의 사전 거절

- **증상.** `0a98896ef`에서 `rhwp::paragraph_alignment::tests::g038_refuses_opaque_style_records_and_special_stories`가 실패했다. 새 문서를 바로 HWP로 저장·재연 뒤 문단 스타일을 옮기면 `UnsupportedContent` 대신 `EditFailed`가 났다.
- **원인 조사.** 기준 `e9481b385`부터 `0a98896ef`까지 이동 경로는 바뀌지 않았다. 확인한 범위: `move_paragraph_style`, 공개 래퍼, 머리말·각주·미주·표·중첩·글상자 확인 함수, `check_style_reference_resources`, 새 문서 생성, 엔진 패치. 1차 커밋 `e0cad48b5`가 이 파일에서 고친 곳은 가져오기 보조 함수와 모듈 선언뿐이다.
  - 이동 전 확인 단계는 이 문서에서 `EditFailed`를 낼 수 없다. 따라서 평문 경로의 마지막 단계(`set_document` 뒤 모델 비교)가 실패한 것으로 판단했다. 직접 실행하지 못해 원인 단정은 아니다.
  - 기존 기록상 이 시험이 마지막으로 통과한 것은 257 엔진 캐시(2026-11-27, `4c572425c`)다. 이후 268 엔진에서 DocInfo 기록 판정이 이 문서를 더는 불투명으로 보지 않게 되었을 가능성이 있다.
- **수정.** `move_paragraph_style`의 평문 경로에서, 편집하기 전에 특수 이야기 경로와 같은 방식(새 문서 코어에 계획 모델을 설정하고 자원·구역 상태 비교)으로 시험한다. 실패하면 `UnsupportedContent`로 거절해 '이동 전 거절' 계약을 지킨다. 성공하는 기존 HWP 이동은 같은 단계를 그대로 통과한다(`g038_style_order_preserves_links_and_remote_body_in_both_formats`).
- **바꾼 파일.** `engine/rhwp-wrap/src/rhwp/paragraph_alignment.rs`의 `move_paragraph_style` 끝 부분에 `else` 블록 하나를 넣었다. nr11-gallery의 G038 확장과 같은 함수다.
- **재실행 표적.**
  - `g038_refuses_opaque_style_records_and_special_stories`
  - `g038_style_order_preserves_links_and_remote_body_in_both_formats`
  - 나머지 `g038_*` 전체
  - 이 시험이 여전히 실패하면, 실패 지점은 평문 경로가 아니라 다른 갈래다. 그때는 `RUST_TEST_THREADS=1` 단독 실행 결과로 다시 확인해야 한다.

### 통합 시험 7건 실패 수정(`f17014f43` 기준)

엔진 원본을 읽어 찾은 원인과 수정이다. 시험은 돌리지 않았다.

- **HWP·HWPX 레코드 표현 차이**(N012 정의 변경 3건, N011 점선·글꼴 HWP→HWPX).
  - `CharShapeMods::apply_to`는 굵게 등 필드만 바꾸고 묶음 비트 `attr`는 그대로 둔다. HWP 기록기는 필드를 `attr`에 묶어 쓰고 판독기는 그 값을 그대로 저장한다. HWPX 판독기는 `attr`의 일부 비트(13, 14)만 다시 만든다. `CharShape` 동등 비교는 `attr`를 포함하므로, 저장·재열기 뒤 같은 모양이 다르게 보였다.
  - HWPX 판독기는 글꼴의 `default_name`을 자기 HWP5 글꼴 이름표로 다시 만든다. 그래서 표에 없는 합성 글꼴은 HWP 원본의 기본 이름을 잃는다.
  - 수정(`940208fdf`): 추가 레코드 대조를 두 형식이 공통으로 보존하는 값으로 바꿨다.
    - 글자 모양: `attr`·원시 바이트를 뺀 필드
    - 테두리: 대각선 비트 2–12만 남긴 `attr`와 정규화한 채우기
    - 글꼴: 이름·내장 여부·자산 참조
  - 같은 비교를 N012 정의 변경의 재열기 확인에도 썼다.
- **새 문서를 바로 HWP로 저장한 시험 원본**(N012 소유 가져오기, N011 portable 구성).
  - 템플릿 DocInfo 레코드가 남아 `check_style_reference_resources`가 불투명으로 거절한다. G038의 legacy 단언이 지키는 계약이다. 그래서 portable 내보내기 단계에서 `UnsupportedContent`가 났다.
  - 수정(`5efa3cfcf`, N012 정의 변경 시험의 시드는 `940208fdf`): 시험 원본을 HWPX를 거쳐 만들었다. 기존 G038 HWP 성공 시험과 같은 방식이다.
- **G038 특수 영역 단언**(`g038_refuses_opaque_style_records_and_special_stories`의 1×1 표).
  - nr11-gallery의 `move_paragraph_style_everywhere`(`3b8a4ae20`)는 좁은 확인이 거절한 문서를 모든 소유자 이동으로 시도한다. 그런데 편집 전 사본 검증이 실패해도 `EditFailed`를 돌려줬다. 문서는 바뀌지 않으므로 계약상 '이동 전 거절'(`UnsupportedContent`)이다.
  - 수정(`61715bddc`): 그 함수의 편집 전 검증 실패 값을 `UnsupportedContent`로 바꿨다. 편집 안의 실패(`atomic_edit`)는 `EditFailed`로 남는다.
  - 1×1 표가 실제로 옮겨져야 하는지(기대값 `Ok(true)`)는 G038 확장 담당(nr11-gallery)이 정할 일이다. 이 문서에서 계획 증명이 실패하는 이유도 그쪽에서 확인해야 한다. 원인 후보는 삽입 직후의 실제 조판과 새 코어에 올린 계획의 조판 비교다.

## 4차 작업

통합 담당의 4차 지시로, 노트에 남은 코드 항목을 이어서 구현했다. 빌드·시험은 하지 않았다.

### 4-1 N011 그림 채우기 테두리의 그림 자산 복사

- **사용자 동작.** 가져오는 스타일의 글자·문단 모양이나 번호·글머리표 머리의 글자 모양이 그림 채우기 테두리를 쓰면, 그 그림(내장 자산)도 대상 문서에 복사한다.
  - 대상에 같은 확장자·바이트의 자산이 있으면 그것을 쓴다. 같은 스타일을 다시 가져오면 자산과 테두리를 재사용한다.
  - 스타일이 닿지 않는 그림 테두리는 복사하지 않는다.
  - 저장·재열기 뒤 추가한 자산의 위치·확장자·바이트를 대조한다.
- **구현.** `engine/rhwp-wrap/src/rhwp/image_assets.rs`(새 파일, `style_resource_copy`의 자식)에 `prepare_style_source`를 두었다.
  - 원본 자원 사본에서, 스타일이 닿는 그림 채우기는 계획된 대상 자산 위치로 바꾸고 닿지 않는 그림 채우기는 위치 0으로 둔다. `copy_border`는 위치 0인 그림 채우기를 거절한다.
  - 자산 등록은 엔진의 `register_embedded_bin_data`와 같은 규칙(내장·기본 압축·로드됨, 저장 ID는 기존 최대값+1)을 래퍼에서 재현했다. 엔진 패치는 필요하지 않았다.
  - 자원 복사 가져오기, 소유 레코드 가져오기, 개요 이동 경로가 모두 이 사전 단계를 쓴다. 설치 두 곳(`install_copied_styles`, `install_outline_style`)이 BinData 레코드와 자산을 함께 넣고 대조한다.
- **시험 표적.** `rhwp::paragraph_alignment::style_resource_copy::image_assets::tests::n011_image_filled_border_copies_its_picture_asset_in_four_transfers`
- **남은 것.** 그림 글머리표는 하지 않았다.
  - HWPX 기록기는 글머리표의 이미지 참조(`<hh:img binaryItemIDRef>`)를 원시 머리 XML이 있을 때만 쓴다.
  - HWP는 이미지 ID를 `image_bullet`과 `image_data[3]` 중 어느 필드로 읽는지 판독기와 기록기의 의미가 엇갈린다.
  - 엔진 모델·기록기 패치와 한글이 만든 실제 그림 글머리표 파일로 의미를 확인해야 한다(외부 표본 필요).

### 4-2 N011 여러 구역 문서의 개요 정의 이동

- **사용자 동작.** 구역이 여러 개인 문서에서 개요 문단 스타일을 가져올 때, 사용자가 원본 구역(옮길 개요 정의)과 대상 구역(받을 구역)을 고른다.
  - 대상 구역의 어느 문단(모든 이야기 포함)도 개요 문단 모양을 쓰지 않을 때만 그 구역의 개요 정의를 새로 추가한 원본 정의로 바꾼다.
  - 다른 구역은 자기 개요 정의와 모델·원시 바이트를 그대로 둔다.
  - 기존 단일 구역 API는 (0, 0) 구역으로 이 경로를 부른다.
- **바꾼 파일.**
  - `outline_move.rs`: `import_outline_paragraph_style_into_section`, 구역별 `section_outline_at`. 사용 여부 확인과 설치·재열기 대조를 대상 구역 기준으로 바꿨다.
  - `lib.rs` 메서드 하나
  - 앱 N012 파일 네 개(어댑터·편집·호스트·`Jueony::import_outline_paragraph_style_into_section`)
- **시험 표적.** `rhwp::paragraph_alignment::style_resource_copy::outline_move::tests::n011_outline_definition_moves_into_a_chosen_section_of_a_multi_section_target`

### 4-3 N011 portable 가져오기의 없는 글꼴 선언

- **사용자 동작.** portable v1 파일의 스타일이 대상 문서에 선언되지 않은 글꼴 이름을 쓰면, 그 언어 슬롯에 같은 이름의 글꼴 선언을 추가하고 스타일을 만든다(`import_portable_styles_constructing`, 앱 `Jueony::import_portable_styles_building_shapes`).
  - 선언은 그 슬롯의 portable 조건 글꼴(대체 글꼴·내장·자산 참조 없음)을 틀로 삼는다. 그 글꼴 고유의 기본 이름·대체 이름·PANOSE 정보는 지운다.
  - 이름 규칙에 맞지 않는 글꼴 이름(제어 문자 등)은 바꾼 내용 없이 거절한다.
  - 추가 선언은 저장·재열기 뒤 이름·내장 여부로 대조하고, 만든 스타일의 portable 투영이 파일 값과 같아야 한다.
- **바꾼 파일.** `portable_construction.rs`(`declare_portable_font`, 글꼴 조회)
- **시험 표적.** `...::portable_construction::tests::n011_portable_package_builds_missing_paragraph_and_character_shapes_in_both_formats`. 이전의 '없는 글꼴 거절' 단언을 '선언 추가 후 같은 투영'과 '잘못된 이름 거절'로 바꿨다.
- **남은 것.** 실제 글꼴 파일의 유무와 렌더링 대체는 Windows 글꼴 환경에 달려 있다. 이 동작은 선언만 추가한다.

### 4-4 N011 portable 가져오기의 개요 연결 문단 스타일

- **사용자 동작.** portable v1 파일의 개요 연결 문단 스타일(`para.outline`)이 대상의 어느 모양과도 정확히 맞지 않아도 가져온다. 수준(0–6)에 맞는 개요 머리 문단 모양을 만들어 대상 구역의 개요 정의에 연결한다.
  - 마지막 투영 검사에는 대상 구역의 인증된 개요 정의가 들어간다. 그래서 파일의 개요 정의가 대상과 다르면 바꾼 내용 없이 거절한다.
  - 정의까지 옮기려면 문서 간 가져오기의 4-2 경로를 쓴다.
- **바꾼 파일.** `portable_construction.rs`(개요 수준 읽기, `head_type`·`para_level` 설정, 모듈 설명)
- **시험 표적.** `...::portable_construction::tests::n011_portable_outline_style_builds_a_shape_linked_to_the_target_outline`

### 4-5 N011 인증되지 않은 번호 정의의 같은 형식 원시 복사

- **사용자 동작.** 엔진 번호 목록이 '편집 가능'으로 인증하지 않은 번호 정의도 같은 형식 문서 사이에서는 가져온다. 예를 들어 HWPX 확장 머리 8–10이 표준 표현(7번째 머리 반복)과 다른 정의다.
  - HWP는 저장 레코드를, HWPX는 원시 머리 XML과 네임스페이스를 그대로 옮긴다.
  - 저장 형태에는 원본 문서의 글자 모양 ID가 들어 있으므로, 어느 머리도 글자 모양을 참조하지 않을 때만 허용한다. HWPX는 `charPrIDRef`가 모두 '참조 없음' 값이어야 한다.
  - 다른 형식 사이나 머리가 글자 모양을 참조하는 경우는 이전처럼 거절한다.
  - 저장·재열기에서 필드 지문과 함께 원시 레코드·머리가 같은지 대조한다.
- **바꾼 파일.** `style_resource_copy.rs`(`plan_copied_numbering`, `verbatim_numbering`, 번호 검증)
- **시험 표적.** `...::style_resource_copy::tests::n011_same_format_hwpx_numbering_with_its_own_extended_heads_copies_them_verbatim`

### 4차 이후 남은 것

- **그림 글머리표**: 4-1에 적은 이유로 엔진 모델·기록기 확인과 한글 원본 표본이 필요하다.
- **한글 2024 설치본 대조**: 외부 환경 필요.
- **N012의 Win32 메뉴**: nr11-gallery 담당이다.
- **G038 1×1 표 이동의 기대값**: nr11-gallery 담당이다.

## 5차 작업

### 5-1 N011 그림 글머리표 가져오기

- **사용자 동작.** HWPX 문서에서 HWPX 문서로 그림 글머리표 문단 스타일을 가져오면 글머리표 그림(내장 자산)도 복사된다.
  - 대상에 같은 바이트의 그림이 있으면 그것을 재사용한다.
  - 저장·재열기 뒤 글머리표가 대상 그림을 가리키는지, 그림 바이트가 같은지, 저장된 글머리표 XML이 같은지 대조한다.
- **엔진 규칙 확인(준비된 원본을 읽기만 함, 패치 없음).**
  - HWPX 기록기는 자산 항목 ID를 `image{저장 ID}`로 짓는다.
  - HWPX 판독기는 글머리표의 `<hh:img binaryItemIDRef="imageN">`에서 N을 `image_bullet`에 넣고, `<hh:bullet>` 안쪽 XML 전체를 `raw_para_head`에 보존한다.
  - 기록기는 이미지 참조를 그 원시 XML로만 쓴다(원시가 없으면 `useImage`만 쓴다).
  - 렌더러는 그림 글머리표를 그리지 않는다.
- **구현.**
  - `image_assets.rs`: 자산 계획을 `AssetPlanner`로 묶어 테두리(위치 참조)와 글머리표(저장 ID 참조)가 함께 쓴다. `prepare_style_source`가 스타일이 닿는 HWPX 그림 글머리표의 자산을 계획하고, 원시 XML의 `binaryItemIDRef`(정확히 하나)와 `image_bullet`을 대상 저장 ID로 바꾼다. 그렇게 할 수 없는 그림 글머리표는 음수 ID로 표시한다.
  - `style_resource_copy.rs`의 `plan_copied_bullet`: 준비된 그림 글머리표만 받는다. 글자 모양을 복사한 뒤 원시 XML의 `charPrIDRef`(정확히 하나)를 대상 ID로 바꾼다. 같은 원시 XML·지문의 대상 글머리표는 재사용한다.
  - 검증은 그림 글머리표의 원시 XML 동일성을 추가로 대조한다.
- **거절로 남긴 것.** 바꾼 내용 없이 거절한다.
  - HWP 문서의 그림 글머리표: HWP에는 저장 XML이 없다. 이미지 ID가 `image_bullet`과 `image_data[3]` 중 어디인지 엔진 판독기·기록기·검증기가 정하지 않았다. 엔진 검증기도 'image bullet reference encoding requires a separate contract'로 거절한다.
  - 형식 사이 복사: HWP→HWPX는 원시 XML이 없어 기록기가 이미지를 쓰지 못하고, HWPX→HWP는 HWP 의미가 정해지지 않았다.
  - HWP 의미는 한글이 만든 그림 글머리표 HWP 표본으로 확인해야 한다(외부 표본 필요).
- **시험 표적.** `rhwp::paragraph_alignment::style_resource_copy::image_assets::tests::n011_hwpx_picture_bullet_copies_its_picture_and_rewrites_its_references`. 기존 `n011_image_filled_border_copies_its_picture_asset_in_four_transfers`도 같은 자산 계획을 쓴다.

### 통합 시험 3건 실패 수정(`97759b045` 기준)

- **portable 구성의 HWP `EditFailed`**(`n011_portable_package_builds_missing_paragraph_and_character_shapes_in_both_formats`).
  - 원인: `ParaShapeMods::apply_to`는 정렬 필드를 바꿔도 `attr1`의 정렬 비트(2–4)를 고치지 않는다. 엔진 `stage_alignment_shape`의 주석대로 HWP 기록기는 그 비트를 필드에서 묶어 쓰고, 판독기는 묶인 값을 저장한다. 그래서 새로 만든 문단 모양이 HWP 저장·재열기 뒤 엄격 비교에서 어긋났다. 글자 모양 `attr`와 같은 종류의 문제다.
  - 수정: 추가 문단 모양을 HWP 기록기가 묶을 `attr1`로 맞춘 뒤 비교한다(`para_shape_fingerprint`). portable로 만든 문단 모양은 처음부터 그 값으로 둔다(`canonical_para_attr`).
- **portable 개요 시험의 HWP 내보내기 `UnsupportedContent`**(`n011_portable_outline_style_builds_a_shape_linked_to_the_target_outline`).
  - 원인: 템플릿 개요는 HWPX 머리 10개라, HWP로 저장해도 원시 레코드에 확장 머리가 남는다. 엔진 번호 목록(`agent_cloneable_numbering`)은 이를 '확장 번호 원본은 기본 7수준 정의로 축소하지 않습니다'로 인증하지 않는다. 그래서 기존 portable 개요 투영이 내보내기를 거절했다. 계약대로의 동작이다.
  - 수정: HWP 시료는 개요 정의를 모델에서 다시 쓰게 해 기본 7수준 레코드로 만든다. 2c 개요 이동 시험의 HWP 원본과 같은 준비다.
- **그림 테두리 시험의 `UnsupportedContent`**(`n011_image_filled_border_copies_its_picture_asset_in_four_transfers`).
  - 원인: 시험이 그림을 문단에 넣은 뒤 같은 문단으로 글자 스타일을 만들었다. 개체가 든 문단은 스타일 생성이 거절한다. HWP 고유 문제가 아니라 첫 반복이 HWP였을 뿐이다.
  - 수정: 스타일을 먼저 만들고 그림을 넣는다.

### portable 개요 시험의 HWP 처리(`ad22ba0a3` 재실행 뒤)

- **증상.** 개요 시료를 기본 7수준으로 고친 뒤에도 HWP 원본의 템플릿 '개요 1' 내보내기가 `UnsupportedContent`로 거절됐다.
- **원인 판단.** 그 거절은 기존 portable 개요 투영(`portable_paragraph_shapes`, `certified_portable_section_outline`)에서 나며, 이번 구성 코드는 아직 실행되지 않는 단계다.
  - HWP 번호 원시 지원 판정(`agent_numbering_raw_supported`: 원시가 모델에서 다시 쓴 기록과 같음)은 시료 정규화로 맞췄다.
  - 나머지 후보 조건(문단 모양 비트·간격·머리 속성) 중 어느 것인지는 실행 없이 단정하지 못했다.
- **판단.** HWP 개요 정의는 7수준이고, 패키지가 쓰는 HWPX 개요 정의는 10수준이라 서로 연결될 수 없다. 투영 계약상 HWP 대상은 거절이 맞다.
- **시험 수정.**
  - HWPX: HWPX 템플릿에서 내보낸 개요 스타일 패키지로 대상에 모양을 만들어 연결하는지, 다른 정의는 거절하는지 확인한다.
  - HWP: 엔진이 인증하는 7수준 HWP 개요 대상에 같은 패키지를 가져오면 바꾼 내용 없이 거절하는지 단언한다.
  - HWP 원본에서 개요 스타일을 portable로 내보내는 경로는 기존 계약 범위이고, 이번에 바꾸지 않았다.

### portable 개요 시험 원인 정정(`cb8644793` 재실행 뒤)

- **증상.** HWP 대상을 거절 단언으로 바꾼 뒤에도, HWPX 원본의 템플릿 '개요 1' 내보내기가 `UnsupportedContent`로 거절됐다(시험 474줄). 바로 위 절의 "7수준 대 10수준" 판단은 이 실패의 원인이 아니었다.
- **원인(엔진 템플릿과 투영 코드로 확인).** HWPX 템플릿(`serializer/hwpx/templates/empty_header.xml`)의 '개요 1' 문단 모양(`paraPr id="2"`)은 portable v1이 담을 수 없는 값 두 개를 가진다.
  - 왼쪽 여백 `2000` 단위: v1은 여백을 0.1px(15단위) 배수로만 담는다(`portable_horizontal_geometry`). 2000은 15의 배수가 아니다.
  - 공백 최소값 `condense="20"`: `attr1` 비트 9–15이고, v1에 해당 값이 없어 투영이 거절한다.
  - 개요 머리(`charPrIDRef="4294967295"`)와 문단 머리 연결(`idRef="0"`)은 조건을 만족한다. 따라서 거절은 개요 연결이나 새 모양 레코드 때문이 아니라, 템플릿 개요 스타일 자체가 v1 범위 밖이기 때문이다. 앱 시험 `native_paragraph_style_import.rs`도 같은 스타일의 내보내기를 거절로 단언한다.
- **결론.** HWPX와 HWP 모두 portable 개요 스타일을 표현할 수 있으므로 계약은 바꾸지 않았다. 고친 것은 시료다.
- **시험 수정.**
  - 시료: 기존 '정확한 7수준 개요 가져오기' 시험과 같은 순서로 만든다. 기본 번호를 만들어 구역 개요로 연결하고, 본문을 6수준 개요로 둔 뒤 그 모양으로 '합성 개요' 스타일을 만든다. 머리 글자 모양은 없애고(`u32::MAX`) 원시 기록은 비운다. 바탕은 HWPX를 한 번 거친 빈 문서다.
  - 두 형식 각각: 같은 형식 대상에서 가운데 정렬로 바꾼 패키지가 새 모양을 만들어 개요(`Outline`, 번호 0, 6수준)에 연결하는지 확인한다. 저장 후 다시 내보낸 값이 요청과 같아야 하고, 되돌리면 저장 결과가 같아야 한다. 다른 시작값 정의는 바뀐 내용 없이 거절해야 한다.
  - 형식 간: 10수준 HWPX 패키지를 7수준 HWP 대상(`certified_portable_section_outline` 수준 수 7 확인)에 가져오면 바뀐 내용 없이 거절해야 한다.

### 중첩 셀 글자 스타일 회귀 수정(`cb8644793` 편집기 통합 시험)

- **증상.** `native_character_format.rs`의 `declared_character_style_applies_to_one_verified_nested_cell_and_round_trips` 198행: 중첩 표를 담은 바깥 셀 문단(컨테이너) 주소에 글자 스타일을 적용하면 `InvalidRange`가 와야 하는데 `Unsupported`가 왔다.
- **원인.** N011·N012 변경이 아니다. `554d46296`(11-29, 직속 표 셀 선택에 글자 스타일 적용)이 `character_style.rs`에서 "경로 길이 2 미만이면 `InvalidRange`" 검사를 지웠다.
  - 그 뒤로 길이 1인 컨테이너 주소가 `resolve_leaf_model`까지 내려간다.
  - 컨테이너 문단은 표 개체를 담고 있어 `supports_cell_paragraph_source` 검사에서 `UnsupportedContent`로 거절된다.
  - 이 커밋은 통합 기준선에 오래 들어 있었다. 이번 통합 시험에서 처음 드러났다.
- **수정.** `apply_character_style`의 중첩 셀 분기에서, 주소가 가리키는 셀 문단이 다른 표를 담고 있으면 먼저 `InvalidRange`를 돌려준다(`names_table_container`).
  - 직속 셀 문단(경로 1단계)과 중첩 잎 문단은 지금처럼 적용된다.
  - 보호 셀, 잘못된 경로 같은 나머지 판정은 `resolve_leaf_model`이 그대로 맡는다.

### 글꼴 자원 시험 계약 변경(`cb8644793` 편집기 통합 시험)

- **증상.** `native_paragraph_style_import.rs`의 11-24 시험 `style_copy_rejects_different_font_resources_with_the_same_ids`(107행)가 거절을 기대했는데, 스타일 사본 저장이 성공했다.
  - 원본은 '함초롬바탕' 자리(같은 ID 1)에 'Private Font Definition'을 둔 문서다.
- **판단: 의도한 계약 변경이다.** 스타일 사본은 앱 어댑터에서 N011 `import_paragraph_style_with_resources`를 쓴다. 그 글꼴 처리(`copy_character_shape`)는 글꼴을 ID로 맞추지 않는다.
  - 대상 글꼴과 레코드 전체가 같아야 재사용한다.
  - 대상에 없는 글꼴은 그 언어 칸의 끝에 새 ID로 한 번 선언한다.
  - 다음 경우는 계속 거절한다: 내장·연결 글꼴, 이름이 비었거나 제어 문자가 든 글꼴, 이름은 같고 레코드가 다른 글꼴.
  - 저장 후 다시 열어 글꼴 지문을 비교한다.
  - 따라서 같은 ID의 다른 글꼴을 엉뚱하게 재사용하지 않는다. 대상 글꼴은 그대로 두고 원본 글꼴을 새 ID로 옮긴다.
- **시험 변경.** 이름을 `style_copy_declares_a_different_font_with_the_same_id_under_a_new_id`로 바꾸고, 저장된 사본의 `header.xml`로 다음을 단언한다.
  - 새 문서의 모든 글꼴은 ID와 이름이 그대로다('함초롬바탕'은 일곱 언어 칸 모두 ID 1).
  - 추가된 글꼴은 일곱 칸 각각의 ID 2에 놓인 'Private Font Definition'뿐이다.
  - 복사한 스타일은 보고된 ID로 선언된다. 그 글자 모양의 `fontRef`는 일곱 칸 모두 2다.
  - 원본 문서에는 편집 기록이 생기지 않는다.

### NR-11 창 시험 2건 기대값 수정(`f45c110a3` 단독 재실행, 병합 기준 `889d65063`)

두 실패 모두 제품 회귀가 아니다. N011·N012 계약 변경을 반영하지 못한 기대값이었다. 제품 코드는 바꾸지 않았다.

- **`n012_imported_character_style_ordinary_save_preserves_definition_and_range`(2681행, 8 대 1).**
  - 원인: 갤러리 세션 커밋 `a7fe19563`이 메뉴의 글자 스타일 가져오기를 N012 소유 가져오기(`import_owned_character_style`)로 바꿨다. 파일에 묶인 대상이면 가져온 스타일이 자기 레코드를 갖는다.
  - 소유 레코드는 대상의 같은 내용 레코드를 그대로 복제한 새 ID다(`dedicated_record`). 그래서 '쪽 번호'와 모양 ID를 나누지 않는다. 이것이 N012의 의도다.
  - 시험 변경:
    - 가져온 스타일의 모양 ID는 '쪽 번호'와 다르다. 저장된 두 `charPr`는 ID 속성을 빼면 같다.
    - 그 ID는 적용, 취소, 다시 실행 세 단계에서 같다.
    - 적용 범위의 글자들과 이름 변경 뒤 저장 모양은 그 소유 레코드를 가리킨다.
- **`import_body_style_menu_preserves_source_and_target_history`(6334행, 리비전 1 대 0).**
  - 원인: 거절 시료가 모든 글꼴 이름을 `….import-missing`으로 바꾼 원본이었다. N011은 대상에 없는 이름의 글꼴을 새 ID로 선언하므로 이 가져오기가 성공해 한 단계가 기록됐다. 위 '글꼴 자원 시험 계약 변경'과 같은 계약이다.
  - 시험 변경: 시료가 글꼴 이름은 그대로 두고 `typeInfo`의 `weight`만 바꾼다.
    - 이름이 같은데 레코드가 다른 글꼴은 재사용도 새 선언도 할 수 없다. 그래서 N011에서도 '리소스' 안내와 함께 편집 없이 거절된다.
    - 시험의 나머지 흐름(원본·대상 기록 보존)은 그대로다.

### G120 전체 실행 순서 의존(`5be63f476` 기준)

- **조사 결과.** 시험용 훅(`MACRO_TEST_PROFILE`, `TEST_WORK_AREA`, `TEST_WINDOW_DPI`, `FORM_SAVE_REQUEST`, `STYLE_TEST_ANCHOR`, 각 모듈의 팝업 훅)은 모두 `thread_local!`이다.
  - libtest는 시험마다 새 스레드에서 돌린다. `on_test_desktop`도 실행마다 새 작업 스레드를 띄운다. `on_worker_desktop`은 시험마다 자식 프로세스를 띄운다.
  - 따라서 이 값들은 앞 시험에서 G120으로 넘어올 수 없다. 앞 시험이 남기는 것은 프로세스 전역 상태여야 한다.
  - 유력한 후보는 프로세스당 GDI·USER 개체 한도(각 10,000)다. 한 바이너리에서 수백 개의 창 시험이 개체를 남기면 G120의 탭·대화상자 생성이 실패할 수 있다. 실행 없이 확정하지 못했다.
- **구현.**
  - `window_test_state.rs`(시험 전용): 이전 값을 기억했다가 drop 때(패닉 중 포함) 되돌리는 `Restore` 가드를 추가했다. 일반형 `override_cell`, `override_ref_cell`과 공용 훅별 도우미 `test_profile`, `test_work_area`, `test_window_dpi`, `form_save_request`, `style_menu_anchor`를 둔다. `style_menu_anchor`를 위해 `window_body_style.rs`에 시험 전용 `replace_test_style_menu_position`을 더했다.
  - G120: 시작할 때 자신이 읽는 훅 12개를 모두 명시적으로 정하고 끝나면 되돌린다. 패닉하면 마지막으로 검증한 단계와 시작·현재 GDI·USER 개체 수를 stderr에 직접 쓴다. 캡처되지 않으므로 뒤 시험이 멈춰 실행이 죽어도 남는다.
  - `window_body_font` 모듈의 다른 설정 지점(n023 두 시험의 프로필·DPI, G113의 자체 가드)도 같은 가드로 바꿨다. 되돌리는 시점은 원래와 같다.
  - 다른 모듈의 설정 지점 약 280곳(`MACRO_TEST_PROFILE`만 279곳)은 바꾸지 않았다. 스레드 격리 때문에 누수를 막는 효과가 없다. 블록 안 설정을 가드로 바꾸면 값의 수명이 짧아져 시험이 깨질 위험만 있다.
- **다음 전체 실행에서 볼 것.** G120이 실패하면 stderr의 `G120 failed after …` 줄에 나오는 개체 수가 10,000에 가까운지 본다.

### A029·A030·A039·G021 검증 시험(`7b9ea39ba` 기준)

네 ID 모두 제품 구현이 이미 있다. 따라서 이번에는 제품 코드를 바꾸지 않고, ID로 시작하는 시험만 더했다. 공개 `Jueony` API(편집기 통합 시험)와 데스크톱 없는 Preview 시험이다. 입력값은 제품 검증 경계에서 가져왔다(글자 크기 100–20000, 줄 간격 100–300%, 글꼴 ID는 선언 범위, 여백 1pt = 200단위). 실행하지 않았다.

| ID | 새 시험 | 확인 내용 |
| --- | --- | --- |
| A029 | `tests/native_character_format.rs`: `a029_body_font_and_character_formats_save_reopen_undo_and_refuse_stale_or_invalid_input` | HWP·HWPX 각각: 굵게·기울임, 밑줄, 취소선, 크기, 글자색, 글꼴 ID를 선택 범위에만 적용한다. 낡은 버전, 글자 경계가 아닌 범위, 범위 밖 크기, 없는 글꼴 ID는 거절된다. 저장·재열기를 확인하고, 여섯 편집을 한 단계씩 취소해 원래 값으로 돌아오며, 다시 실행된다. |
| A030 | `tests/native_paragraph_geometry.rs`: `a030_body_paragraph_formats_save_reopen_undo_and_refuse_stale_or_invalid_input` | HWP·HWPX 각각: 정렬, 백분율 줄 간격, 여백·들여쓰기·문단 앞뒤 간격을 적용한다. 낡은 버전, 범위 밖 줄 간격(99·301), 없는 문단은 거절된다. 같은 값은 편집으로 기록되지 않는다. 저장·재열기를 확인하고, 세 편집을 한 단계씩 취소하며, 다시 실행된다. |
| A039 | `tests/native_paragraph_style_creation.rs`: `a039_existing_paragraph_style_applies_with_reopen_undo_and_refusals_in_both_formats` | HWP·HWPX 각각: 저장된 '본문' 스타일을 문단 전체에 적용한다. 이모지의 직접 밑줄과 직접 가운데 정렬은 유지된다. 없는 ID, 글자 스타일 ID, 없는 문단, 낡은 버전은 거절되고, 현재 스타일을 다시 고르면 무변경이다. 저장·재열기, 취소, 다시 실행을 확인한다. |
| G021 | `src/preview/g021_paragraph_measure_test.rs`: `g021_paragraph_measure_steps_one_point_with_limit_refusal_undo_and_reopen_in_both_formats` | Preview에서 왼쪽·오른쪽·첫 줄·양쪽 키가 각각 1pt, 한 단계 편집이다. 0에서 더 줄이면 무변경 안내가 나온다. HWP·HWPX 저장·재열기와 한 단계씩 취소를 확인한다. 저장된 값이 범위 밖(음수 왼쪽 여백)이면 그 여백을 움직이는 키는 양쪽 키까지 통째로 거절되고, 첫 줄은 계속 조절된다. |
| G021 | `src/window_paragraph_measure.rs`의 `g021_chords`: `g021_each_chord_moves_one_measure_by_one_point` | 키 조합 표 전체: 각 조합이 한 측정값을 1pt 움직인다. 공개 표 설정은 양쪽 쌍만 뒤집는다. Ctrl+Shift+E·O는 PDF 내보내기·열기에 남는다. |

- **범위 밖.** Agent 승인 경로(`native_openai_a029/a030/a039_*`)와 G021의 Win32 키 전달(`g021_paragraph_measure_keys_roundtrip_and_preserve_input_target`)은 기존 데스크톱 시험이 맡는다. 999pt 상한은 쪽 너비를 넘는 배치를 만들 수 있어 이번 시험에 넣지 않았다. 한글 2024 대조는 외부 환경 몫이다.

### A016·A017·N012 Agent 연결 마무리(`963dd78f1` 기준)

연결 방식은 CONNECTED인 NR-11 항목과 같다.

1. 모델 포트 라우터로 엄격(strict) 도구 요청을 보낸다.
2. 로컬에서 대상을 고정·확인하고, 구조 단위가 붙은 검토 대기열에 올린다.
3. 승인할 때 탭·업무·리비전과 원본 파일을 다시 확인한다. 기관 정책은 전송 전에 확인한다.
4. 낡은 버전을 거절하는, 되돌릴 수 있는 적용 한 번으로 끝낸다.

시험은 모두 데스크톱 없이 돈다. 공용 `ScriptedStrictPort`(`agent_edit_controller_strict_port_test.rs`)는 엄격 도구 포트를 주입한다. 실행하지 않았다.

| ID | 빠져 있던 것 | 구현 | 새 시험 |
| --- | --- | --- | --- |
| A016 | 모델 경로가 단색 배경·4면 실선 *설정*만 받았고, 지우는 엔진 API가 없었다. | 래퍼에 `clear_body_paragraph_solid_background`·`clear_body_paragraph_solid_border`를 더했다(다른 장식은 유지). `Jueony::clear_paragraph_solid_background`·`clear_paragraph_solid_border`는 한 단계 편집이다. A030 요청의 옵션 10·12가 `없음`을 받고, 장식 검토는 지우기를 삭제 단위로 보여 준다. | `a016_agent_clears_background_and_border_over_an_injected_strict_port`: `set_body_paragraph_format` 엄격 계약(위조 slot·추가 필드·다른 지시 거절), HWP·HWPX에서 배경→테두리 지우기, 다른 탭 승인 거절, 단회 적용, 낡은 검토 거절, 저장·재열기, 두 번 Undo. |
| A017 | 모델 경로가 채움 없는 왼쪽 탭 한 개(옵션 11)와 자동 탭 플래그(옵션 13)만 받았다. | 옵션 14가 수동 문단 탭 형식(`자동왼쪽:0; 자동오른쪽:1; 7200:왼쪽:0` …)의 전체 목록을 받는다. 여러 사용자 탭, 모든 정렬·채움, 비우기를 기존 탭 검토로 넘긴다. | `a017_agent_tab_lists_and_clearing_over_an_injected_strict_port`: 같은 엄격 계약, HWP·HWPX에서 세 탭 목록→비우기, 다른 탭 거절, 단회 적용, 낡은 검토 거절, 저장·재열기, 두 번 Undo. |
| N012 | 엄격 도구·검토·적용은 있었지만, 적용 때 탭과 리비전만 다시 확인했다(업무 제외). 모델 포트를 거치는 시험이 없었다. 모듈 안의 오래된 도구 스키마와 주석이 남아 있었다. | 정의 변경 검토가 탭·업무 범위(`NextStyleScope`)를 고정한다. 요청 시작, 응답 수신, 적용 때 모두 다시 확인한다. 오래된 스키마 상수와 주석은 지웠다. | `n012_agent_definition_change_over_an_injected_strict_turn_port`: `set_character_style_definition` 엄격 도구 한 번(도구 이름·스키마·프롬프트 기록), 고른 스타일에 묶인 응답, HWP·HWPX에서 다른 업무 승인 거절, 단회 적용, 낡은 검토 거절, 연결 범위만 굵게, 저장·재열기, Undo. 기존 `n012_agent_definition_edit_…`에 다른 탭·다른 업무·탭 없음 거절을 더했다. |

- **범위 밖.** 실제 공급자, WinHTTP 루프백 Win32 메뉴 시험, 한글 2024 대조. N012의 글자 스타일 *적용*·이름 변경·분리는 여전히 모델에 노출하지 않는다(정의 변경만).

### A016·A017·N012 Agent 창 시험과 병합 뒤 점검(`222229d42` 기준)

- **병합 뒤 점검.** 통합 브랜치(`222229d42`)를 병합한 뒤 지난 라운드 변경을 대조했다. 고칠 것은 없었다.
  - 메뉴 1686(옵션 10·12 `없음`, 14 탭 목록)과 2133의 메뉴 ID·분기가 그대로다.
  - `PendingDocumentEdit::{ParagraphDecoration, ParagraphTabs, CharacterStyleDefinition}`과 확인 목록이 그대로다.
  - 적용 분기의 범위 재확인과 N012 요청 구조체의 범위 필드가 그대로다.
  - Agent 프로토콜 문서(`agent_context.rs`, `agent_loop.rs`)는 이번 항목과 무관하다.
- **창 시험.** 새 파일 `window_agent_nr11_window_test.rs`. 격리 데스크톱, 일반 함수 클로저, 공용 `ModalWatchdog`, OpenAI 루프백을 쓴다. 기능 `native-isolated-desktop-tests`와 `model-loopback-tests`가 필요하다. 각 사례는 HWP와 HWPX에서 다음을 거친다.
  1. 메뉴를 구동하고 입력 대화상자에 답한다.
  2. 동의 검토를 거친다.
  3. 루프백 엄격 도구 응답을 받는다.
  4. 구조 검토를 한 번 거절하고 한 번 승인한다(두 번째 전달은 무시된다).
  5. 리비전이 하나 오르는지 확인한다.
  6. 저장·재열기로 결과를 확인한다.
  7. 메뉴로 한 번 Undo한 뒤 다시 저장·재열기하고, 이력이 더 없는지 확인한다.
  8. 원본 파일 바이트가 그대로인지 확인한다.

  | ID | 시험 | 확인 내용 |
  | --- | --- | --- |
  | A016 | `a016_agent_window_clears_background_and_border_in_both_formats` | `10 없음`·`12 없음`. 지운 쪽만 없어지고 다른 장식과 이웃 배경은 유지. 요청 본문에 본문 글자·`없음`이 없음. |
  | A017 | `a017_agent_window_proposes_a_whole_tab_list_in_both_formats` | `14 자동왼쪽:0; 자동오른쪽:1; 7200:왼쪽:0; 14400:오른쪽:1`. 탭 목록 결과와 이웃 탭 유지. 탭 값이 모델로 가지 않음. |
  | N012 | `n012_agent_window_changes_a_character_style_definition_in_both_formats` | 메뉴 2133에서 스타일 이름 선택, 엄격 `set_character_style_definition` 한 턴. 검토에 연결 범위 표시, 연결 범위만 굵게. 요청 본문에 스타일 이름만 있고 본문 글자는 없음. |

- 실행하지 않았다. G120 추적은 21차 앱 바이너리 결과를 받으면 확인한다.

### 교차 검토 · nr11-gallery 오늘 시험(통합 `0d1c87e2d` 기준)

갤러리 세션이 12-01 20:00 뒤에 더한 시험 17건을 지금 제품 코드에 대고 읽었다. 빌드·실행은 하지 않았다.

| 묶음 | 시험 | 판정 |
| --- | --- | --- |
| `tests/nr11_style_list_acceptance.rs` | `a008_…`, `a011_…`, `a012_…`, `a013_…`, `a014_…`, `a015_…` (6) | 통과 예상. 이름·서명·오류 갈래·버전 비교·Undo 바이트 동일이 제품과 맞다. |
| `agent_review/style_import.rs`, `gallery_import.rs` | `n011_agent_call_parsing_…`, `n011_agent_style_import_…`, `n013_agent_call_parsing_…`, `n013_agent_gallery_import_…`, `n013_agent_gallery_import_into_a_never_saved_document_…` (5) | 시험 코드는 맞다. 아래 제품 컴파일 오류 때문에 막혀 있었다. |
| `window_style_transfer_agent.rs` | `n011_agent_strict_reply_…`, `n011_agent_strict_turn_…`, `n013_agent_strict_reply_…`, `n013_agent_strict_turn_…` (4) | 같은 이유로 막혀 있었다. 시험 코드는 맞다. |
| `window_agent_style_transfer_test.rs` | `n011_agent_window_…`, `n013_agent_window_…` (2) | 통과 예상. 클로저 무포착, 감시기, 대화상자 순서, 루프백 응답 형식, 검토 문구가 맞다. |

**고친 것(1건, 제품 컴파일 오류).** `agent_review/gallery_import.rs`의 `capture`가 `Ok((review, AgentReviewText { changed: review.added.len(), .. }))`를 돌려줬다. 튜플 앞자리에서 `review`를 옮긴 뒤 뒷자리에서 빌리므로 E0382 오류가 난다. 앱 바이너리 시험 크레이트 전체가 컴파일되지 않아, 위 9건을 포함한 모든 bin 시험이 22차에서 막혔을 것이다. 개수를 먼저 읽도록 고쳤다(`1d81561ee`, 동작 변경 없음). 같은 형태의 반환은 다른 검토 모듈에서 찾지 못했다.

**의심 제품 문제(바꾸지 않음).**
- `set_next_paragraph_style`(`paragraph_alignment.rs` 630–637)은 '이미 같은 연결인지'보다 잠금·원시 기록 검사를 먼저 한다. 그래서 잠긴 스타일이나 원시 기록이 직렬화와 다른 스타일에 현재 연결을 다시 보내면, 무변경 대신 거절된다.
- 문단 번호·글머리표 적용(같은 파일 408·548)은 요청 ID를 검증하기 전에 문단의 현재 목록 상태를 읽는다. 그래서 다른 종류의 목록이 있는 문단에 잘못된 ID를 보내면 `InvalidRange`가 아니라 `Unsupported`가 나와, 호출자가 원인을 구분할 수 없다.
- 번호가 있는 문단에서 `paragraph_outline`은 '개요 수준 없음'이 아니라 `Unsupported`를 돌려준다(424). UI가 그 상태를 읽지 못한다.
- N011·N013 메뉴는 원본 파일 창이나 프로필 선택을 취소하면 안내 없이 끝난다(`window_style_transfer_agent.rs` 177·231). 전송 동의 취소는 안내를 보여 준다. 정도: 낮음.
- `is_style_transfer_turn`은 `try_borrow`를 쓴다(335). 응답이 끝나는 순간 `agent_loop`가 빌려져 있으면 응답이 낡은 차례로 처리되고, `transfer_request`가 남아 모든 Agent 메뉴가 바쁨 상태로 막힐 수 있다. 이론상 위험이다.

**시험 관찰(바꾸지 않음).**
- 두 창 시험은 `on_test_desktop`의 `desktop` 인자를 쓰지 않아 `SetThreadDesktop`을 부르지 않는다. 같은 셸 파일 선택 창을 쓰는 기존 창 시험들도 같은 방식이고, 그대로 통과해 왔다. 격리 데스크톱에서 셸 선택 창이 같게 동작하는지 확인되지 않아 바꾸지 않았다.
- 실행상 가장 덜 검증된 경로는 두 가지다. N011의 HWP 원본 → HWPX 대상 가져오기, 그리고 N013에서 HWP로 저장한 시료로 갤러리 패키지를 내보내는 경우다.

### 교차 검토 의심 3건의 제품 수정(`246b3620a` 기준)

| 커밋 | 수정 | 시험 |
| --- | --- | --- |
| `57920ec5a` | `set_next_paragraph_style`은 현재 연결과 같은지를 잠금·원시 기록 검사보다 먼저 본다. 같으면 무변경이다. 기본 스타일(0) 거절과, 다른 연결에 대한 두 검사는 그대로다. | 래퍼 `a008_resending_the_current_next_style_is_no_change_on_locked_or_raw_styles`(원본 스타일 잠금, 대상 원시 기록 훼손, 두 형식) |
| `9c0911755` | 문단 번호·글머리표 적용은 문단의 현재 목록을 읽기 전에 요청 ID를 검증한다. 잘못된 ID는 어느 문단에서나 `InvalidRange`이고, 다른 종류의 유효한 ID는 여전히 `Unsupported`다. | `tests/nr11_list_id_validation.rs`: `a012_…`, `a014_…`, `a015_…` |
| `aab7c095a` | 번호·글머리표 문단의 개요 읽기는 거절 대신 구역 개요 정의와 '수준 없음'을 돌려준다. 그런 문단에 수준을 설정·해제하는 것은 계속 거절한다. 개요 Agent 검토가 목록 문단을 스스로 거절하도록 했다(읽기에서 더는 실패하지 않으므로). 읽기 거절을 기대하던 `window_tabs_test.rs`와 갤러리 a011 시험의 단언 두 곳을 새 답에 맞췄다. | 같은 파일 `a011_list_paragraphs_read_as_having_no_outline_level_and_keep_refusing_one` |

- 바뀐 단언을 모두 찾아 대조했다. 다른 종류 목록에 유효한 ID를 보내는 거절, 그림·체크 글머리표 거절, 같은 목록 재지정 무변경, 번호 문단의 개요 설정 거절은 결과가 그대로다.
- 실행하지 않았다.

### 교차 검토 2 · nr12-table-ops 12-02 00:00 뒤 커밋(통합 `8d35ffcbf` 기준)

대상은 표 작업 세션이 통합에 합친 커밋 12건이다. 노트 커밋 `4529206c4`도 그중 하나다. 시험·수정 15건을 지금 코드에 대고 읽었다. 빌드·실행은 하지 않았다.

| 대상 | 판정 |
| --- | --- |
| `window_agent_nr12_window_test.rs`: N007·N009·N010·G043·G045·G051·G052 창 시험 7건과 모듈 선언 | 컴파일·통과 예상. 도우미 경로, 메뉴 ID(2290·2291 포함), 안내·검토 문구, 도구 이름과 인수, Undo 뒤 `revision + 2`, 감시기, 무포착 클로저가 맞다. RefCell 빌림이 메시지 전달 동안 이어지지 않는다. |
| `ccd6c71f2` A038 변환 HWPX 빈 열 삭제(`window_agent_empty_column_delete_wire_test.rs`, 시험 2건이 같은 실행기 사용) | **고침 2건.** ① Undo 뒤 버전을 요청 전 버전과 비교해 반드시 실패했다. Undo 메뉴는 `restore_history`로 새 리비전(적용+1)에 가고, 두 번째 Undo는 이력이 없어 그대로다(`f61cfb1d2`). ② 이 창 시험에 공용 감시기가 없어, 응답 없는 대화상자가 자식 프로세스를 멈출 수 있었다(`fca0c5e0f`). |
| `b03b54646` A006 루프백을 메뉴 뒤에 시작 | 맞다. 수신 대기 소켓을 메뉴 전에 묶으므로 요청이 대기열에 남는다. |
| `d45bebf59` N007 루프백 연결 대기 60초 | 맞다. 읽기·쓰기 제한은 5초 그대로이고, 서버가 일찍 끝나야 하는 시험은 없다. |
| `9b4d99b22` G122 음수 0: 래퍼 `unsigned_zero`, 엔진 패치(235 z, 마지막 정렬), 시험 3건 | 맞다. 전부 0인 문자열에서만 부호를 떼고 실제 음수는 남긴다. 천 단위 묶음도 맞다. 패치 문맥 6줄이 준비된 엔진 원본 123–128행과 같다. |

**의심 제품 문제: 없음.**

**실행 위험(제품 변경 없음).**
- G122 공개 API 시험 두 건(`g122_empty_and_cancelling_sums_show_an_unsigned_zero_in_both_formats`, `n009_stored_sums_of_nothing_and_of_cancelling_values_keep_an_unsigned_zero`)은 준비된 엔진 원본을 새 패치로 다시 만들어야 통과한다. 저장 수식 필드 글은 엔진이 쓰기 때문이다.
- N007·N010 창 시험은 시험 코드가 저장한 HWP 병합 표에서 엔진의 행·열·채우기 경로를 처음 탄다. 병합 표 대체 경로는 `Unsupported`일 때만 탄다. 먼저 돌려 볼 것.

### G120 격리 데스크톱 정리 실패(23·25차, 통합 `7adde0079` 기준)

- **증상.** 시험 내용은 모두 통과했다. 그러나 `on_test_desktop`이 작업 스레드를 합류시킨 뒤 `CloseDesktop`이 `ERROR_BUSY`(0x800700AA)로 실패했다. 스냅샷에는 같은 프로세스의 다른 스레드 두 개가 그 데스크톱에 **우리 핸들 값 그대로** 붙어 있었다.
- **코드에서 확인한 것.**
  - 이 프로세스에서 `SetThreadDesktop`을 부르는 것은 시험 스레드뿐이다. 제품 코드는 자기 시험 데스크톱(파일 대화상자 스모크 등)에서만 부르고 되돌린다.
  - G120에 넣은 공용 감시기(`ModalWatchdog`, `848ecea27`)는 창 타이머일 뿐 스레드를 만들지 않는다.
  - G120 경로의 제품 스레드(자동 복구 게시, 연결 폴더 감시)는 USER32를 쓰지 않거나 이 시험에서 시작하지 않는다.
  - 따라서 두 스레드는 작업 스레드가 격리 데스크톱에 있는 동안 글꼴 팝업, 키 입력(TSF/IME), 대화상자, 그리기가 띄운 시스템 보조 스레드로 본다. 실행 없이는 이름을 특정하지 못했다.
  - `window_body_font`의 다른 창 시험 8건은 같은 팝업·대화상자 흐름을 `|_|`(작업 스레드의 기본 데스크톱)로 돌리고 정리도 실패하지 않았다. 데스크톱을 옮기는 것은 G120뿐이었다. 그래서 그 보조 스레드가 어느 시험에서 먼저 생기느냐에 따라 결과가 갈렸을 수 있다.
- **수정.**
  - `bd66d8853` `on_test_desktop`: `CloseDesktop`이 `ERROR_BUSY`면 최대 5초 동안 50ms마다 다시 시도한다. 처음 바쁠 때와 끝내 실패할 때 스냅샷을 찍는다. 스냅샷은 붙은 스레드마다 `GetThreadDescription` 이름(std 스레드는 이름이 있다)과 시작 주소가 속한 모듈을 함께 보여 준다. 같은 정리 함수를 쓰는 다른 시험은 바쁠 때만 기다림이 생기고 결과는 그대로다.
  - `28a20fbed` G120: 같은 모듈의 다른 시험처럼 격리 데스크톱으로 옮기지 않는다. 클로저는 `|_|`(캡처 없음)다.
- **다음 실행에서 볼 것.** 다른 시험이 같은 실패를 내면 스냅샷의 `이름@모듈+주소`로 원인 구성 요소를 확인한다.

### TSF 스레드가 붙든 격리 데스크톱(26차, 통합 `76a79af54` 기준)

- **증상.** G120은 통과했다. 대신 `native_page_text_menu_checks_tab_revision_cancel_and_undo`가 `PageTextCopy` 데스크톱에서 같은 `ERROR_BUSY`로 실패했다. `bd66d8853`의 첫 스냅샷에는 이름 없는 스레드 두 개만 붙어 있었다. 시작 모듈은 각각 `msctfmonitor.dll`과 `MSCTF.dll`이다.
- **원인.** TSF는 이 프로세스에서 텍스트 서비스가 처음 시작한 격리 데스크톱에 시스템 스레드를 붙여 두고, 프로세스가 끝날 때까지 떼지 않는다. 시험이 만든 스레드가 아니고 합류시킬 수도 없다. 그래서 실패는 텍스트 서비스를 먼저 건드리는 시험으로 옮겨 다닌다.
- **수정(`e1f5fc4d9`, 공용 `on_test_desktop`).** `CloseDesktop`이 바쁠 때마다 붙은 스레드를 다시 본다.
  - 다음 두 조건을 모든 스레드가 만족하면, 다시 시도하지 않는다. 핸들은 프로세스가 끝날 때까지 두고 로그만 남긴다. 시험은 실패로 보지 않는다.
    - 시작 주소가 `MSCTF.dll` 또는 `msctfmonitor.dll`(대소문자 무시) 안에 있다.
    - 스레드 이름이 비어 있다. std와 시험 실행기는 자기가 만든 스레드에 이름을 붙인다.
  - 스냅샷이 없거나 붙은 스레드가 하나도 없으면 이 판정을 쓰지 않는다.
  - 다음 경우는 기존대로 5초 동안 다시 시도한 뒤 진단을 찍고 실패한다.
    - 이름 있는 스레드가 하나라도 붙어 있다.
    - 시험 바이너리나 다른 모듈에서 시작한 스레드가 있다.
    - 모듈이나 핸들을 읽지 못한 스레드(`?`)가 있다.
    - 오류가 `ERROR_BUSY`가 아니다.
  - 시험 본문의 패닉은 어느 경우든 다시 던진다.
  - 스냅샷 항목은 구조체(`AttachedThread`)로 바꿨다. 출력 형식은 이전과 같다.
- **다음 실행에서 볼 것.**
  - 로그에 `isolated desktop handle retained until the process exits`가 한 번 찍히고 해당 시험이 통과하는지 본다.
  - 바뀐 판정 함수와 구조체는 아직 컴파일하지 않았다.
