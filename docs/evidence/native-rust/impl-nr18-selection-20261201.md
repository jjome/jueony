# NR-18 글상자·개체 선택 복원 구현 기록 (2026-12-01)

## 4차 목록 (3차까지 '남은 것' 중 외부 환경이 아닌 코드 항목)

진행 결과와 커밋은 맨 아래 '4차' 절에 적는다.

1. 표 셀 안 글상자: “글상자 마지막 문단 편집” 대화상자, 미저장 재시작 선택 복원 (N014·G091)
2. 그룹 초안 복원 뒤 줄 편집 캐럿: 복원한 그룹 자식을 강조로 되살리고 편집 대화상자를 초안 범위로 연다 (G091·N014)
3. 회전 글상자의 둘째 쪽 이후 미저장 복원 (G091)
4. 한 문단 캡션 글상자의 문단 보기·편집 범위·미저장 복원. F2·TSF 한 문단 경로는 바꾸지 않는다 (N014·G091)
5. N015 순서 선택(사각형 4–32개·사각형 혼합·그룹 자식)을 첫 화면 그리기 뒤 다시 확인 (N015)
6. N015 해제 기록이 실패한 뒤 같은 문단 0바이트를 직접 누른 경우 구별 (N015)
7. N015 두 단계 중첩 그룹의 글 자식 Ctrl+클릭 순서 선택과 재열기 (N015)
8. N015 글 없는 직속 그룹 자식 도형의 순서 선택 (N015)
9. 회전 글상자 화면 캐럿 (N014)
10. 세 단계 이상 중첩 그룹 글상자의 보기 (N014)

외부 환경 항목(정규 설치본 게시 Win32 5, 한글 2024 비교)과 빌드·시험 실행은 이 목록에 넣지 않았다.

브랜치 `claude/nr18-selection-e037ba`, 기준 `e9481b385`. 구현만 했다. Cargo 빌드·검사·시험과 Windows GUI 실행은 하지 않았다. 아래 시험은 합본 빌드에서 실행할 표적이다.

| 커밋 | 내용 |
| --- | --- |
| `22342b6ca` | N015 직속 사각형 4–32개 순서 선택과 재열기 복원 |
| `25bd64c0a` | G091 여러 문단 글상자의 미저장 재시작 선택 복원 |
| `1b4607c6d` | N014 9–16문단과 가운데 혼합 서식 글상자의 읽기 전용 선택 복원 |
| `7c66fd83c` | N015 사각형 4개 이상 쪽을 AI 편집 보호 조건에 포함 |

## N015 · 다중 개체 선택 복원

### 사용자 동작

한 쪽에 적격 직속 사각형이 4–32개 있으면 클릭으로 하나를 고르고 Ctrl+클릭으로 순서대로 추가한다. 이미 고른 사각형을 Ctrl+클릭하면 그 사각형만 빠진다. 마지막에 고른 사각형은 굵은 윤곽으로 활성 개체를 표시한다. 저장된 깨끗한 문서를 닫았다가 다시 열면 같은 업무·같은 경로·같은 바이트일 때만 클릭 순서와 활성 사각형이 복원된다. 본문을 누르면 기록을 지운다. 다른 경로의 같은 바이트, 다른 업무, 내용이 바뀐 파일에는 이전 순서를 적용하지 않는다.

기존 1·2·3개 경로(스키마 6·7·8)는 그대로 둔다. 쪽이 노출하는 적격 사각형 수가 4–32개일 때만 새 경로를 쓴다.

### 구현

- 엔진: `PageBasicRectangle` 4–32개를 주소 순으로 담는 `Page::basic_rectangle_set`을 추가했다. 후보 하나라도 잠금·크기 보호·회전·그룹·캡션·잘림·겹침이면 집합 전체를 노출하지 않는다. `objects.rs`의 `project_basic_rectangle_set`.
- 저장: 문서 보기 레코드(`view-preferences` 본 스키마)를 바꾸지 않고 문서별 별도 레코드 `*.rectangle-set.json`(스키마 1)을 쓴다. `StoredRectangleSet`은 파일·업무 범위 지문, 쪽, 캡처 당시 적격 수, 클릭 순서를 저장한다. 복원 시 적격 수와 주소가 모두 같아야 한다. 중복 주소·불가능한 개수·다른 범위는 읽기에서 거절한다. 게시 실패 시 이전 바이트를 유지한다.
- 앱: `preview/rectangle_set_view.rs`에 클릭·강조·캡처·복원, `window_rectangle_set_view.rs`에 저장·복원 연결을 두었다. `window_document_view.rs`의 `open_view`·`persist_view`에 호출을 한 줄씩 추가했다. 다른 개체 선택이 이미 복원됐으면 사각형 집합을 복원하지 않는다.
- 렌더러: `Frame::selected_rectangle_set` 추가, 집합의 마지막 사각형을 활성으로 그린다.
- 기존 보호 조건(`jueony.rs`, `preview.rs`, `picture_pair_view.rs`, `window_picture_context.rs`, `agent_rectangle_merge.rs`, `agent_review.rs`, 엔진 `pictures.rs`)이 새 집합도 개체로 취급한다.
- 시료: `apps/editor-native/tests/fixtures/direct-body-rectangle-six.hwpx`. `direct-body-rectangle-triple.hwpx`의 세 사각형을 아래 줄(세로 26000 HWPUNIT)에 한 번 더 복제하고 ID·instid·zOrder만 바꿨다. 다른 항목 바이트는 원본과 같다.

### 시험 표적

- 엔진: `rhwp::objects::tests::four_or_more_direct_rectangles_project_one_ordered_set_in_both_formats` (4·8개, 잠금·크기 보호·회전·그룹·캡션·잘림·겹침 거절, 원본 바이트 유지). 기존 `exact_three_direct_rectangles_remain_read_only_in_both_formats`도 함께 실행한다.
- 저장소: `view_preferences::rectangle_set_view::tests::rectangle_set_restores_click_order_and_rejects_stale_scope`.
- Windows 창(`native-isolated-desktop-tests`): `window::window_tabs_test::rectangle_set_test::n015_rectangle_set_ctrl_click_tracks_order_without_edit_focus`, `window::window_tabs_test::rectangle_set_test::n015_rectangle_set_reopens_click_order_in_both_formats`. 기존 `n015_rectangle_triple_*`, `n015_rectangle_pair_*`, `rectangle_view_*` 회귀를 같이 돈다.

### 남은 것

- 사각형과 그림·수식이 섞인 순서 선택, 그룹 안 도형의 다중 선택 복원은 구현하지 않았다. 지금 수식·그림 순서(v11–v16)와 사각형 순서는 별도 경로다.
- 기록 해제 쓰기가 잠금으로 실패하면 이전 순서가 다음 열기에서 본문 캐럿보다 우선해 복원될 수 있다. 파일 지문은 같아야 한다.
- 정규 설치본의 최초 게시 Win32 5 문제(기존 기록)는 이 경로에도 같은 게시 함수를 쓰므로 그대로다. 외부 환경 필요.

## G091 · Rectangle 글상자 미저장 재시작 복원

### 사용자 동작

2–16문단 직속 글상자에서 “글상자 마지막 문단 편집”으로 마지막 문단을 고치고 선택(역방향 포함)을 남긴 뒤 강제 종료되면, 복구본을 새 프로세스에서 열 때 같은 글상자가 선택되고 같은 마지막 문단 범위가 편집 창 초기 선택으로 다시 나온다. 첫 쪽과, 두 쪽 문서의 둘째 쪽에 있는 글상자를 지원한다. 문단 하나라도 바뀌었거나 다른 글상자이면 문서만 복구하고 선택은 적용하지 않는다.

### 구현

- `DraftTextBoxSelection::capture_story`·`restore_story` (`recovery.rs`): 복구 레코드의 52바이트 형식은 그대로 두고, 텍스트 해시 자리에 모든 문단을 길이와 함께 넣은 도메인 분리 해시를 쓴다. 이전 실행기는 한 문단 해시로 대조하므로 이 범위를 거절하고 문서만 연다. 복구 저장소 스키마와 동반 v4 기록은 바꾸지 않았다.
- `preview/text_box_story_draft.rs`: 기억·초기 범위·스냅샷 포함·복원 판정. `preview.rs`에는 기존 단일 문단 경로가 실패했을 때의 `or_else`/`else if` 연결 네 곳만 추가했다.

### 시험 표적

- `recovery::g091_story_selection_binds_every_paragraph_and_keeps_the_record_layout`
- `preview::text_box_story_draft::tests::g091_story_draft_restores_last_paragraph_selection_in_both_formats` (HWP·HWPX, 새 저장소 핸들·새 Preview, 다른 문단·다른 소유·한 문단 해시 위조 거절, 원본 바이트 유지)
- 회귀: `preview::tests::restored_view_is_dirty_untitled_and_keeps_the_snapshot_format`, `adapters::recovery_store::tests::*`, `recovery_process_test`의 G091 강제 종료 표적.

### 남은 것

- 실제 Win32 강제 종료 재시작 하니스(`recovery_process_test`)에 여러 문단 경우를 추가하지 않았다. 라이브러리 수준의 새 핸들 재열기만 작성했다.
- 셋째 쪽 이후의 여러 문단 글상자(v4 동반 기록)는 한 문단만 지원한다.
- 회전·캡션·그룹 글상자의 미저장 복원, 한글 2024 비교는 외부 환경 또는 별도 작업.

## N014 · 글상자 내부 커서·선택 복원

### 사용자 동작

직속 글상자 “문단 보기”(읽기 전용)가 9–16문단 글상자와, 4–16문단 중 첫·마지막을 뺀 문단에 혼합 글자 모양이 있는 글상자에서도 열린다. 확인한 방향 있는 선택은 저장본 재열기에서 같은 글상자·같은 텍스트일 때 복원된다. 문단 경계의 CR·LF 사이 위치, 17문단 이상, 첫·마지막 문단이 비었거나 혼합 서식인 경우는 거절한다. 머리말·꼬리말·각주의 문단 보기 상한(8문단)은 바꾸지 않았다.

### 구현

- 엔진 `preview_text_box`: `restorable_plain_paragraph_count`를 4–16문단으로 넓히고 가운데 문단은 세 문단 규칙(평문·글자 모양 판독 가능)을 따른다. 편집 대상인 마지막 문단과 첫 문단은 단일 글자 모양을 유지한다.
- `TextBoxView::story_range_is_valid`(16문단) 추가, 기존 `paragraph_range_is_valid`(8문단)는 다른 이야기 영역용으로 유지.
- `story_dialog.rs` 문단 보기 높이를 16문단까지 늘렸다. `preview.rs`의 문단 수 대조 범위를 `3..=15`로 바꿨다.

### 시험 표적

- `view_preferences::text_box_view::tests::n014_story_range_covers_nine_to_sixteen_paragraphs_and_keeps_the_eight_paragraph_rule`
- `preview::text_box_story_draft::tests::n014_story_view_covers_mixed_middle_runs_and_up_to_sixteen_paragraphs_in_both_formats`
- 회귀: `window_table_caption_test`의 `n014_*`(세 문단·둘째 문단·빈 문단) 및 5–8문단 표적.

### 남은 것

- 9–16문단의 실제 Win32 문단 보기 창 시험은 작성하지 않았다(대화상자 높이와 `EM_GETLINECOUNT` 대조가 실제 줄바꿈과 맞는지 확인 필요).
- 회전·캡션 달린 사각형, 표 셀 안 글상자, 중첩 그룹 편집 선택은 엔진 투영이 아직 거절한다.

## 통합 때 충돌 가능한 공유 파일

- `engine/rhwp-wrap/src/lib.rs`(`Page` 끝에 필드 추가), `engine/rhwp-wrap/src/rhwp.rs`(`project_page_inner`), `engine/rhwp-wrap/src/rhwp/objects.rs`, `engine/rhwp-wrap/src/rhwp/pictures.rs`. arch-facade 세션이 `rhwp_wrap::Page`를 어댑터 타입으로 바꾸는 중이므로 `Page` 리터럴이나 전체 구조 분해가 있으면 `basic_rectangle_set` 필드를 추가해야 한다.
- `apps/editor-native/src/domain/model.rs`(`DocumentPage` 필드 추가), `adapters/rhwp_wrap.rs`(`project_layout` 매핑), `render.rs`(`Frame` 필드), `window.rs`(3줄), `window_document_view.rs`(모듈 선언·호출 2곳), `preview.rs`(모듈 선언·연결), `view_preferences.rs`(모듈 선언 1개), `recovery.rs`, `jueony.rs`(1줄), `story_dialog.rs`, `text_box_view.rs`, `window_tabs_test.rs`(모듈 선언).
- `DocumentPage`·`Frame` 구조체 리터럴을 새로 만드는 다른 세션 코드는 `basic_rectangle_set: Vec::new()`, `selected_rectangle_set: &[]`를 넣어야 컴파일된다.

## 2차 (통합 브랜치 합류 후 이어서 구현)

각 항목 전에 `claude/native-integration-20261201`를 합쳤다. 충돌 두 번은 R12 셸 분리로 `paint`가 `window_paint.rs`로 옮겨진 데서 생겼고, 옮겨진 위치에 같은 두 줄을 다시 넣어 해결했다(`8c1fec086`, `0052345ca`). 빌드·시험은 이번에도 실행하지 않았다.

| 커밋 | 내용 |
| --- | --- |
| `0879353cb` | N015 해제 기록 쓰기가 실패했을 때 이전 사각형 순서가 뒤의 본문 캐럿을 덮지 않음 |
| `4aa1e7af7` | N015 직속 사각형·인라인 PNG·수식 혼합 순서 선택과 재열기 |
| `164eff370` | N015 직속 그룹 안 글상자 자식들의 Ctrl+클릭 순서와 재열기 |
| `7a4fbc0a8` | G091 두 문단 글상자의 강제 종료 재시작 하니스 |
| `9ac6bf4a5` | G091 셋째 쪽 이후 여러 문단 글상자를 v4 쪽 증거로 발행·복원 |
| `0c232d00e` | G091·N014 캡션이 달린 2–16문단 글상자의 선택 보기·미저장 복원 |
| `dcb4afa8f` | N014 9–16문단 글상자 문단 보기의 실제 Win32 재열기 시험 |

### N015

- **해제 실패의 우선순위**: 사각형을 고르면 본문 캐럿이 활성 사각형 기준 문단의 0바이트에 놓이고, 같은 보기 저장에 그 캐럿이 남는다. 열 때 `StoredRectangleSet::matches_body_caret`로 이 캐럿이 그대로일 때만 순서를 복원한다. 기록을 지우는 쓰기가 잠금으로 실패하고 사용자가 본문 다른 곳을 눌렀다면 저장된 캐럿이 달라져 이전 순서를 적용하지 않는다. 같은 문단 0바이트를 직접 누른 경우는 구별하지 못한다.
- **혼합 순서 선택**: 한 쪽에 적격 직속 사각형이 1개 이상, 인라인 PNG나 잘리지 않은 직속 수식이 1개 이상 있으면 `mixed_page_objects`가 겹치지 않는 전체 목록(최대 32)을 만든다. 사각형을 고른 뒤 그림·수식을 Ctrl+클릭하거나 그림·수식을 고른 뒤 사각형을 Ctrl+클릭하면 한 순서가 시작된다. 이후 Ctrl+클릭은 추가·해제하고, 마지막 개체를 굵게 표시한다. 사각형만 또는 그림만인 기존 동작은 그대로다. 기록 `*.rectangle-object-mix.json`(스키마 1)은 종류·주소 순서와 그림 PNG·수식 스크립트+SVG를 포함한 지문을 저장한다. 같은 업무·경로·바이트이고 본문 캐럿이 맞을 때만 복원한다. 그림의 첫 화면 그리기 증명(기존 v9–v16 경로)은 이 순서에 적용하지 않았다.
- **그룹 안 다중 선택**: 직속 그룹에서 글을 가진 자식을 Ctrl+클릭하면 클릭 지점과 엔진 적중 결과(자식 번호·런 범위·경계)를 순서대로 쌓는다. 두 개 이상이면 `*.group-child-order.json`에 파일 세대(`ViewSourceGeneration`)와 함께 저장하고, 열 때 각 지점을 다시 적중해 같은 자식·범위·경계일 때만 복원한다. 일반 클릭은 기존 단일 그룹 강조로 간다. 글이 없는 그룹 자식 도형과 중첩 그룹 자식은 엔진이 적중 결과를 주지 않아 대상이 아니다.
- 시험 표적:
  - 저장소: `view_preferences::rectangle_set_view::tests::rectangle_set_requires_the_body_caret_saved_with_the_same_selection`, `view_preferences::rectangle_object_mix::tests::mixed_page_objects_require_rectangles_and_distinct_unclipped_objects`, `view_preferences::rectangle_object_mix::tests::rectangle_object_mix_restores_order_and_rejects_changed_objects_or_scope`, `view_preferences::group_child_order::tests::group_child_order_rehits_each_child_in_the_same_generation`.
  - Windows 창: `window::window_tabs_test::rectangle_set_test::n015_stale_rectangle_set_does_not_override_a_later_body_caret`, `...::n015_rectangles_and_inline_png_keep_one_click_order_across_reopen`, `...::n015_group_children_keep_ctrl_click_order_across_reopen`(그룹 시료는 `grouped-textbox.hwpx`의 둘째 자식에 글상자 문단을 테스트 안에서 추가).

### G091

- **강제 종료 하니스**: `window_story_draft_restart_test.rs`의 작성 프로세스가 두 문단 글상자의 마지막 문단을 편집하고 범위를 남긴 뒤 자동 복구 게시를 확인하고 종료된다. 별도 프로세스가 복구 질문을 승인해 같은 글상자·문단·범위가 편집 창에 다시 나오는지, 이전 이력이 없는지, 원본 해시가 같은지 본다. 첫 문단이 다른 검증된 초안은 문서만 연다.
- **셋째 쪽 이후**: v3 기록에는 범위를 넣지 않고 `prepare_later_text_box_selection`으로 v4 쪽 증거를 준비한다. `publish_prepared_selection`은 한 문단이면 기존 검사, 여러 문단이면 `restore_story`와 쪽의 단일 글상자 문단 수를 확인한 뒤 `encode_verified_page_candidate`로 발행한다. 복원은 `later_story_target`이 같은 쪽·소유자·전체 문단 지문과 본문 캐럿을 확인한다.
- **캡션 글상자**: 엔진 `PageTextBox::captioned_story_paragraphs`(2–16문단, 회전·뒤집기·잠금·그룹 없음)를 추가했다. 기존 평문 플래그는 캡션 글상자에 계속 거짓이라 F2·TSF·스타일 순서 등 한 문단 경로는 바뀌지 않는다. 문단 보기, 마지막 문단 편집 범위, 미저장 초안 복원이 이 플래그를 함께 본다.
- 시험 표적: `window::window_tabs_test::window_table_caption_test::story_draft_restart_test::g091_two_paragraph_text_box_selection_survives_forced_restart`, `...::g091_third_page_two_paragraph_text_box_selection_survives_forced_restart`, `preview::text_box_story_draft::tests::captioned_two_paragraph_text_box_view_and_draft_restore_in_both_formats`, 엔진 `rhwp::objects::tests::captioned_text_box_story_reports_only_its_own_paragraph_count_in_both_formats`. 회귀: 기존 `draft_text_box_*`, `explicit_v4_third_page_text_box_survives_forced_restart`, `recovery_store` 시험.

### N014

- 9·12·16문단 글상자에서 읽기 전용 문단 보기의 역방향 선택을 확인·취소하고 새 창에서 다시 여는 실제 Win32 시험을 작성했다(`...::story_draft_restart_test::n014_nine_to_sixteen_paragraph_view_reopens_directed_selection_in_both_formats`). 대화상자 높이와 `EM_GETLINECOUNT`가 16줄까지 맞는지는 이 시험으로 확인해야 한다.
- 캡션이 달린 2–16문단 글상자의 문단 보기와 선택 복원은 위 G091 항목과 같은 플래그로 열린다.

### 2차에도 남은 것과 이유

- **회전 글상자(G091·N014)**: 엔진이 변환이 있는 사각형을 `text_boxes`에 넣지 않아 선택 자체가 없다. 넣으면 같은 쪽의 `[item]` 단일 글상자 규칙과 기존 “회전은 문서만 복구” 시험의 전제가 바뀌고, 클릭 경계가 회전된 모양과 맞는지 렌더 트리로 확인해야 한다. 빌드 없이 경계와 캐럿 좌표를 정할 수 없어 구현하지 않았다.
- **표 셀 안 글상자(N014)**: 소유자가 본문 문단·컨트롤 주소(`BodyObjectAddress`)뿐이라 셀 경로를 담을 수 없다. 셀 경로를 가진 새 소유자 타입과 엔진 조회·편집 포트가 먼저 필요하다.
- **중첩 그룹 편집 선택(N014)·그룹 글상자 미저장 복원(G091)**: 중첩 그룹은 읽기 전용 보기·범위 복원만 있고 엔진에 중첩 자식 줄 교체가 없다. 그룹 자식 편집의 미저장 복원은 복구 레코드(52바이트)에 자식 번호와 클릭 지점을 담을 자리가 없어 새 복구 스키마가 필요하다.
- **한 문단 캡션 글상자**: 한 문단 경로는 F2·TSF·스타일 순서와 같은 `restorable_selection`을 공유해 이번에는 바꾸지 않았다.
- 정규 설치본의 게시 Win32 5, 한글 2024 비교는 기존과 같이 외부 환경이 필요하다.

### 2차에서 만진 공유 파일

`engine/rhwp-wrap/src/lib.rs`(`PageTextBox` 필드 추가), `engine/rhwp-wrap/src/rhwp/objects.rs`, `apps/editor-native/src/domain/model.rs`(`PageTextBox` 필드 추가), `adapters/rhwp_wrap.rs`(매핑 1줄), `adapters/recovery_store.rs`(검증 함수 분리), `recovery.rs`, `preview.rs`(필드 2개·모듈 선언·조건 4곳), `preview/rectangle_view.rs`(포커스 1줄), `render.rs`(`Frame::selected_object_bounds`), `window_paint.rs`(2줄), `window_pointer_drag.rs`(2줄), `window_document_view.rs`(호출 1줄), `view_preferences.rs`(모듈 선언 2개), `window_table_caption_test.rs`(모듈 선언 1개). `PageTextBox`나 `Frame`을 필드로 나열해 만드는 다른 세션 코드는 `captioned_story_paragraphs: None`, `selected_object_bounds: &[]`를 넣어야 한다.

## 3차 (회전 글상자 · 표 셀 안 글상자 · 중첩 그룹 편집과 그룹 초안 복원)

각 항목 전에 `claude/native-integration-20261201`를 합쳤다. 03:44 무렵 PC 비정상 종료로 커밋 전이던 `engine/rhwp-wrap/src/rhwp/cell_text_box.rs`가 NUL 바이트만 남아 지우고 다시 썼다. 커밋한 텍스트 파일에 NUL이 없음을 확인했다. 이 PC의 SSD 문제로 빌드·시험은 한 번도 실행하지 않았다. 아래 시험 표적은 모두 통합 쪽에서 돌려야 한다.

고정 엔진(`pinned-rhwp`)은 읽기만 했다. 셀 경로 편집(`insert_text_in_cell_by_path`/`delete_text_in_cell_by_path`에 표 셀→도형 글상자 두 단계 경로)과 템플릿 채우기 경로의 `GroupChild` 재귀가 이미 있어 엔진 소스 수정이 필요 없었다. 그래서 `engine/patches/`에는 새 패치를 넣지 않았다.

| 커밋 | 내용 |
| --- | --- |
| `0d8602a57` | G091·N014 회전 글상자 선택, 문단 보기, 미저장 복원 |
| `ee8f78f14` | N014 표 셀 안 글상자: 셀 경로 소유자, 엔진 조회·편집 포트, 문단 보기 선택 저장 |
| `0241c2086` | N014 중첩 그룹 한 줄 편집 선택, G091 그룹 자식 편집의 미저장 복원 |
| `e3b9c2e44` | 통합 브랜치 합류. `rhwp.rs` 모듈 선언 한 줄이 `rectangle_fill`과 충돌해 둘 다 남김 |

### 회전 글상자 (G091·N014)

- **엔진 투영**: `Page.rotated_text_boxes: Vec<PageRotatedTextBox>`(`owner`, 회전 전 `frame`, 시계 방향 `rotation`, 축 정렬 `bounds`, 1–16 `story_paragraphs`). 순수 회전만 받는다. 뒤집기·기울이기·배율, 잠금, 캡션, 그룹, 셀 안은 넣지 않는다. `hits()`는 y가 아래로 가는 쪽 좌표에서 시계 방향 회전의 역변환으로 회전 전 틀 안인지 본다.
- **분리한 이유**: 회전 글상자를 `text_boxes`에 넣지 않았다. 같은 쪽 `[item]` 단일 글상자 규칙, F2·TSF 한 문단 경로, 기존 “회전은 문서만 복구” 시험의 전제가 그대로 남는다.
- **선택과 보기**: 회전 틀 안을 누르면 선택된다(“회전한 글상자를 선택했습니다.”). 화면 캐럿은 그리지 않는다. 편집 대화상자와 문단 보기는 문단 전체를 쓴다. 선택 윤곽은 `ordered_object_bounds`의 축 정렬 경계로 그린다.
- **복구 기록**: `DraftTextBoxSelection::capture_rotated/restore_rotated`는 영역 `jueony.draft.text-box.rotated.v1`에 회전(1/100도)과 모든 문단을 묶는다. 예전 단일·여러 문단 기록과 지문이 달라 서로 받지 않는다. 그래서 예전 회전 기록은 계속 문서만 연다. 복원은 첫 쪽만 한다.
- 시험 표적: 엔진 `rhwp::objects::tests::rotated_frame_hits_follow_the_clockwise_page_rotation`, `...::rotated_direct_text_box_is_projected_apart_from_unrotated_boxes_in_both_formats`; 앱 `recovery.rs`의 `g091_rotated_selection_binds_rotation_and_rejects_other_record_kinds`, `preview::rotated_text_box::tests::rotated_text_box_selects_reads_and_restores_its_draft_in_both_formats`(시료는 `object-stories.hwpx`의 `rotationInfo`를 시험 안에서 15도로 바꿈).

### 표 셀 안 글상자 (N014)

- **새 소유자**: 엔진·앱 모두 `CellTextBoxAddress { table: BodyObjectAddress, cell, paragraph, control }`. 본문 주소(`BodyObjectAddress`)는 그대로 두고 셀 경로만 새 타입에 담았다. 앱 타입은 `BodyObjectAddress`에 serde·Hash가 없어 같은 파생만 붙였다.
- **엔진 투영과 포트**: `Page.cell_text_boxes: Vec<PageCellTextBox>`(`owner`, `bounds`, `story_paragraphs`). 표 잠금 없음, 셀 보호 없음, 사각형 잠금·캡션·그룹·회전·뒤집기 없음, 단위 행렬일 때만 넣는다. 문단 수 규칙(1–16)은 `objects::story_paragraph_count`로 회전 글상자와 함께 쓴다. `Document::cell_text_box_text(owner, paragraph)`와 `replace_cell_text_box_text(owner, paragraph, bytes, replacement)`를 더했다. 편집은 `[(표 컨트롤, 셀, 셀 문단), (도형 컨트롤, 0, 글상자 문단)]` 경로로 지우고 넣는다. 글자 모양과 레코드 지문, 다른 문단·자원·이웃 구역 보존을 확인하고 실패하면 되돌린다.
- **앱 사슬**: `DocumentEngine` 기본 메서드 2개 → `RhwpWrap` → `Editing::replace_cell_text_box_text`(`record_optional_change`, 실행 취소 가능) → `Host` → `Jueony`.
- **화면**: 셀 안 글상자를 누르면 선택된다(“표 셀 글상자를 선택했습니다.”). 그러면 “글상자 문단 보기”가 켜지고 읽기 전용 문단 보기가 열린다. 선택은 `cell-text-box.json`(스키마 1)에 문서 지문·세대·소유자·문단 글과 함께 저장되고, 다시 열면 복원된다. 셀 글상자가 선택되면 `has_rectangle_focus`가 본문 입력을 막는다.
- 시험 표적: 엔진 `rhwp::cell_text_box::tests::cell_text_box_is_projected_read_and_edited_by_cell_path_in_both_formats`; 앱 `view_preferences::cell_text_box_view::tests::cell_text_box_story_is_read_edited_and_its_view_restored_in_both_formats`; Win32 `window::window_tabs_test::cell_text_box_test::n014_cell_text_box_view_reopens_confirmed_selection_in_both_formats`. 시료 `apps/editor-native/tests/fixtures/cell-text-box.hwpx`(1×1 표 셀 안 글상자 1개)를 새로 넣었다.

### 중첩 그룹 편집 선택 (N014) · 그룹 자식 미저장 복원 (G091)

- **엔진 줄 교체**: `Document::replace_nested_group_text_line(format, point, hit, original, replacement)`. 직속 그룹 줄 교체와 같은 조건을 쓴다. 한 쪽·한 구역, UTF-16 길이 같음, 256바이트 이하, 제어 문자 없음, 바뀐 런 글 말고는 쪽 배치가 같아야 한다. 경로는 `Shape → GroupChild(바깥) → GroupChild(자식) → TextBox → Paragraph(0)`이다. 검사점과 되돌리기를 거친 뒤 같은 형식으로 다시 읽어 다른 모델 레코드와 자원이 같은지 확인한다.
- **앱 사슬**: `DocumentApprovals::replace_nested_group_text_line`(기본 `Unsupported`) → `RhwpWrap`(적중·글 재확인) → `Editing`(실행 취소 가능) → `Host`(미리 검사는 같은 형식 사본에서) → `Jueony`(`#[doc(hidden)]`).
- **화면**: 중첩 그룹 강조에서 “글상자 편집”이 켜진다. 대화상자는 읽기 전용 중첩 보기가 저장한 범위(`NestedGroupTextBoxView`)로 열린다. 그대로 확인하면 그 선택을 저장한다. 바꾸면 같은 형식 사본 검사 → 승인 상자 → 적용 순서로 간다. 탭·포커스·그룹 틀·원본·모델 세션 확인은 직속 그룹 편집과 같다.
- **그룹 초안 복원**: `DraftTextBoxSelection::capture_group/restore_group`은 소유자를 바깥 그룹으로 두고, 영역 `jueony.draft.group-child.v1`에 자식 경로(1–2단계)와 그 줄을 묶는다. 기존 52바이트 기록에 그대로 들어가 복구 스키마는 바꾸지 않았다. 2차 기록의 “새 스키마 필요” 판단을 클릭 지점을 저장하지 않는 방식으로 바꿨다. 직속·중첩 줄 편집이 적용되면 `Preview`가 그 자식과 줄 끝 캐럿을 기억한다. 글상자 선택 기록이 없을 때만 복구 스냅숏에 이 기록을 싣는다. 복원은 여러 문단·회전 판독기가 거절한 뒤 첫 쪽 글 런의 중심을 다시 적중한다. 같은 바깥 그룹·경로·줄인 자식을 찾으면 다른 곳을 누를 때까지 그 자식 윤곽(`restored_group_child_bounds`)을 그린다.
- 시험 표적: 엔진 `rhwp::nested_group_edit::tests::n014_nested_group_line_edit_keeps_the_path_and_reads_back_hwp`·`_hwpx`(시료는 기존 중첩 시험처럼 `grouped-textbox.hwpx` 첫 자식을 한 단계 안으로 옮김); 앱 `recovery.rs`의 `g091_group_child_selection_binds_the_child_path_and_line`, `preview::group_draft::tests::g091_edited_group_child_is_recovered_after_an_unsaved_restart_in_both_formats`. 중첩 편집 대화상자의 Win32 시험은 새로 쓰지 않았다(직속 그룹 편집에도 창 시험이 없다).

### 3차에도 남은 것과 이유

- **빌드·시험 미실행**: 위 시험 표적은 모두 작성만 했다. 회전 적중 계산, HWP 셀 경로 편집 후 재읽기, 중첩 템플릿 경로 재귀는 고정 엔진 코드를 읽고 판단한 것이라 통합 쪽 실행으로 확인해야 한다.
- **표 셀 글상자 편집 화면과 미저장 복원**: API와 실행 취소는 있지만 F2·TSF 입력과 편집 대화상자는 잇지 않았다. 복구 기록 소유자 칸이 본문 주소 3개 값뿐이라 셀·문단·컨트롤을 담으려면 새 기록 형식이나 별도 영역 지문이 필요하다.
- **회전 글상자**: 화면 캐럿과 둘째 쪽 이후 복원은 하지 않았다.
- **그룹 초안**: 복원은 자식 윤곽만 보여 주고 줄 안 캐럿은 없다. 그룹 자식에는 편집 캐럿 경로가 없다. 세 단계 이상 중첩 그룹은 엔진 적중이 없어 대상이 아니다.
- 정규 설치본의 게시 Win32 5와 한글 2024 비교는 외부 환경이 필요하다.

### 3차에서 만진 공유 파일

`engine/rhwp-wrap/src/lib.rs`(`Page` 필드 `rotated_text_boxes`·`cell_text_boxes`, 새 타입 `PageRotatedTextBox`·`CellTextBoxAddress`·`PageCellTextBox`, `Document` 메서드 3개, `PageRotatedTextBox::hits`), `engine/rhwp-wrap/src/rhwp.rs`(모듈 선언 2개, `Page` 리터럴, 수집 분기), `engine/rhwp-wrap/src/rhwp/objects.rs`(`story_paragraph_count`, `preview_rotated_text_box`), `apps/editor-native/src/domain/model.rs`(같은 필드·타입), `lib.rs`(내보내기), `adapters/rhwp_wrap.rs`, `adapters/engine_queries.rs`, `contracts.rs`(기본 메서드 2개), `contracts_queries.rs`(기본 메서드 1개), `domain/services/editing.rs`, `host.rs`, `jueony.rs`, `recovery.rs`, `preview.rs`(필드 `cell_text_box_focus`·`group_draft`·`restored_group_child`, 모듈 선언, 클릭 분기, 복구 스냅숏·복원 사슬), `preview/rectangle_view.rs`, `preview/group_child_order.rs`(마지막 대체 경계), `document_menu.rs`, `window_menu_dispatch.rs`, `window_object_commands.rs`(3줄), `window_document_view.rs`(모듈 선언·호출), `window_tabs_test.rs`(모듈 선언), `story_dialog.rs`, `view_preferences.rs`(모듈 선언), `agent_review.rs`, `Page`/`DocumentPage` 리터럴 파일(`accessibility.rs`, `layout_audit.rs`, `rectangle_object_mix.rs`, `render/text_formats.rs`). 쪽 구조체를 필드로 나열해 만드는 다른 세션 코드는 `rotated_text_boxes: Vec::new()`, `cell_text_boxes: Vec::new()`를 넣어야 한다.

## 4차 (3차까지 '남은 것' 중 코드 항목)

목록은 이 문서 맨 앞의 '4차 목록'이다. 각 항목 전에 `claude/native-integration-20261201`를 합쳤고 충돌은 없었다. 빌드·검사·시험은 이번에도 실행하지 않았다. 아래 시험 표적은 모두 작성만 했다.

| 목록 | 커밋 | 상태 |
| --- | --- | --- |
| 1 | `36b270e44` | 완료(작성) — 표 셀 글상자 마지막 문단 편집, 미저장 복원 |
| 2 | `d15f5b696` | 부분 — 줄 편집 대화상자가 기록된 캐럿을 연다. 복구 초안은 이름 없는 문서라 그룹 줄 편집 자체가 막혀 있다(아래) |
| 3 | `fd7266297` | 완료(작성) — 회전 글상자 초안을 그 글상자가 보이는 쪽에서 다시 연다 |
| 4 | `9680eb375` | 완료(작성) — 한 문단 캡션 글상자 |
| 5 | `10b148c0d` | 완료(작성) — N015 순서 첫 그리기 뒤 재확인 |
| 6 | `4097326d2` | 완료(작성) — 해제 실패 뒤 0바이트 클릭 |
| 7 | `de83f9725` | 완료(작성) — 두 단계 중첩 그룹 자식의 순서 선택 |
| 8 | `d88fad1c0`, `000f63e36` | 완료(작성) — 글 없는 직속 그룹 자식. 엔진 패치 1개 |
| 9 | — | 미착수 — 회전 글상자 화면 캐럿(아래 이유) |
| 10 | — | 미착수 — 세 단계 이상 중첩 그룹(아래 이유) |

### 1. 표 셀 안 글상자 편집과 미저장 복원 (N014·G091)

- **편집**: 셀 글상자가 선택된 상태에서 “글상자 마지막 문단 편집”(F2 포함)을 누르면 `window_cell_text_box_view.rs::edit_selected_cell_text_box`가 마지막 문단 편집 대화상자를 연다. 초기 선택은 미저장 초안 범위이고, 없으면 읽기 전용 보기 기록(`cell-text-box.json`)의 범위가 마지막 문단 안에 있을 때 그 범위를 옮겨 쓴다. 그대로 확인하면 보기 기록을 저장한다. 바꾸면 `Preview::apply_selected_cell_text_box_text`가 셀 경로 포트(`replace_cell_text_box_text`, 실행 취소 가능)로 적용한다. `window_object_commands.rs::edit_selected_text_box` 첫 줄에서 분기한다.
- **복구 기록**: `DraftTextBoxSelection::capture_cell/restore_cell`. 소유자 칸은 표 주소이고, 영역 `jueony.draft.cell-text-box.v1` 지문에 셀·셀 문단·도형 컨트롤과 모든 문단을 묶는다. 52바이트 기록 형식은 그대로다. 본문·여러 문단·회전·그룹 판독기는 이 지문을 받지 않는다.
- **복원**: `restore_untitled`의 검증 봉투 분기에서 여러 문단 → 회전 → 표 셀 → 그룹 순으로 판독한다. 표 셀 판독기는 복구 문서의 쪽(최대 64쪽, `preview/draft_pages.rs`)을 차례로 투영해 같은 표의 셀 글상자 중 지문이 맞는 것을 찾는다. 찾으면 그 쪽을 보여 주고(첫 쪽이 아니면 본문 캐럿을 그 표 문단 첫 위치로 옮김) 셀 글상자를 선택한다.
- 시험 표적: `recovery.rs`의 `g091_cell_text_box_selection_binds_the_cell_path_and_story`, `preview::cell_text_box::tests::g091_cell_text_box_edit_range_is_recovered_after_an_unsaved_restart_in_both_formats`.

### 2. 그룹 줄 편집 캐럿 (G091·N014)

- 직속·중첩 그룹 줄 편집 대화상자를 새 `story_dialog::edit_tracked_group_line`으로 바꿨다. 편집된 줄 기준 선택을 돌려준다. 초기 선택은 중첩 보기 기록 범위, 없으면 `Preview::group_draft_range`(같은 자식·경로·줄일 때의 기록 캐럿)다. 적용 뒤 `set_group_draft_range`로 대화상자 선택을 기록한다.
- `group_draft_range`는 문서 판 번호를 보지 않는다. 지문이 그룹·경로·줄을 묶으므로 저장이 판만 바꿔도 범위가 남는다.
- **남은 제한**: 복구 초안은 이름 없는 문서다. 그룹 강조·줄 편집은 검증된 원본 파일(`view_source`, `hold_verified_source`)을 요구하므로, 복구 직후에는 윤곽만 보이고 캐럿 범위는 다른 이름으로 저장한 뒤 같은 자식을 편집할 때 제시된다. 이름 없는 문서에서 그룹 줄 편집을 허용하는 것은 원본 검증 규칙을 바꾸는 일이라 하지 않았다.
- 시험 표적: `preview::group_draft::tests::g091_edited_group_child_is_recovered_after_an_unsaved_restart_in_both_formats`(범위 제시·이동 단언 추가).

### 3. 회전 글상자의 둘째 쪽 이후 복원 (G091)

- 회전 지문이 소유자·회전·모든 문단을 묶으므로 쪽 증거 없이 어느 쪽에서든 기억·제시·스냅숏을 허용했다. 복원은 `draft_pages.rs`로 쪽을 차례로 투영해 그 소유자의 회전 글상자가 한 번 보이는 첫 쪽을 연다.
- 시험 표적: `preview::rotated_text_box::tests::g091_rotated_text_box_draft_reopens_on_its_second_page_in_both_formats`(시료는 회전 사각형을 쪽 나눔 문단으로 옮긴 `object-stories.hwpx`). 기존 첫 쪽 시험은 그대로다.

### 4. 한 문단 캡션 글상자 (N014·G091)

- 엔진 `captioned_story_paragraphs`를 1–16문단으로 넓혔다. 캡션 글상자는 `restorable_selection` 등 평문 플래그가 계속 거짓이라 F2 캐럿·TSF 경로는 바뀌지 않는다.
- 앱 `preview/captioned_text_box.rs`: 같은 쪽에 한 번 보이는 한 문단 캡션 글상자면 편집 대화상자가 저장된 선택(`TextBoxView`)을 열고 저장한다. 미저장 범위는 한 문단 기록(`capture`)을 쓴다. 이전 실행기는 이 글상자를 지원하지 않으므로 문서만 연다. 첫 쪽만 지원한다.
- 시험 표적: 엔진 `rhwp::objects::tests::captioned_text_box_story_reports_only_its_own_paragraph_count_in_both_formats`(1문단 추가), 앱 `preview::text_box_story_draft::tests::captioned_one_paragraph_text_box_keeps_its_edit_selection_and_draft_without_f2_in_both_formats`.

### 5. N015 순서 첫 그리기 재확인

- 열 때 사각형 4–32개·사각형 혼합·그룹 자식 순서가 복원되면 `DocumentViewBinding::ordered_restore`에 탭·업무·검증된 파일 세대를 남긴다. `paint`가 `EndPaint` 뒤 `recheck_ordered_restore_after_paint`를 한 번 불러, 첫 그림 뒤 범위가 달라졌으면(파일 교체·업무 전환) 순서를 지우고 다시 그린다.
- 시험 표적은 새로 쓰지 않았다. 기존 `n015_mixed_restore_rejects_source_replacement_at_first_paint_in_both_formats`와 같은 방식의 창 시험이 필요하다.

### 6. 해제 실패 뒤 0바이트 클릭 (N015)

- `rectangle_set_view::persist`가 해제 쓰기에 실패한 기록을 `StaleOrders`로 돌려준다. 이어지는 본문 캐럿 저장에서 그 기록이 자기 캐럿으로 받아들일 캐럿(활성 사각형 기준 문단 0바이트)이면 캐럿을 저장하지 않는다. 다음 열기에는 본문 캐럿이 없어 순서를 복원하지 않는다. 그 캐럿 하나만 잃는다. 보기 기록 스키마는 바꾸지 않았다.
- 시험 표적: `window::window_tabs_test::rectangle_set_test::n015_stale_rectangle_set_does_not_return_for_a_zero_byte_body_click`(기존 시험을 `exercise_stale_rectangle_set(head)`로 나눔).

### 7·8. 그룹 자식 순서 확장 (N015)

- 기록 `group-child-order.json`의 고르기 항목에 선택 필드 `nested`(중첩 그룹 안 자식), `shape`(도형으로 고른 자식)를 더했다. 둘 다 없을 때 직렬화하지 않아 직속 글 자식만 고른 기록은 이전 바이트와 같다. 새 필드가 있는 기록은 이전 실행기가 읽지 않는다(`deny_unknown_fields`). 같은 자식을 글과 도형으로 두 번 고르면 거절한다.
- 미리보기 고르기는 `GroupChildHit { Text(GroupTextHit), Shape(DirectGroupShapeHit) }`로 바뀌었다. Ctrl+클릭은 글 런 적중을 먼저 보고, 없으면 도형 적중을 쓴다. 재열기 때 각 지점을 같은 방식으로 다시 적중한다.
- **엔진 패치**: `engine/patches/z×226-n015-gchild.patch`. 고정 엔진은 글상자가 있는 직속 그룹 사각형에만 출처 표시를 달아 글 없는 도형을 적중할 수 없었다. 패치는 `RenderNode::direct_group_child_source`를 더하고 `shape_layout.rs`에서 루트 그룹의 모든 직속 자식(종류 무관)에 붙인다. `render_tree.rs`·`shape_layout.rs`를 고치는 기존 패치는 z가 168개 이하라 이 패치가 뒤에 적용된다. LF, 끝 공백 없음. `git apply --check`는 돌리지 않았다.
- 래퍼 `rhwp/group_shape_hit.rs::direct_group_shape_hit`, 앱 사슬(`DocumentReads` 기본 `None` → `RhwpWrap` → `Host` → `Jueony`).
- 시험 표적: `view_preferences::group_child_order::tests::n015_group_child_order_keeps_nested_children_apart_from_direct_ones`, `...::n015_group_child_order_keeps_shape_picked_children`, 엔진 `rhwp::group_shape_hit::tests::n015_direct_group_children_are_hit_with_or_without_text_in_both_formats`(패치 적용 필요). 기존 `n015_group_children_keep_ctrl_click_order_across_reopen` 회귀.

### 9·10. 미착수와 이유

- **회전 글상자 화면 캐럿(9)**: 래퍼의 쪽 글 런 투영이 `run.rotation == 0.0`만 받아 회전 글상자의 글 런이 쪽에 없다. 캐럿을 그리려면 회전 런 투영, 렌더러의 회전 캐럿, TSF 회전 기하, 회전 글상자 직접 입력이 함께 필요하다. 이번 차수에서는 하지 않았다.
- **세 단계 이상 중첩 그룹(10)**: 고정 엔진의 중첩 출처 표시는 루트 그룹 바로 아래 그룹 하나와 그 안의 사각형 하나(`[child, 0]`, 그룹 수준 1·2)에만 붙는다. 더 깊은 경로를 표시하려면 `shape_layout.rs`의 재귀 그룹 배치에 경로를 전달하는 엔진 패치가 필요하다. 그 뒤에 래퍼 적중·보기 기록(현재 두 칸 경로)·대화상자를 늘려야 한다.
- 외부 환경 항목(정규 설치본 게시 Win32 5, 한글 2024 비교)은 그대로 외부 환경이 필요하다.

### 4차에서 만진 공유 파일

`engine/rhwp-wrap/src/lib.rs`(`DirectGroupShapeHit`, `Document::direct_group_shape_hit`), `engine/rhwp-wrap/src/rhwp.rs`(모듈 선언 1줄), `engine/rhwp-wrap/src/rhwp/objects.rs`(캡션 문단 수 범위 1줄·시험), `engine/patches/`(새 패치 1개), `apps/editor-native/src/domain/model.rs`(`DirectGroupShapeHit`), `lib.rs`(내보내기 1줄), `contracts_queries.rs`(기본 메서드 1개), `adapters/rhwp_wrap.rs`, `adapters/engine_queries.rs`, `host.rs`, `jueony.rs`, `recovery.rs`, `story_dialog.rs`(함수 1개), `preview.rs`(필드 1개 추가·1개 형 변경, 모듈 선언 2개, 복구 사슬 2곳, 조건 2곳), `window_document_view.rs`(`DocumentViewBinding` 필드 1개와 리터럴 2곳, 저장 경로 2줄), `window_paint.rs`(1줄), `window_object_commands.rs`(직속 그룹 편집 대화상자, 셀 분기 3줄), `window_rectangle_set_test.rs`. `DocumentViewBinding`을 필드로 나열해 만드는 다른 코드는 `ordered_restore: RefCell::new(None)`을 넣어야 한다.

## 5차 (4차 목록 9·10번)

시작 전과 항목마다 `claude/native-integration-20261201`를 합쳤고 충돌은 없었다. 빌드·검사·시험과 `git apply --check`는 실행하지 않았다. 래퍼 크레이트가 2021판이라 새 엔진 코드에는 let 체인을 쓰지 않았다.

| 목록 | 커밋 | 상태 |
| --- | --- | --- |
| 10 | `32fd8bc69`(엔진 패치·래퍼), `6ee13c6ad`(앱) | 완료(작성) — 세 단계 이상 중첩 그룹 글상자의 선택·읽기 전용 보기·선택 재열기 |
| 9 | `47ec87097` | 부분 — 회전 한 줄 글상자의 복원 캐럿 표시. 입력은 열지 않았다 |

### 10. 세 단계 이상 중첩 그룹 (N014)

- **엔진 패치** `engine/patches/z×229-n014-deep.patch`: `RenderNode::deep_group_rectangle_source`(`DeepGroupRectangleSource { section, paragraph, control, path }`)를 더한다. `shape_layout.rs`의 루트 그룹 자식 배치 뒤 `mark_deep_group_rectangles`가 모델 그룹과 렌더 그룹 노드를 같은 순서로 짝지어 내려가며, 세 단계 이상 아래에 있는 글상자 사각형에 전체 자식 경로를 붙인다. 어느 그룹이든 렌더 자식 수가 모델 자식 수와 다르거나 변환(기울이기·배율)이 있으면 그 아래는 표시하지 않는다. 두 단계는 기존 중첩 표시의 몫이라 붙이지 않는다. `render_tree.rs`·`shape_layout.rs`를 고치는 앞 패치는 z가 226개 이하라 이 패치가 뒤에 적용된다. LF, 끝 공백 없음.
- **래퍼** `rhwp/deep_group.rs::deep_group_text_view`: 클릭 지점의 글 런 하나에서 표시가 있는 사각형까지 올라가 그 사이가 글상자·줄 노드뿐인지 본다. 렌더 그룹 수가 경로 길이와 같고 모두 같은 루트 컨트롤인지도 본다. 모델 경로를 따라 내려가 한 문단 평문 전체 줄, 잠금·캡션·회전·뒤집기 없음을 확인한다. 3–8단계까지 받는다. 이를 위해 `objects.rs`의 `with_group_run`, `verified_group_run`, `plain_text_box_paragraph`를 `pub(super)`로 넓혔다.
- **앱**: `DeepGroupTextHit`, `DocumentReads::deep_group_text_view`(기본 `None`) → `RhwpWrap` → `Host` → `Jueony`. 미리보기는 클릭(`begin_text_drag`, 표 셀 글상자 분기 다음)으로 `deep_group_focus`를 잡는다. 그 뒤 “글상자 문단 보기”가 켜지고 `window_deep_group_view.rs`가 읽기 전용 줄 보기(`inspect_nested_group_text_box`)를 연다. 확인한 선택은 새 기록 `deep-group-text-box.json`(스키마 1)에 문서 지문·루트 그룹·경로·줄과 함께 저장되고, 같은 줄을 다시 볼 때 복원된다. 선택은 쓸 때마다 저장된 클릭 지점을 다시 적중해 같은 경로·줄일 때만 유효하다. `has_rectangle_focus`가 본문 입력을 막고 `ordered_object_bounds`가 윤곽을 그린다.
- **하지 않은 것**: 깊은 그룹 줄의 편집과 미저장 복원은 넣지 않았다. 직속·두 단계 편집은 템플릿 경로 단계를 고정 길이로 쓰므로 같은 방식으로 늘릴 수 있으나 이번 범위 밖이다.
- 시험 표적: 엔진 `rhwp::deep_group::tests::n014_deep_group_line_is_read_with_its_whole_path_hwp`·`_hwpx`(3·4단계, 두 단계는 받지 않음, 패치 적용 필요). 앱 `view_preferences::deep_group_text_box_view::tests::n014_deep_group_view_binds_the_root_group_path_and_line`. 창 시험은 쓰지 않았다.

### 9. 회전 글상자 캐럿 (N014)

- 이 편집기의 렌더러는 쪽 글 런을 회전 없이 그린다. 회전 글상자 안의 글 런도 회전 전 틀 안 좌표로 쪽 글 런에 들어가므로, 캐럿을 그 런 위에 두면 화면 글자와 맞는다. 이 판단은 고정 엔진의 투영 코드(`run.rotation`은 글자 회전이고 도형 회전은 사각형 변환에 있음)를 읽고 한 것이라 실제 화면으로 확인해야 한다.
- **엔진**: `PageRotatedTextBox::story_runs`를 더했다. 한 문단 회전 글상자는 평문 글상자와 같은 증명(`owned_direct_story_runs`)으로 자기 런 범위를 남긴다. 이 함수는 소유자와 바깥 경계를 따로 받도록 바꿨다. 회전 글상자의 바깥 경계는 회전 전 틀이다.
- **앱**: `Preview::rotated_text_box_caret`는 선택된 한 문단 회전 글상자에 접힌 미저장 범위가 있을 때 그 위치(UTF-16)를 돌려준다. `window_paint.rs`가 이를 그리기 틀의 선택 글상자·캐럿으로 넘기고, `render.rs`는 선택 증명을 평문 글상자에서 못 찾으면 회전 글상자에서 찾는다. F2 캐럿 모드·TSF 입력·캐럿 이동은 회전 글상자에 열지 않았다. 입력 경로(`insert_at_selected_text_box_caret` 등)가 단일 평문 글상자만 받기 때문이다.
- **부분인 이유**: 캐럿은 보이지만 그 자리에서 입력할 수 없다. 여러 문단·여러 줄 회전 글상자에는 캐럿을 그리지 않는다. 엔진 렌더(인쇄·PDF)는 회전해서 그리므로 그쪽 화면과는 위치가 다르다.
- 시험 표적: 앱 `preview::rotated_text_box::tests::n014_rotated_one_line_box_shows_its_restored_caret_in_both_formats`. 엔진 회귀: 기존 `rotated_*`, `captioned_*`, 직속 글상자 `story_runs` 시험(도우미 서명 변경).

### 5차에서 만진 공유 파일

`engine/rhwp-wrap/src/lib.rs`(`DeepGroupTextHit`, `Document::deep_group_text_view`, `PageRotatedTextBox::story_runs`), `engine/rhwp-wrap/src/rhwp.rs`(모듈 선언 1줄, 회전 런 기록), `rhwp/objects.rs`(가시성 3곳, 회전 리터럴 2곳), `rhwp/cell_search_geometry.rs`(도우미 서명), `engine/patches/`(새 패치 1개), `apps/editor-native/src/domain/model.rs`(`DeepGroupTextHit`, `PageRotatedTextBox::story_runs`), `lib.rs`(내보내기), `contracts_queries.rs`(기본 메서드 1개), `adapters/rhwp_wrap.rs`, `adapters/engine_queries.rs`, `host.rs`, `jueony.rs`, `preview.rs`(필드 1개·모듈 선언·클릭 분기·초기화), `preview/rectangle_view.rs`(1줄), `preview/group_child_order.rs`(1줄), `view_preferences.rs`(모듈 선언), `document_menu.rs`(1줄), `window_document_view.rs`(모듈 선언·호출), `window_paint.rs`(선택 글상자·캐럿 입력), `render.rs`(선택 증명 조회). `PageRotatedTextBox`를 필드로 나열해 만드는 다른 코드는 `story_runs: None`을 넣어야 한다.

## 6차 (깊은 그룹 편집, 회전 글상자 입력)

시작 전에 통합 브랜치(`29d344a0d`)를 합쳤다. 빌드·시험은 실행하지 않았다.

- **깊은 그룹 줄 편집과 미저장 복원** — `82e2cdac5`(엔진), `6471a48e2`(앱). 엔진 `replace_deep_group_text_line`은 두 단계 편집과 같은 검사(같은 UTF-16 길이, 쪽 배치, 같은 형식 재읽기)를 쓴다. 템플릿 경로는 단계마다 `GroupChild`를 하나씩 넣어 늘렸다. 앱은 `DocumentApprovals` 기본 `Unsupported`부터 `RhwpWrap`·`Editing`(실행 취소 가능)·`Host`(같은 형식 사본 미리 검사)·`Jueony`까지 잇는다. “글상자 마지막 문단 편집”은 선택된 깊은 그룹 줄에서 편집 대화상자를 열고, 승인 뒤 적용한다. 그룹 초안 기록(`capture_group`)의 경로는 1–8단계로 넓혔고, 복원하면 깊은 줄이 다시 선택된다. 다음 편집은 기록된 캐럿에서 열린다. 시험: 엔진 `rhwp::deep_group::tests::n014_deep_group_line_edit_keeps_the_path_and_reads_back_hwp`·`_hwpx`, 앱 `recovery.rs`의 `g091_group_child_selection_binds_the_child_path_and_line`(깊은 경로 추가, 세 단계 거절 단언은 아홉 단계로 바꿈). 깊은 그룹 HWPX 시료를 앱에서 만들 수 없어 미리보기·창 수준 시험은 없다.
- **회전 한 줄 글상자 입력** — `46d97d47c`. 복원 캐럿이 보이는 회전 한 줄 글상자를 캐럿 대상으로 받는다. 그 위에서 F2를 누르거나 문자·숫자 키를 치면 그 캐럿에서 캐럿 모드가 시작된다. 입력 한 글자는 기존 글상자 캐럿 경로로 편집 하나가 되고, 캐럿 모드의 Ctrl+Z는 그 편집을 되돌린다. 되돌린 뒤에도 캐럿이 남는다. 시험: `preview::rotated_text_box::tests::n014_rotated_one_line_box_takes_typing_at_its_restored_caret_in_both_formats`.
- 남은 제한: 회전 글상자에서 좌우 화살표 이동과 IME 조합 입력은 하지 않는다(커밋된 WM_CHAR만 받음). 그룹 줄 편집은 구역 정의가 든 첫 문단의 그룹을 엔진 템플릿 채우기가 거절하므로 그대로 거절된다. 복구 초안은 이름 없는 문서라 그룹 줄 편집은 다른 이름으로 저장한 뒤에만 할 수 있다.
