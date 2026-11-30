# NR-18 글상자·개체 선택 복원 구현 기록 (2026-12-01)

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
