# NR-11 앱 쪽 구현 · N013 스타일마당, G038 순서 이동, N022 여백 복합키

## 4차 목록 (2026-12-01, `6db17e4fb` 합친 뒤)

통합 담당의 4차 지시로 이 노트의 남은 것 중 외부 환경(한글 2024)이 아닌 코드 항목을 이어서 구현한다. 결과는 맨 아래 '4차' 절에 적는다. 빌드·시험은 돌리지 않는다.

1. **N012 공유 정의 분리 흐름.** 지시에는 N013으로 적혀 있으나 '별도 모양 만들기'는 글자 스타일 정의 편집(1707, N012)의 공유(`SharedWithStyles`) 단계다. 분리를 승인하면 이 모양을 쓰는 기존 글자 목록을 보여 주고, 이 스타일로 옮길 범위를 사용자가 고른다. 분리와 고른 범위 이동을 한 Undo 단계로 묶는다.
2. **N012·G038 번호·글머리표 참조(`ReferencedByResources`).** 정의 편집 전 분리를 연다. 스타일의 글자는 모두 새 레코드로 옮기고, 번호 머리·글머리표는 기존 모양을 유지한다. 같은 상태의 문단 스타일 순서 이동(G038)은 번호·글머리표가 스타일 ID가 아닌 글자 모양 ID를 가리키므로 막히지 않아야 한다. 이를 래퍼 시험으로 고정한다.
3. **N012 모든 이야기의 연결 범위.** 래퍼가 머리말·꼬리말·각주·미주·글상자·캡션·바탕쪽까지 옮기므로, 메뉴가 그런 참조에서 멈추던 거절을 없앤다. 확인 창에 이야기별 개수를 보여 준다.
4. **G038 앱 시험 시료의 코드 생성.** `g038_native_all_owner_style_order_in_both_formats`의 `owner-order.{hwp,hwpx}`를 시험이 직접 만들게 해 `#[ignore]`를 푼다.
5. **G038 덧말·숨은 설명·메모 시료.** 합성 모델 시험만 있던 영역을 실제 저장·재열기 문서로 확인하는 래퍼 시험을 만든다.
6. **G038 1×1 표 계획 증명.** nr11-style-defs 노트가 넘긴 질문이다. `g038_refuses_opaque_style_records_and_special_stories`의 1×1 표가 전체 순회 경로에서 왜 증명에 실패하는지 확인하고, 옮겨야 하는지 정한다.
7. **N013 저장 전 문서의 번호 선언(1705).** 저장 형식이 없는 문서도 HWP·HWPX 두 사본의 저장 정의가 프로필과 같을 때 번호를 배정한다. 배정은 창 세션에 둔다.

남는 것으로 본 항목: HWP 바탕쪽 원시 레코드 저장(엔진 저장기 범위, 6번 조사 뒤 판단), N012 Agent 경로(nr21-agent-loop 담당 파일), 한글 2024 대조(외부 환경 필요).

2026-12-01 · 브랜치 `claude/nr11-gallery-a91dd2` (기준 `e9481b385`). **구현만 했고 빌드·시험은 실행하지 않았다.** 이 worktree에는 `build/`·`upstream/`·`.tools/`가 없다. 시그니처는 기존 코드를 읽어 맞췄다. 아래 시험은 통합 담당의 합본 빌드에서 처음 실행할 표적이다. 래퍼(`engine/rhwp-wrap`)는 수정하지 않았다.

| ID | 상태 | 요약 |
| --- | --- | --- |
| N013 | 구현 완료 · 미검증 | 1899 가져오기만/바로 적용 구분, 원본 교체 거절. 새 메뉴 1705로 프로필 번호 선언 일괄 적용 |
| G038 | 구현 완료 · 미검증 | 순서 이동 뒤 같은 스타일로 관리 창을 다시 열어 연속 이동. 이동마다 한 편집과 한 Undo |
| N022 | 부분 구현 | Ctrl+F7/F8 방향을 프로필 설정(메뉴 1706)으로 선택. 한글 2024 대조 하니스는 외부 환경 필요 |

## N013 스타일마당과 사용자 번호키 재할당

### 사용자 동작

- **가져오기만과 바로 적용의 구분**(메뉴 1899 `ImportStyleGallery`). 가져오기를 승인하면 정의 추가가 한 편집이다. 이어지는 목록에서 '가져오기만 완료'를 고르거나 목록을 닫으면 본문을 바꾸지 않고 "기관 스타일 정의만 가져왔습니다"를 표시한다. 기존에는 가져오기 알림만 남아 본문 적용 여부가 드러나지 않았다. 적용을 고르면 두 번째 편집으로 선택 문단에 적용하므로 Undo가 적용과 가져오기를 하나씩 되돌린다.
- **원본 교체 거절**. 바로 적용 직전에 열린 문서의 원본 파일을 다시 확인한다(`hold_verified_source`). 목록이 열린 동안 원본이나 선택이 바뀌면 적용하지 않는다. "가져온 정의는 문서에 남아 있습니다"라고 알린다. 승인 창이 열린 동안 프로필 JSON이 바뀌는 경우는 기존 `with_reviewed_gallery_source`의 바이트·파일 ID 대조로 거절한다. 새 시험이 이 경로를 실창에서 다시 확인한다.
- **프로필 번호 선언 일괄 적용**(새 메뉴 1705 '기관 프로필 번호 선언 적용…'). 프로필 JSON을 고르면 선언(`shortcuts`)마다 다음을 확인한다.
  - 프로필 안에서 그 이름의 정의가 하나인지
  - 정의가 문단 스타일이고 가져오기 지원 범위 안인지
  - 같은 스타일을 두 번호에 선언하지 않았는지
  - 문서에 그 이름의 문단 스타일이 하나인지, 기본 스타일이 아닌지
  - 문서의 저장 정의가 프로필 정의와 같은지. 서식·영문 이름·다음 스타일 이름을 비교한다. 저장 정의는 엔진의 휴대용 내보내기로 읽고, 프로필과 같은 정규화를 거친다.
- 선언 하나라도 해결되지 않으면 읽기 전용 검토 창에 선언별 사유를 보여 주고 아무 번호도 바꾸지 않는다(전부 또는 전무). 모두 해결되면 확인 창에 업무·문서·기관·프로필 ID·원본 SHA-256·번호별 변경 전후를 보여 준다.
- 승인한 뒤에는 프로필을 다시 읽어 선언 해석 결과가 같은지 확인한다. 승인 도중 프로필이 교체되면 거절한다. 이어서 번호를 한 번에 바꾼다. 선언된 스타일이 다른 번호에 있었다면 그 번호는 기본 동작으로 돌아간다. 선언하지 않은 번호는 유지한다.
- 저장된 문서에서는 기존 번호 배정과 같은 저장소(문서·업무·SHA-256 결속)에 저장해 재시작 뒤에도 복원한다. 변경 사항이 없으면 "이미 모두 적용되어 있습니다"로 끝낸다.
- 미리보기(1701)의 안내 문구를 "번호 선언은 '기관 프로필 번호 선언 적용…'에서 확인한 뒤에만 배정합니다."로 바꿨다.

### 바꾼 파일

- `apps/editor-native/src/workspaces/style_gallery_preview.rs`: `PortableShapes`, `GalleryShortcutDefinition`, `GalleryShortcutDeclaration`, `stored_portable_shapes`, `WorkspaceStore::with_reviewed_gallery_shortcuts`
- `apps/editor-native/src/workspaces/mod.rs`: crate 내부 재수출 한 줄
- `apps/editor-native/src/user_style_shortcuts.rs`
  - 타입 `DeclaredShortcutStatus`, `DeclaredShortcut`, 함수 `declared_slots`
  - `UserStyleShortcuts::review_declared`, `replace_declared`
  - `ShortcutError::ProfileChanged`, `ProfileUnavailable`
- `apps/editor-native/src/host.rs`: `stored_portable_paragraph_shapes`. 파일을 쓰지 않는 내보내기 비교다.
- `apps/editor-native/src/preview/body_style_selection.rs`: `review_gallery_style_shortcuts`, `replace_declared_user_style_shortcuts`, `apply_imported_body_style_selection`
- `apps/editor-native/src/window_body_style.rs`: 가져오기 뒤 목록의 알림, 원본 확인 적용, 미리보기 문구, 새 모듈 선언
- 새 파일
  - `apps/editor-native/src/window_gallery_style_shortcuts.rs`: 메뉴 1705 흐름
  - `apps/editor-native/src/window_gallery_style_shortcuts_test.rs`
- `apps/editor-native/src/document_menu.rs`·`window.rs`: 1705 등록과 분기 한 줄씩

### 합본 빌드에서 실행할 시험

- 라이브러리 `user_style_shortcuts::tests`
  - `n013_declared_digits_bind_atomically_and_release_moved_styles`: 오래된 슬롯, 중복 스타일·번호, 기본 스타일 거절. 거절 시 배정 불변.
  - `n013_profile_declarations_resolve_against_stored_definitions_in_both_formats`: 엔진 내보내기로 만든 프로필에서 확인한다.
    - 가져오기 전에는 '문서에 없음', 가져온 뒤에는 '일치'
    - 영문 이름 또는 정렬이 다르면 '다른 정의'
    - 중복 선언·없는 이름을 판정하고, 승인 뒤 교체된 프로필은 `ProfileChanged`
    - 일괄 배정 키를 적용해 확인
- 앱 `native-isolated-desktop-tests` `window::window_body_style::gallery_style_shortcuts::tests`
  - `n013_gallery_import_only_and_apply_are_separate_edits_in_both_formats`: HWP·HWPX에서 다음을 확인한다.
    - 승인 취소, 승인 중 프로필 교체 거절
    - 가져오기만 한 경우 한 편집과 알림, 저장·재열기, 한 Undo
    - 바로 적용한 경우 두 편집, 저장·재열기, Undo 두 단계와 Redo
    - 변경된 문서에서는 파일 선택 창이 열리지 않고, 원본·프로필 바이트는 그대로
  - `n013_gallery_declared_digits_apply_in_one_approval_in_both_formats`: HWP·HWPX에서 다음을 확인한다.
    - 스타일이 없는 문서의 검토 목록, 선언 없는 프로필, 같은 이름의 다른 정의 거절
    - 확인 창 내용과 거절, 승인 중 프로필 교체 거절
    - 승인 후 저장소 기록, 재실행 시 '이미 적용'
    - Ctrl+2 적용·Undo, 재열기 후 복원 적용, 저장·재열기
- 회귀 표적
  - `n013_saved_gallery_basics_leave_spacing_color_and_next_unconfirmed`: 바뀐 문구를 단언한다.
  - `n013_native_gallery_preview_is_read_only`, `n013_native_user_style_digits_require_confirmation_and_preserve_scope`, `n013_session_*`
  - `document_menu::tests::win32_menu_ids_match_only_genuine_menu_commands`

### 남은 것

- 빌드·실행 미확인. 특히 저장 정의의 휴대용 내보내기와 프로필 정의가 같은 형식의 가져오기·재열기 뒤 정확히 같아지는지는 실행으로만 확인할 수 있다. 엔진 내보내기의 정규화가 다르면 `DefinitionDiffers`가 나온다. 시험 `n013_profile_declarations_resolve_…`가 이 경로를 먼저 드러낸다.
- 빈 새 문서(저장 전)의 기관 스타일 적용은 기존 계획대로 별도 형식 계약이 필요하다. 1899는 저장된 깨끗한 문서에서만 동작한다.
- 한글 2024와의 결과 비교는 외부 환경 필요.

## G038 스타일 순서 이동과 참조 재배치

### 사용자 동작

- '문단 스타일 관리…'(1582)에서 위·아래로 이동하면 기존에는 창이 닫혔다. 이제 같은 스타일의 새 위치로 관리 창이 다시 열려 한 스타일을 여러 칸 연속 이동할 수 있다.
- 다시 열린 창은 그때의 문서 리비전·서식 대상·인접 정의를 새로 캡처하고 다음 스타일 표시도 갱신한다. 이동마다 기존 래퍼 `move_paragraph_style` 경로를 지나 한 편집과 한 Undo가 된다. 취소하거나 IME 조합이 시작되면 다시 열지 않는다.
- 기존 소유 범위(본문·직속 특수 영역·평면 표·중첩 리프·사각 글상자)와 보호 거절은 래퍼가 그대로 판정한다.

### 바꾼 파일

- `apps/editor-native/src/window_body_style.rs`
  - `rename_body_style`의 반복과 `choose_style_rename(…, preselected, …)`
  - 시험 도우미 `STYLE_ORDER_CHAIN`·`STYLE_ORDER_REOPENED`. 기존 시험에서 다시 열린 관리 창은 자동으로 닫힌다.

### 합본 빌드에서 실행할 시험

- `window::window_body_style::tests::g038_native_style_manager_reopens_for_consecutive_moves`: HWP·HWPX에서 확인한다.
  - 두 번 연속 아래로 이동
  - 다시 열린 창의 스타일 이름·ID
  - 리비전 +2, 단계별 저장·재열기
  - 이름·ID 교환, 다음 스타일 링크, 두 문단 참조
  - Undo 두 단계와 그 이상의 Undo 무변경, Redo 두 단계, 원본 불변
- 회귀: `g038_native_style_order_roundtrips_and_undoes_once`와 `g038_native_*` 전부. 이동 뒤 다시 열린 창을 타이머가 닫는지 확인한다.

### 남은 것

- 체크리스트가 적은 남은 범위(레거시 순회의 캡션·복합·혼합 특수 영역 전체, 한글 비교)는 래퍼 소유 판정 확장이 필요하다. 래퍼 수정은 이번 지시 범위 밖이라 하지 않았다. 한글 비교는 외부 환경 필요.

## N022 문단 여백 복합키의 한글 차이 해결

### 사용자 동작

- 공개 단축키 표는 Ctrl+F7을 양쪽 여백 감소로 적는다. 한글 2024 설치본이 저장한 기존 증거는 증가로 기록한다. 이 차이를 '문단 양쪽 여백 키 방향 (Ctrl+F7/F8)…'(새 메뉴 1706)에서 고른다.
- 확인 창에 현재와 바뀔 방향을 보여 준다. 승인하면 프로필의 `paragraph-margin-keys.json`에 저장한다. 재시작 뒤에도 같은 방향을 쓴다.
- 기본값은 기존 동작(설치본: Ctrl+F7 증가)이다. 다른 복합키(Ctrl+Alt+F5–F8, Ctrl+F5/F6, Ctrl+Shift+G/D/F/I)와 열린 문서는 바뀌지 않는다.
- 손상된 설정 파일은 선택으로 읽지 않고 기본 방향을 쓴다. 메뉴도 덮어쓰지 않고 오류를 알린다. 확인 창이 열린 동안 다른 창이 설정을 바꿨으면 저장하지 않는다.
- 키 표를 순수 함수 `measure_for_chord`로 분리해 창 없이 한글 저장 결과와 키별로 대조할 수 있게 했다.

### 바꾼 파일

- `apps/editor-native/src/window_paragraph_measure.rs`: `BothMarginKeys`, `measure_for_chord`. `measure_shortcut`의 시그니처는 그대로다.
- 새 파일
  - `apps/editor-native/src/window_paragraph_margin_keys.rs`: 설정 저장·캐시·메뉴 흐름
  - `apps/editor-native/src/window_paragraph_margin_hancom_test.rs`
- `apps/editor-native/src/window_paragraph_measure_test.rs`: 시험 추가
- `apps/editor-native/src/document_menu.rs`·`window.rs`: 1706 등록과 분기 한 줄씩

### 합본 빌드에서 실행할 시험

- 앱 기본 시험 `window::window_paragraph_measure::margin_keys::tests::n022_both_margin_key_setting_roundtrips_and_rejects_damaged_files`
- 앱 `native-isolated-desktop-tests` `window::window_paragraph_measure::tests::n022_both_margin_key_direction_is_a_profile_setting`: HWP·HWPX에서 확인한다.
  - 기본 Ctrl+F7 증가, 거절 시 설정 무생성
  - 공개 표 방향 저장 뒤 Ctrl+F7 감소·Ctrl+F8 증가, 문서 리비전 불변
  - 한쪽·첫 줄 키 불변과 Undo 세 단계
  - 재읽기, 손상 설정 보존, 두 번 전환 후 기본 복귀, 원본 불변
- 회귀: `g021_paragraph_measure_keys_roundtrip_and_preserve_input_target`, `n022_three_selected_body_paragraph_margins_are_one_edit_per_chord`, `n022_pdf_shortcut_keeps_priority_over_left_margin_alias`, `n022_margin_chords_preserve_table_cell_and_body`

### 외부 환경 필요: 한글 2024 대조 하니스

`window::window_paragraph_measure::margin_keys::hancom`의 두 시험은 `#[ignore]`이다. 실행하려면 `JUEONY_N022_HANCOM_DIR`가 필요하다.

1. `n022_hancom_margin_fixture_writer --include-ignored`가 `input.hwp`·`input.hwpx`를 쓴다. 첫 문단의 왼쪽·오른쪽 여백은 10pt, 첫 줄은 5pt다. 다음 문단도 함께 들어 있다.
2. 한글 2024에서 입력을 열고 첫 문단에 캐럿을 둔다. 복합키 하나를 한 번 누르고 `<키>.<확장자>`로 저장한다(예 `ctrl-f7.hwpx`). 키마다 입력을 다시 연다. 키 이름은 파일의 `CHORDS` 12개다.
3. `n022_hancom_saved_chords_match_native_measures --include-ignored`가 저장본마다 여백·첫 줄 변화량을 네이티브 키 표와 비교한다. 본문과 앞뒤 간격의 불변도 확인하고, 한글이 쓴 Ctrl+F7/F8 방향을 출력한다. 어긋나는 키는 모두 나열하고 실패한다. 첫 줄의 '한 글자' 단위가 1pt와 다르면 여기서 드러난다.

실제 한글 설치본·물리 키 입력은 이 환경에 없어 실행하지 않았다. 결과에 따라 기본 방향을 바꾸거나 첫 줄 단위를 고치는 일이 남는다.

## 커밋

| 커밋 | 내용 |
| --- | --- |
| `021dbb8f9` | N013 번호 선언 일괄 적용(1705)과 1899 가져오기만/바로 적용 구분 |
| `ad4ad5f4c` | G038 순서 이동 뒤 관리 창 재열기 |
| `63ef5a426` | N013 정의 대조에 영문 이름·다음 스타일 포함 |
| `de6774b75` | N022 Ctrl+F7/F8 방향 프로필 설정(1706) |
| `51e96ce24` | N022 한글 2024 opt-in 대조 하니스 |

## 통합 때 충돌할 수 있는 공유 파일

- `apps/editor-native/src/document_menu.rs`: `MenuCommand` 1705·1706과 편집 메뉴 두 줄(`ImportStyleGallery`, `ParagraphSpacingAfter` 바로 뒤)
- `apps/editor-native/src/window.rs`: 메뉴 분기 두 줄(`ImportStyleGallery` 분기 바로 뒤)
- `apps/editor-native/src/host.rs`: `next_paragraph_style` 바로 위 함수 하나
- `apps/editor-native/src/preview/body_style_selection.rs`: `apply_user_style_shortcut` 바로 위 메서드 세 개
- `apps/editor-native/src/window_paragraph_measure.rs`: 키 표 분리. 이 파일을 다른 세션이 건드렸다면 직접 대조가 필요하다.

## 2차 (2026-12-01)

통합 담당의 2차 지시로 노트의 남은 범위 중 코드로 할 수 있는 항목을 이어서 구현했다. 항목마다 `claude/native-integration-20261201`을 먼저 합쳤다. 이번에도 빌드·시험은 실행하지 않았다.

### G038 · 모든 소유 영역의 스타일 순서 이동 (구현 완료 · 미검증)

**사용자 동작.** '문단 스타일 관리…'의 위·아래 이동이 기존 소유 유형 밖의 문서에서도 동작한다. 기존에 하나씩 증명한 소유 판정(본문, 직속 머리말·꼬리말, 각주, 미주, 평면 표, 중첩 리프, 사각 글상자)이 모두 '지원 밖'이라고 답하면 전체 순회 경로로 넘어간다. 대상은 다음과 같다.

- 모든 표 셀과 표 캡션(중첩 표 포함)
- 도형 글상자와 도형 캡션, 묶음 개체의 자식(재귀), 그림·차트·OLE 캡션
- 머리말·꼬리말, 각주·미주
- 숨은 설명, 메모 필드의 본문 문단
- 바탕쪽 문단(구역 정의와 구역 정의 컨트롤 양쪽)
- 덧말의 글자 스타일 참조(`styleIDRef`)

한 매핑으로 스타일 정의 순서, 다음 스타일 링크, 위의 모든 참조를 바꾼다. 이동은 한 편집과 한 Undo다.

**검증 방식.** 다음을 모두 만족할 때만 적용한다.

1. 계획 문서의 조판이 현재 문서와 같다.
2. 현재 문서와 계획 문서를 각각 같은 형식으로 저장·재열기한다. 앞의 것에 같은 재배치를 적용한 결과와 뒤의 것이 다음에서 같다.
   - 순회한 참조 열(스타일 ID와 문단 원문)
   - 구역별 모델 다이제스트(원시 캐시 제외)
   - 스타일 필드
   - 스타일을 뺀 DocInfo 다이제스트
   - 쪽 수와 조판
3. 적용 뒤 문서의 구역 다이제스트와 스타일 필드가 계획과 같다.

순회가 보지 못하는 참조나 저장기가 모델에서 쓰지 않는 영역은 2에서 어긋나 거절된다. 예를 들어 HWP 바탕쪽이 원시 레코드로만 저장되는 경우다. 해석하지 못한 컨트롤(`Control::Unknown`)과 스타일 표 범위 밖의 참조는 계획 단계에서 거절한다. 참조가 바뀌는 HWP 구역은 원시 스트림을 모델에서 다시 만들 수 있어야 한다. 암호·배포 문서와 HWP3 조판은 거절한다.

**바꾼 파일**

- 새 파일 `engine/rhwp-wrap/src/rhwp/style_order_all.rs`: 순회, 재배치, 검증, `EngineDocument::move_paragraph_style_everywhere`
- `engine/rhwp-wrap/src/rhwp.rs`: `mod style_order_all;` 한 줄
- `engine/rhwp-wrap/src/rhwp/paragraph_alignment.rs`: `move_paragraph_style`의 사각 글상자 판정이 '지원 밖'이면 새 경로를 호출하는 분기 하나. 다른 판정 순서와 기존 경로는 그대로다.
- `apps/editor-native/src/window_body_style.rs`: 실창 시험 하나

**합본 빌드에서 실행할 시험**

- 래퍼 `rhwp::style_order_all::tests`
  - `g038_all_owner_style_order_hwpx`, `g038_all_owner_style_order_hwp`: 시료 다섯 개(`object-stories`, `grouped-textbox`, `picture-caption`, `g132-nested-span-parent-caption`, `story`)를 각 형식으로 연다. 두 스타일을 모든 문단 목록에 번갈아 지정하고, 본문 문단 수보다 참조가 많음을 확인한다. 이동 뒤 참조 교환, 선언·다음 링크, 재열기를 확인한다. 되돌려 이동해 원래 참조와 스타일 필드도 확인한다.
  - `g038_all_owner_walk_covers_comments_memos_master_pages_and_ruby`: 합성 모델에서 바탕쪽·숨은 설명·메모·덧말의 순회 순서와 재배치, 범위 밖 덧말 참조 거절을 확인한다.
  - `g038_export_all_owner_order_fixtures`(`#[ignore]`, `JUEONY_G038_OWNER_FIXTURES`): 앱 시험용 `owner-order.{hwp,hwpx}`를 쓴다.
- 앱 `window::window_body_style::tests::g038_native_all_owner_style_order_in_both_formats`(`#[ignore]`, 위 시료 필요): 실제 관리 창에서 아래로 이동하고 확인한다.
  - 리비전 +1, 재열린 관리 창 한 번
  - 직렬화 바이트 기준 Undo·Redo
  - 다른 이름으로 저장 뒤 재열기, 선언·다음 링크·본문 참조
  - 원본 불변
- 회귀: 래퍼와 앱의 `g038_*` 전부. 새 분기는 기존 판정이 모두 '지원 밖'일 때만 탄다.

**남은 것.** 바탕쪽은 HWP에서 원시 레코드(`extra_child_records`)로 저장되어 모델 변경이 파일에 실리지 않을 수 있다. 그 경우 검증 2에서 거절된다. 바탕쪽을 HWP 원시 레코드까지 고쳐 쓰는 일은 엔진 저장기 범위다. 덧말·숨은 설명·메모가 든 실제 HWP/HWPX 시료로는 아직 확인하지 않았다(합성 모델 시험만 있음). 한글 2024 직접 비교는 외부 환경 필요.

### N012 · 글자 스타일 정의 편집 메뉴 (구현 완료 · 미검증)

nr11-style-defs가 만든 공개 API(`character_style_link`, `dedicate_character_style_shape`, `set_character_style_definition`, `create_owned_body_character_style`, `import_owned_character_style`)를 메뉴에 연결했다. 노트 `impl-nr11-style-defs-20261201.md`의 1차·2a 범위를 따른다.

**사용자 동작**

- **새 메뉴 '글자 스타일 정의 편집…'(1707).** 글자 스타일을 고르면 저장 연결을 읽어 흐름을 나눈다.
  - **소유(Owned).** 바꿀 항목을 고른다. 항목은 굵게·해제, 기울임·해제, 밑줄·해제, 취소선·해제, 글자 크기(1–200pt, 소수 둘째 자리), 글자색(`#RRGGBB`)이다. 확인 창에 스타일 이름·ID, 저장 모양 ID, 바꿀 정의, 연결된 글자 수(본문·표 셀)와 예시 원문 세 개를 보여 준다. 승인하면 정의와 연결된 모든 범위를 한 편집으로 바꾼다. 같은 모양의 직접 서식과 다른 스타일은 바뀌지 않는다.
  - **공유(SharedWithStyles).** 함께 선언한 스타일 이름을 보여 주고, 별도 모양을 만들지 묻는다. 기존 글자는 출처를 구분할 수 없어 지금 모양을 유지하며, 분리 뒤 다시 적용한 글자부터 반영된다고 안내한다. 승인하면 소유 레코드 부여가 별도 Undo 단계로 들어간다. 그 뒤 새 리비전으로 대상을 다시 잡고 위의 소유 흐름을 이어 간다.
  - **번호·글머리표 참조(ReferencedByResources)** 와 머리말·각주·글상자 등 옮길 수 없는 참조가 남은 경우는 시작 전에 사유를 알리고 멈춘다.
  - 확인 창이 열린 동안 문서·선택·원본 파일이 바뀌면 적용하지 않는다. 래퍼도 조회 때 받은 정의 지문으로 한 번 더 거절한다.
- **'새 글자 스타일'.** 선택한 본문으로 만든 글자 스타일이 처음부터 자기 레코드를 가진다. 선택 범위는 같은 Undo 단계에서 첫 연결 범위가 된다(`create_owned_body_character_style(…, true)`).
- **문서 간 글자 스타일 가져오기('문단·글자 스타일 가져오기').** 가져온 글자 스타일도 자기 레코드를 가진다. 저장한 적 없는 새 문서는 형식을 몰라 소유 가져오기를 거절하므로, 그때만 기존 공유 가져오기로 돌아간다.
- portable v1 JSON 글자 스타일 가져오기는 기존 검토·원본 고정 경로(`import_reviewed_portable_styles`)를 유지했다. 새 소유 portable API는 경로만 받아 승인 뒤 원본 교체 보호가 약해지기 때문이다.

**바꾼 파일**

- 새 파일 `apps/editor-native/src/window_character_style_definition.rs`(메뉴 흐름, 입력 해석)와 `window_character_style_definition_test.rs`
- `apps/editor-native/src/preview/body_style_selection.rs`: `character_style_link`, `dedicate_character_style`, `set_character_style_definition`. `create_body_character_style`·`import_character_style`이 소유 API를 쓴다.
- `apps/editor-native/src/window_body_style.rs`: 모듈 선언 한 줄
- `apps/editor-native/src/document_menu.rs`: `CharacterStyleDefinition = 1707`과 메뉴 한 줄(`CharacterStyleRename` 바로 뒤)
- `apps/editor-native/src/window_menu_dispatch.rs`: 분기 한 줄

**합본 빌드에서 실행할 시험**

- 앱 기본 시험 `window::window_body_style::character_style_definition::parse_tests::n012_definition_size_and_color_inputs_are_parsed_exactly`
- 앱 `native-isolated-desktop-tests` `window::window_body_style::character_style_definition::tests::n012_character_style_definition_menu_edits_owned_and_separates_shared_styles`: HWP·HWPX에서 다음을 확인한다.
  - 소유 스타일: 확인 창 내용과 거절, 승인 뒤 연결 범위만 굵게. 범위 밖·같은 모양 직접 서식·다른 스타일은 그대로이고 Undo·Redo가 한 단계다.
  - 12.5pt 입력이 연결 범위에만 적용
  - 공유 스타일: 분리 거절, 분리와 기울임 변경이 두 단계(리비전 +2). 기존 글자 모양 유지, 두 번 Undo로 공유 상태 복귀.
  - 확인 창이 열린 동안 바인딩 파일을 교체하면 거절
- 회귀: `n012_imported_character_style_ordinary_save_preserves_definition_and_range`, `n012_native_body_character_style_keeps_exact_stored_shape_and_undo`, `n012_reopened_character_style_menu_uses_repointed_shape_in_both_formats`, `n012_delete_unused_character_style_menu_roundtrips_both_formats`, N011 Win32 가져오기 시험. 생성·가져오기가 소유 레코드로 바뀌었으므로 저장 모양 ID를 직접 단언하는 기대값이 있으면 확인이 필요하다.

**남은 것.** 머리말·꼬리말·각주·미주·글상자·캡션의 연결 범위는 래퍼가 옮기지 않아, 그런 참조가 있으면 메뉴가 멈춘다(이야기별 소유 범위 계약 필요). Agent 경로는 연결하지 않았다. 한글 2024 대조는 외부 환경 필요.

### N013 · 저장 전 새 문서의 기관 스타일 적용 (구현 완료 · 미검증)

**형식 계약.** 저장한 문서는 파일 형식으로 가져오기를 검증한다. 저장한 적 없는 새 문서는 아직 형식이 없으므로, HWP와 HWPX **두 형식 모두**에서 통과해야 가져온다. 현재 리비전을 엔진 계약(`DocumentEngine::encode`·`open`)으로 HWP와 HWPX 사본으로 만들어 다시 연 뒤, 같은 검토 패키지를 각 형식 검증으로 가져와 본다. 둘 다 통과하면 실제 문서에 한 편집으로 가져온다(검증 형식 HWPX). 그래서 첫 저장 때 어느 형식을 골라도 같은 정의가 저장된다. 원본 고정과 승인 중 교체 거절은 저장한 문서와 같은 `with_reviewed_gallery_styles`가 맡는다.

**사용자 동작**

- 메뉴 1899는 저장한 적 없는 문서에서도 열린다. 확인 창에 "아직 저장하지 않은 새 문서입니다. HWP와 HWPX 두 저장 형식의 검증을 모두 통과한 정의만 가져오며, 본문은 유지합니다."를 표시한다.
- 가져온 뒤의 '가져오기만 완료/선택에 적용' 목록은 저장한 문서와 같다. 새 문서에는 원본 파일이 없으므로 적용 직전 원본 확인을 건너뛰고, 리비전·탭·선택 고정으로 대상을 묶는다.
- 저장한 문서는 기존처럼 저장 뒤 바뀌지 않았을 때만 가져온다. 안내 문구를 "변경 사항을 저장한 뒤 일반 본문 문단에서 기관 스타일을 가져오세요."로 바꿨다.

**바꾼 파일**

- 새 파일
  - `apps/editor-native/src/host_gallery_before_save.rs`: 두 형식 검증과 가져오기
  - `apps/editor-native/src/jueony_gallery_before_save.rs`: 공개 API `import_reviewed_gallery_styles_before_first_save`와 라이브러리 시험
- `apps/editor-native/src/host.rs`, `apps/editor-native/src/jueony.rs`: 모듈 선언 각 세 줄
- `apps/editor-native/src/preview/body_style_selection.rs`: 새 문서 분기, `gallery_import_before_first_save`, 원본 확인을 바인딩 문서에만 적용
- `apps/editor-native/src/window_body_style.rs`: 1899의 대상 조건·확인 문구
- `apps/editor-native/src/window_gallery_style_shortcuts_test.rs`: 시험 추가, 바뀐 문구 단언

**합본 빌드에서 실행할 시험**

- 라이브러리 `jueony::gallery_before_save::tests::n013_gallery_import_before_first_save_holds_for_both_formats`
  - 저장 전 문서에서 한 편집으로 가져오기와 적용
  - HWP·HWPX 첫 저장본의 정의·참조·원문, Undo 두 단계
  - 교체된 프로필은 `StaleVersion`이고 문서는 그대로
  - 바인딩 문서는 `Unsupported`
- 앱 `native-isolated-desktop-tests` `window::window_body_style::gallery_style_shortcuts::tests::n013_gallery_import_before_first_save_applies_and_saves_in_both_formats`
  - 창의 첫 새 문서에서 취소, 가져오기와 바로 적용(리비전 +2)
  - 저장 여부 불변, HWP·HWPX 다른 이름으로 저장 뒤 재열기
  - Undo 두 단계, 프로필 바이트 불변
- 회귀: `n013_gallery_import_only_and_apply_are_separate_edits_in_both_formats`. 변경된 저장 문서 거절 문구를 바꿨다.

**남은 것.** 메뉴 1705(번호 선언 일괄 적용)는 저장한 문서만 지원한다. 저장 전 문서는 저장 정의를 형식 없이 휴대용 정의로 내보낼 수 없어 선언마다 '전체 정의 확인 불가'로 거절되고 번호 배정은 바뀌지 않는다. 첫 저장 뒤 다시 실행하면 된다. 한글 2024 대조는 외부 환경 필요.

### G038 · 통합 시험 실패 6건 정리 (2026-12-01)

통합 담당이 `claude/native-integration-20261201`(`f17014f43`)에서 래퍼 전체 시험을 돌렸다. 기준 커밋에서 통과하던 기존 G038 표적 8개(머리말·꼬리말 2, 사각형 2, 표 4)가 실패했다. 모두 이동이 `Ok(true)`로 끝났는데, 시험은 거절(`Err(UnsupportedContent)`)을 기대했다. 원인은 2차의 전체 순회 경로다. 거절 대상을 하나씩 보고 둘로 나눴다.

**의도하지 않은 개방 → 코드 수정** (`41a20231b`). 다음 표적 6개(형식별 HWP·HWPX)의 거절 대상은 보호된 개체다.

| 시험 | 거절 대상 |
| --- | --- |
| `rhwp::objects::tests::g038_direct_rectangle_style_order_hwp`·`_hwpx` | 잠긴 사각 글상자 |
| `rhwp::paragraph_alignment::tests::g038_flat_cell_style_order_roundtrips_hwp`·`_hwpx` | 잠긴 1×1 표 |
| `rhwp::paragraph_alignment::tests::g038_flat_grid_style_order_roundtrips_hwp`·`_hwpx` | 보호 셀이 있는 1×2 표 |

기존 소유 판정은 잠긴 개체와 보호 셀을 거절한다. 2차 경로는 보호 여부를 보지 않고 그 안의 스타일 참조까지 바꿔 저장 내용을 고쳤다. 사용자가 편집을 막은 영역이므로 이는 잘못이다. 이제 순회가 각 참조에 보호 여부를 함께 넘긴다. 보호로 보는 곳은 다음과 같다.

- 잠긴 표(`common.locked`), 보호 셀(`cell_protect`)
- 잠긴 도형·묶음 자식·그림·차트·OLE와 그 글상자·캡션
- 위의 안쪽에 있는 중첩 표와 다른 개체

보호 영역 안의 참조를 이동이 바꾸게 되면 계획 단계에서 거절한다. 이동과 무관한 스타일만 보호 영역에 있으면 이동한다. 위 시험들의 단언은 그대로다.

- 추가 시험 `rhwp::style_order_all::tests::g038_all_owner_walk_keeps_locked_objects_and_protected_cells`: 보호 셀, 잠긴 표, 잠긴 사각형 각각에서 무관한 참조는 통과하고 바뀌는 참조는 거절됨을 확인한다.
- `g038_all_owner_style_order_*`의 시료 준비는 보호 영역에 시험 스타일을 지정하지 않는다.

**의도한 확장 → 시험 수정** (`4d4f7738a`). `rhwp::header_footer::tests::g038_direct_odd_header_style_order_hwpx`·`g038_direct_odd_footer_style_order_hwpx`의 거절 대상은 공용 `fixture()` 문서다. 두 구역에 홀수 머리말(굵게·기울임 혼합), 짝수 꼬리말, 둘째 구역 머리말이 함께 있다. 2차에서 열기로 한 '혼합 특수 영역'에 해당하므로 HWPX 이동 성공은 의도한 결과다. HWPX 단언을 다음으로 바꿨다.

- 이동 `Ok(true)`
- 저장·재열기 뒤 스타일 1·2의 이름 교환과 다음 스타일 링크 재배치
- 세 머리말·꼬리말 주소와 원문 유지, 쪽 조판 유지
- 체크포인트 한 번 복원으로 원래 바이트

같은 문서의 HWP는 통합 실행에서 여전히 거절됐으므로 거절 단언(`Err(UnsupportedContent)`과 바이트 불변)을 유지했다.

nr11-style-defs가 맡은 `g038_refuses_opaque_style_records_and_special_stories`는 건드리지 않았다. 이번 수정은 거절만 늘리므로 그 시험의 거절 기대를 바꾸지 않는다. 시험은 실행하지 않았다(통합 담당이 다시 실행).

## 4차 (2026-12-01)

통합 담당의 4차 지시로 맨 앞 '4차 목록'의 항목을 구현했다. 시작 전에 `claude/native-integration-20261201`(`6db17e4fb`)을 합쳤다. 빌드·시험은 실행하지 않았다. 아래 시험은 통합 담당이 처음 실행할 표적이다.

| 항목 | ID | 상태 | 커밋 |
| --- | --- | --- | --- |
| 1 공유 정의 분리 흐름 | N012 | 구현 완료 · 미검증 | `f84c02021`, `fb07425bf`, `256682f11` |
| 2 번호·글머리표 참조 | N012·G038 | 구현 완료 · 미검증 | `f84c02021`, `fb07425bf`, `256682f11`, `c3074702a` |
| 3 모든 이야기의 연결 범위 | N012 | 구현 완료 · 미검증 | `256682f11` |
| 4 앱 시험 시료의 코드 생성 | G038 | 구현 완료 · 미검증 | `cab665aab` |
| 5 숨은 설명·덧말·메모 저장 시료 | G038 | 구현 완료 · 미검증 | `9c23cce99`, `7518716d7` |
| 6 1×1 표 계획 증명 | G038 | 거절 유지로 결정 · 미검증 | `80a5b32ce` |
| 7 저장 전 문서의 번호 선언 | N013 | 구현 완료 · 미검증 | `fc6d47d5d` |

### 1 · N012 공유 정의의 분리 흐름

지시에는 N013으로 적혀 있지만 '별도 모양 만들기'는 글자 스타일 정의 편집(메뉴 1707)의 공유 단계라 N012로 다뤘다.

**사용자 동작.** 다른 스타일과 저장 모양을 공유하는 글자 스타일을 고르면 분리 질문이 나온다. 이미 그 모양을 쓰는 글자가 있으면 질문 뒤에 목록이 열린다.

- 목록 줄은 이야기(본문, 표 셀, 머리말 등), 구역·문단 번호, 원문 앞 20자다. 줄을 고르면 ☑/☐가 바뀌고 목록이 다시 열린다. 최대 30줄을 보이고, 나머지 수는 안내 줄로 알린다.
- 마지막 두 줄은 '고른 n곳을 이 스타일로 옮기고 분리'와 '기존 글자는 그대로 두고 분리'다. 목록을 닫으면 아무것도 바꾸지 않는다.
- 바탕쪽 글자는 '옮길 수 없음'으로 표시하고 고를 수 없다. 구역 정의와 그 컨트롤이 바탕쪽 사본을 둘 다 가져서 한 번의 이동을 증명할 수 없기 때문이다.
- 분리와 고른 글자 이동은 한 Undo 단계다. 그 뒤 정의 편집이 별도 단계로 이어진다. 고르지 않은 글자는 공유 모양과 지금 모양을 유지한다.

**래퍼.** 새 파일 `engine/rhwp-wrap/src/rhwp/character_style_separation.rs`(`character_style_link`의 자식 모듈, 선언 한 줄)에 `separate_character_style_ranges(style, definition, listed, picked)`를 두었다.

- `listed`는 조회 때의 연결 범위 수이고 `picked`는 그 목록의 순번이다. 정의 지문이나 목록 수가 다르면 `InvalidRange`다.
- 공유 상태가 아니거나 바탕쪽 범위를 고르면 `UnsupportedContent`다. 아무것도 고르지 않으면 기존 `dedicate_character_style_shape`와 같다.
- 같은 내용의 새 레코드를 붙이고, `linked_ranges`와 같은 순서로 문단을 돌며 고른 범위의 런 레코드만 옮긴다. 글자에 닿지 않는 레코드(문단 끝 등)는 옮기지 않는다.
- 계획 모델에서 새 레코드의 범위 목록이 고른 범위와 같고, 공유 레코드의 목록이 나머지와 같아야 한다. 적용 뒤에는 기존 정의 편집과 같은 대조를 한다: 자원 상태, 건드리지 않은 구역, 정규화한 구역 모델, 참조 수. 그리고 같은 형식으로 저장·재열기해 두 목록과 레코드 내용·선언을 다시 대조한다.

### 2 · 번호·글머리표 참조

**N012.** 번호 머리나 글머리표가 스타일의 저장 모양으로도 그려지는 경우(`ReferencedByResources`)에도 정의 편집이 이제 진행된다. 예전에는 사유만 알리고 멈췄다.

- 질문 창(제목 '글자 스타일과 번호 머리 분리')이 연결된 글자를 이야기별로 보여 준다. 승인하면 스타일 글자를 모두 같은 내용의 새 레코드로 옮긴다. 번호 머리와 글머리표는 기존 레코드에 남는다. 글자는 직접 서식이 선언 레코드로 해석되지 않으므로 이 스타일의 것으로 볼 수 있다. 이것이 한 Undo 단계이고, 이어서 정의 편집을 한다.
- 래퍼 `separate_character_style_from_resources(style, definition)`는 기존 `install_definition_shape`(모든 저장 참조 이동과 저장·재열기 대조)를 쓴다. 번호·글머리표의 레코드 참조가 그대로인지 한 번 더 확인한다.

**G038.** 번호 머리·글머리표는 스타일 ID가 아니라 글자 모양 ID를 가리킨다. 그래서 이 상태의 문단 스타일 순서 이동은 막히지 않아야 한다. 시험 `g038_style_order_keeps_numbering_and_bullet_heads_on_the_style_shape`가 이를 고정한다. 번호 문단과 글머리표가 스타일 모양을 쓰는 문서에서 두 형식으로 확인한다.

- 이동 `Ok(true)`
- 재열기 뒤 문단 스타일, 선언, 문단 번호, 번호 머리·글머리표의 모양 ID
- 체크포인트 복원으로 원래 바이트

### 3 · 모든 이야기의 연결 범위

래퍼의 정의 편집은 머리말·꼬리말·각주·미주·숨은 설명·글상자·캡션·바탕쪽의 연결 글자와 글자 밖 참조(문단 끝, 겹침 글자)까지 옮긴다. 남는 참조가 있으면 래퍼가 거절한다. 그런데 메뉴는 `other_references > 0`이면 '머리말·각주·글상자 등 정의 변경이 닿지 않는 곳'이라며 멈췄다. 2차 노트의 '남은 것'도 이 낡은 전제였다. 이 거절을 없앴다.

- 확인 창은 '연결된 글자: n곳 (본문 a곳, 본문 표 셀 b곳, 머리말 c곳 …)'처럼 이야기별 개수를 보여 준다.
- 글자 밖 저장 참조가 있으면 함께 옮긴다는 줄을 덧붙인다.

### 4 · G038 앱 시험 시료의 코드 생성

`window::window_body_style::tests::g038_native_all_owner_style_order_in_both_formats`의 `#[ignore]`와 환경 변수(`JUEONY_G038_OWNER_FIXTURES`)를 없앴다. 시험 안의 `g038_owner_order_fixture(format)`가 시료를 만든다.

- `object-stories.hwpx`의 `header.xml`에 '바탕글'과 같은 모양의 두 문단 스타일('G038 소유 앞'·'G038 소유 뒤', 서로 다음 스타일)을 덧붙인다.
- `section0.xml`에서 잠긴 개체 밖의 모든 `hp:p`가 문서 순서대로 두 스타일을 번갈아 가리키게 한다.
- 편집기로 열어 요청 형식으로 저장한다. 래퍼의 `owner_fixture`와 같은 구성이다.

내보내기용이던 래퍼 시험 `g038_export_all_owner_order_fixtures`(`#[ignore]`)는 쓸 곳이 없어 지웠다.

### 5 · 숨은 설명·덧말·메모가 든 저장 문서

새 앱 통합 시험 파일 `apps/editor-native/tests/g038_story_controls_style_order.rs`를 추가했다. 2차의 합성 모델 시험 대신 실제 저장·재열기 문서로 확인한다. 고정 엔진의 HWPX·HWP 기록기는 숨은 설명, 덧말(`hp:dutmal`), 메모 필드 문단을 모두 방출한다.

- 편집기로 만든 문서의 HWPX 본문 런에 XML로 소유자를 넣는다. 위험을 나누려고 시험을 둘로 나눴다.
  - `g038_style_order_renumbers_hidden_comment_and_ruby_references_in_both_formats`: 숨은 설명(문단이 뒤 스타일 참조)과 덧말(`styleIDRef`가 앞 스타일 참조)
  - `g038_style_order_renumbers_field_memo_references_in_both_formats`: 본문 글자를 감싼 메모 필드(`fieldBegin type="MEMO"`의 문단이 뒤 스타일 참조)
- 각 형식으로 저장·재열기한 뒤 `move_paragraph_style`로 두 스타일을 바꾼다. 문서 순서의 (소유자, 스타일 ID) 목록이 교환과 같아야 한다. 저장·재열기 뒤에도 같아야 하며, 본문 스타일과 선언, 한 번 Undo의 원래 바이트도 확인한다.
- 필수로 단언하는 소유자는 다음과 같다. 나머지 형식은 그 기록기가 남긴 것만 비교한다.
  - HWPX: 숨은 설명, 덧말, 메모
  - HWP: 숨은 설명

### 6 · G038 1×1 표 계획 증명

nr11-style-defs 노트가 넘긴 질문이다. 거절 대상은 `g038_refuses_opaque_style_records_and_special_stories`에서 HWPX 문서에 메모리로 1×1 표를 넣고 바로 이동하는 경우다. 코드를 읽어 내린 판단이며 실행 확인은 아니다.

- 좁은 평면 표 경로(`style_order_flat_table`)는 저장·재열기한 표를 옮긴다(`check_flat_cell_style_order`). 삽입 직후의 표 문단은 이 경로의 조건을 통과하지 못해 전체 순회 경로로 넘어간다.
- 전체 순회 경로는 계획 모델을 새 코어에 올린 조판이 현재 문서의 조판과 같아야 적용한다. 삽입 직후 문서의 실제 조판은 삽입 편집이 만든 것이라 이 비교를 통과하지 못하는 것으로 본다. nr11-style-defs가 든 원인 후보와 같다.
- **결정: 거절을 유지한다.** 순서 이동이 화면 조판을 바꾸지 않는다는 계약을 증명할 수 없으면 옮기지 않는다. 그 시험의 거절 단언은 그대로다.
- 같은 문서를 저장·재열기하면 옮겨야 한다. 새 시험 `g038_inserted_table_document_moves_after_save_and_reopen`가 두 형식에서 이동 `Ok(true)`, 선언, 조판 불변, 체크포인트 복원을 확인한다. 이 시험이 실패하면 저장한 1×1 표도 옮기지 못한다는 뜻이므로 다시 조사해야 한다.

### 7 · N013 저장 전 문서의 번호 선언(1705)

`Host::stored_portable_paragraph_shapes`는 바인딩 파일의 형식으로 저장 정의를 내보낸다. 저장한 적 없는 문서는 형식이 없어 선언마다 '전체 정의 확인 불가'였다. 이제 그런 문서는 새 함수 `stored_portable_paragraph_shapes_before_first_save`(`host_gallery_before_save.rs`)를 거친다. 현재 리비전을 HWP와 HWPX로 인코딩해 다시 연 뒤, 각 형식으로 내보낸 정의가 둘 다 같아야 그 정의로 본다. 첫 저장 때 어느 형식을 골라도 같은 정의가 남는다는 뜻이다.

- 메뉴 흐름은 그대로다. 저장 전 문서의 배정은 기존처럼 창 세션에 둔다(확인 창의 '이번 세션에 적용할까요?').
- 확인 창에 '아직 저장하지 않은 문서라 HWP·HWPX 두 저장 형식의 정의가 모두 프로필과 같을 때만 일치로 봅니다.' 한 줄을 더했다.
- 파일 없이 바이트로 연 문서도 같은 규칙을 따른다.

### 합본 빌드에서 실행할 시험

- 래퍼
  - `rhwp::character_style_link::separation::tests::n012_shared_style_separation_moves_only_the_picked_ranges_in_both_formats`: 오래된 목록·중복·범위 밖 순번 거절, 고른 범위만 이동, 재열기 뒤 소유 상태와 정의 편집, 한 단계 복원, 아무것도 고르지 않은 분리
  - `rhwp::character_style_link::separation::tests::n012_style_separates_from_numbering_and_bullet_heads_in_both_formats`: 공유 이동 API 거절, 글머리표 레코드 유지, 재열기 뒤 소유·연결 범위, 정의 편집 뒤 글머리표 레코드 불변, 복원
  - `rhwp::style_order_all::tests::g038_style_order_keeps_numbering_and_bullet_heads_on_the_style_shape`
  - `rhwp::style_order_all::tests::g038_inserted_table_document_moves_after_save_and_reopen`
- 앱 기본 시험
  - `tests/n012_character_style_separation.rs`의 `n012_shared_separation_moves_picked_ranges_with_one_undo_in_both_formats`
  - `tests/g038_story_controls_style_order.rs`(Windows)의 두 시험
  - `jueony::gallery_before_save::tests::n013_declared_numbers_resolve_before_first_save_in_both_save_formats`
  - `window::window_body_style::character_style_definition::parse_tests::n012_definition_summary_counts_every_story_and_marks_picks`
- 앱 `native-isolated-desktop-tests`
  - `window::window_body_style::character_style_definition::tests::n012_character_style_definition_menu_edits_owned_and_separates_shared_styles`
    - 기존 공유 분리 단계에 '그대로 두고 분리' 선택을 넣었다.
    - 새 장면: 첫 문단 범위를 골라 분리하고 기울임을 적용한다. 리비전 +2, 확인 창의 '1곳 (본문 1곳)', 고른 범위만 기울임, Undo 두 번으로 공유 복귀를 확인한다.
  - `window::window_body_style::tests::g038_native_all_owner_style_order_in_both_formats`(이제 `#[ignore]` 아님)
- 회귀
  - `n012_*`, `g038_*`, `n013_*` 전부
  - nr11-style-defs의 `g038_refuses_opaque_style_records_and_special_stories`: 이번에 바꾸지 않았다.

### 남은 것

- **HWP 바탕쪽.** HWP에서 연 바탕쪽은 원시 레코드(`SectionDef.extra_child_records`의 `LIST_HEADER`)로 남는다. 고정 엔진의 HWP 기록기는 그런 레코드가 있으면 모델로 다시 만들지 않는다(`serializer/control.rs`). 그래서 바탕쪽 문단의 스타일 참조 변경은 파일에 실리지 않고, 전체 순회 이동은 저장 대조에서 거절한다.
  - 해결하려면 엔진 쪽에 바탕쪽 원시 레코드의 봉인이 필요하다. 모델이 바뀌면 모델로 다시 쓰는 방식이며, 구역 스트림의 `SectionSeal`과 같다. 엔진 패치(`engine/patches/`) 범위라 이번에 하지 않았다. 래퍼에서 원시 레코드를 지워 모델 기록을 강제하는 방법도 있지만, 원본에만 있는 레코드가 사라질 수 있어 택하지 않았다.
- **HWP의 덧말·메모 보존**: 5번 시험은 HWP에서 숨은 설명만 필수로 본다. 덧말·메모를 HWP 기록기가 보존하는지는 실행 결과의 출력으로 확인해야 한다.
- **N012 Agent 경로**: nr21-agent-loop 담당 파일이다.
- **한글 2024 대조**: 외부 환경 필요
- **번호·글머리표 분리의 실창 시험**: 공개 API로는 번호 머리나 글머리표가 글자 스타일 레코드를 가리키는 문서를 만들 수 없다. 그래서 래퍼 시험만 있다.

## 5차 (2026-12-01) · G038 HWP 바탕쪽 엔진 변경

통합 담당의 5차 지시로 4차에 남긴 'HWP 바탕쪽'을 엔진 패치, 래퍼 검증, 시험으로 구현했다. 시작 전에 `claude/native-integration-20261201`(`92963ad0e`)을 합쳤다. 엔진 원본은 통합 worktree의 준비된 원본(`.claude/worktrees/integration/build/rhwp-wrap/pinned-rhwp`)을 읽기만 했다. 빌드·시험은 실행하지 않았다. 다만 패치 형식은 확인했다: 스크래치의 LF 사본과 CRLF 사본 모두에 `git apply --check --whitespace=error-all`이 통과했고, 적용 결과가 수정본과 같았고, 역적용 확인도 통과했다.

| 단계 | 상태 | 커밋 |
| --- | --- | --- |
| 엔진 패치 | 작성 · 미검증 | `d26cdec04` |
| 래퍼 검증 | 구현 완료 · 미검증 | `b2754cdd4` |
| 앱 공개 API 시험 | 작성 · 미검증 | `864870314` |

### 문제

HWP에서 연 바탕쪽은 `SectionDef.extra_child_records`에 원시 목록(최상위 `LIST_HEADER`와 그 문단 레코드)으로 남는다. 파서는 같은 레코드에서 `master_pages` 모델을 읽는다. 그런데 HWP 기록기(`serializer/control.rs`의 `serialize_section_def`)는 원시 목록이 있으면 그대로 쓰고 모델을 쓰지 않는다. 그래서 바탕쪽 모델 변경이 파일에 실리지 않았다. G038 이동은 저장 대조에서 이를 발견해 거절했다. 엔진의 스타일 삭제·순서 재배치(`style_references.rs`)도 바탕쪽 모델을 고치지만 같은 이유로 HWP 파일에 실리지 않았다.

### 엔진 패치

패치 이름은 z 231개 + `-g038-hwp-master.patch`다. `-g038-hwp-master-pages.patch`로 하면 파일 이름이 259자가 되어 Windows 이름 길이 한도(255자)를 넘는다. 그래서 줄였다. 이름은 253자이고 정렬상 z 230개(nr16) 뒤, z 233개(nr23-rect-fill) 앞이다. 뒤 패치는 `shape.rs`만 고치므로 겹치지 않는다. 형식은 `a/src/...`·`b/src/...`이고 LF이며 줄 끝 공백이 없다. 빈 원본 줄의 문맥은 공백 하나로, `.gitattributes`가 허용하는 형식이다.

엔진의 기존 raw 봉인 계약(구역 `SectionSeal`, 컨트롤 하위 raw 봉인)을 바탕쪽 원시 목록에 그대로 적용했다.

- `src/model/document.rs`: `SectionDef.raw_master_pages_seal: Option<[u8; 32]>`를 추가했다. `#[serde(skip)]`라 구역 모델 다이제스트에 실리지 않는다. 엔진 안의 `SectionDef` 리터럴 49곳은 모두 `..Default::default()`를 써서 컴파일에 영향이 없음을 확인했다.
- `src/model/raw_provenance.rs`
  - `seal_body_raw_provenance`(로드 픽스업과 첫 paginate 뒤 호출)가 구역의 `section_def`와 첫 문단의 `Control::SectionDef` 사본을 봉인한다.
  - `SectionDef::seal_raw_master_pages`: 최상위 `LIST_HEADER` 수와 확장이 아닌 바탕쪽 수가 같을 때만 `record_digest(&master_pages)`로 봉인한다. 영역 0×0 목록(파서가 건너뛰는 메모 상자)이나 확장 바탕쪽이 섞이면 봉인하지 않으며, 종전대로 원시를 쓴다.
  - `raw_master_pages_start`: 원시 목록 시작 위치
  - `stale_raw_master_pages_start`: 봉인과 현재 모델이 다를 때만 그 위치를 준다.
  - 엔진 시험 `jueony_g038_master_page_raw_seal_follows_the_model`: 무변경, 모델 변경, 0×0 목록, HWPX 출처를 확인한다.
- `src/serializer/body_text.rs`: 구역을 모델에서 다시 쓸 때 첫 문단의 구역 정의가 stale이면 그 원시 목록을 뺀 사본으로 쓴다(`without_stale_master_page_lists`). 그러면 기존 `serialize_section_def`가 모델에서 바탕쪽을 만든다. 원시 목록 앞의 다른 레코드는 그대로 쓴다. 목록 머리의 문단 수가 모델과 다르면 그 머리도 모델에서 다시 만든다.

엔진 자체 바탕쪽 편집(`master_pages.rs`)이 원시 목록을 지우는 방식과 같은 경계(최상위 목록과 그 하위 레코드)를 쓴다. 이 방식은 기록 경로에서 판정하고 모델을 바꾸지 않는다. 원본 바탕쪽을 바꾸지 않은 문서는 봉인이 맞으므로 원시 바이트를 그대로 쓴다.

### 래퍼 (`style_order_all.rs`)

- **저장 대조.** 이동한 HWP 바탕쪽은 모델에서 새로 기록되므로, 저장본 대조의 구역 다이제스트에서 봉인된 바탕쪽의 원시 목록만 뺀다(`comparable_section_digest`). 바탕쪽 모델(문단·스타일 ID·원문)은 다이제스트에 남아 계획과 같아야 한다.
- **원시 목록 재현 확인.** 바탕쪽 참조가 바뀌는 HWP 이동이면, 저장·재열기한 기준 문서의 봉인을 일부러 어긋나게 해 모델에서 다시 쓴다. 다시 연 원시 목록이 기준 문서의 원시 목록과 바이트까지 같아야 한다(`master_page_references_change`, `force_master_page_rewrite`, `raw_master_lists`). 모델이 원시 목록의 모든 내용을 담는다는 확인이며, 다르면 이동 전에 거절한다. 한컴 원본처럼 모델이 다 담지 못하는 바탕쪽은 종전처럼 거절된다. 손실이 생기는 방향으로는 열리지 않는다.
- 같은 문서에서 두 번째 이동도 된다. 확인 기준이 현재 문서를 저장·재열기한 사본이기 때문이다.

### 시험

- 엔진: `model::raw_provenance::tests::jueony_g038_master_page_raw_seal_follows_the_model`
- 래퍼: `rhwp::style_order_all::tests::g038_hwp_master_page_references_reach_the_file`
  - 시료 만들기: 엔진의 바탕쪽 편집(`set_master_page_text_native`)으로 바탕쪽을 만들고 그 문단을 뒤 스타일로 지정한다. HWP로 저장해 다시 열면 봉인된 원시 목록이 생긴다.
  - HWP·HWPX에서 확인한다(봉인은 HWP에만 있음).
    - 이동 `Ok(true)`
    - 재열기 뒤 바탕쪽 스타일 ID가 이동 결과다(파일 반영)
    - 선언 교환
    - 되돌리는 두 번째 이동
    - 원시 목록 바이트가 원래와 같다
    - 체크포인트 복원으로 원래 바이트
- 앱: `apps/editor-native/tests/g038_hwp_master_page_style_order.rs`(Windows)
  - 시료 만들기: 공개 API로 스타일 두 개와 공용 바탕쪽 글(`set_section_master_line`)을 만든다. HWPX의 `Contents/masterpage*.xml`에서 바탕쪽 문단을 뒤 스타일로 바꾼 뒤 HWP 파일로 저장해 연다.
  - 확인
    - `move_paragraph_style` 뒤 저장한 HWP의 바탕쪽 스타일 ID(HWPX 투영으로 읽음)
    - 바탕쪽 글, 선언 교환
    - 두 번째 이동
    - Undo 두 단계 뒤 원래 바이트, 연 파일 불변
- 회귀: 래퍼·앱의 `g038_*` 전부, HWP 원시 바이트 보존 관련 엔진 시험(`raw_provenance`, `serializer::body_text`)

### 남은 것과 위험

- 이제 엔진의 다른 바탕쪽 모델 변경도 HWP 파일에 실린다. 스타일 삭제·순서 재배치나 로드 뒤 다시 paginate하며 바탕쪽 모델이 바뀌는 경우가 그렇다. 그때 그 바탕쪽은 원시 바이트 대신 모델 기록이 되며, 이전에는 변경이 조용히 사라지던 곳이다. 모델이 담지 못한 원시 내용이 있으면 이 경로에서 빠질 수 있다. G038 이동은 위의 재현 확인으로 막지만, 엔진의 다른 명령은 확인하지 않는다. 통합 실행에서 HWP 바탕쪽 왕복 시험을 함께 봐 주기 바란다.
- 확장 바탕쪽(구역 끝 목록, 확장 플래그)과 0×0 목록이 섞인 구역 정의는 봉인하지 않는다. 그 바탕쪽 참조가 바뀌는 이동은 종전대로 거절된다.
- 한컴 원본 HWP 바탕쪽의 재현 확인 통과 여부는 실제 문서로만 알 수 있다(외부 시료 필요).

### G038 · 통합 시험 실패 1건 정리 (5차 뒤, 통합 `97759b045`)

통합 담당의 실제 실행에서 nr11-style-defs의 `1b768eef3` 뒤에도 `rhwp::paragraph_alignment::tests::g038_refuses_opaque_style_records_and_special_stories`가 실패했다. 실패 지점은 `paragraph_alignment.rs:3227`이고, 기대는 `Err(UnsupportedContent)`, 실제는 `Err(EditFailed)`였다. 시작 전에 `claude/native-integration-20261201`(`9d6a494b3`)을 합쳤다.

**단언이 가리키는 경우.** HWPX에서 연 문서에 메모리로 1×1 표를 넣고, 저장·재열기 없이 바로 쓰지 않는 문단 스타일을 옮긴다. 이동은 거절되어야 하고 문서는 그대로여야 한다.

**원인(코드 읽기, 실행 확인 아님).** 4차 노트 6번은 이 표가 평면 표 경로를 통과하지 못해 전체 순회 경로로 넘어간다고 적었다. 그 경로의 증명 실패 값은 이미 `UnsupportedContent`였는데도 `EditFailed`가 났다. 그러므로 실패는 평면 표 경로에서 나온 것으로 본다. 평면 표 확인(`style_order_flat_table`)의 조건은 다음과 같고, 메모리에 넣은 표는 모두 충족한다.

- 한 구역, 한 쪽
- 잠기지 않은 표 하나
- 셀 문단이 지원 범위 안
- 표 전체가 한 쪽 안

그 뒤 이야기 경로 공통 검증(`move_paragraph_style`의 `story`/평면 표/중첩/머리말 분기)은 계획을 새 코어에 올리고 같은 형식으로 저장·재열기한다. 그리고 구역 상태, 자원 상태, 조판, 읽은 표 스타일이 현재 문서와 같은지 본다. 이 검증의 실패 값이 `EditFailed`였다. 메모리 삽입 직후 문서는 새 코어에 올린 사본이 현재 상태를 그대로 재현하지 못한다. 저장·재열기한 같은 문서는 `check_flat_cell_style_order`처럼 통과한다. 이 검증은 모두 편집 전 사본에서 돌기 때문에 계약상 '이동 전 거절'(`UnsupportedContent`)이어야 한다. 평문 경로(`1b768eef3`)와 전체 순회 경로(`61715bddc`)는 이미 그렇게 바뀌었고, 이 분기만 남아 있었다.

**결정과 수정** (`68167e6ad`)

- 단언이 맞다. 메모리 삽입 직후 이동은 증명할 수 없으므로 거절이고, 저장·재열기 뒤에는 옮긴다(4차 시험 `g038_inserted_table_document_moves_after_save_and_reopen`). 시험은 바꾸지 않았다.
- `paragraph_alignment.rs`: 이야기 경로 검증의 실패 값을 `EditFailed`에서 `UnsupportedContent`로 바꿨다. 이 값을 쓰는 곳은 모두 `atomic_edit` 앞이다. 편집 안의 사후 확인은 `EditFailed`로 남는다.
- `style_order_all.rs`: 전체 순회 경로에도 평문 경로와 같은 사전 확인을 넣었다. 새 코어에 올린 계획 모델의 구역 다이제스트와 스타일 필드가 계획과 다르면 편집 전에 거절한다. 예전에는 이런 경우 편집 안의 사후 확인에서 `EditFailed`로 끝났다. 실패가 어느 경로에서 나든 이 시험의 거절 값은 `UnsupportedContent`가 된다.
- 다른 시험이 `move_paragraph_style`의 `EditFailed`를 기대하는 곳은 없음을 확인했다.

4차 6번의 '전체 순회 경로로 넘어간다'는 설명은 이 절로 바로잡는다. 거절 유지라는 결정은 같다. 시험은 실행하지 않았다(통합 담당이 다시 실행).

### N013 · 편집기 시험 실패 3건 정리 (통합 `cb8644793`)

통합 담당의 기본 기능 실행에서 다음 세 시험이 문서 계층의 `Unsupported`로 실패했다. 시작 전에 `claude/native-integration-20261201`(`1b3da888a`)을 합쳤다.

- `jueony::gallery_before_save::tests::n013_gallery_import_before_first_save_holds_for_both_formats`(63행)
- `jueony::gallery_before_save::tests::n013_declared_numbers_resolve_before_first_save_in_both_save_formats`(138행)
- `jueony::user_style_shortcuts::tests::n013_profile_declarations_resolve_against_stored_definitions_in_both_formats`(504행)

**거절한 검사.** 래퍼의 `check_style_reference_resources`(`paragraph_alignment.rs`)다. 휴대용 스타일 내보내기·가져오기를 포함한 스타일 포트가 모두 먼저 이 검사를 부른다. 이 검사는 DocInfo의 모델 밖 레코드가 알려진 기본값일 때만 통과시킨다. 변경 추적 레코드(`HWPTAG_TRACKCHANGE`, 0x20)는 `56,0,0,0` 뒤 1028바이트가 모두 0이어야 한다.

엔진의 새 문서 서식(`saved/blank2010.hwp`)의 DocInfo를 스크래치의 PowerShell 스크립트(CFB 읽기와 deflate 해제, 읽기 전용)로 풀어 확인했다. 모델 밖 레코드는 넷이다.

- `0x5E`(16바이트 0), `0x1E`(4바이트 0), `0x1F`(20바이트 0): 알려진 기본값과 같다.
- `0x20`(1032바이트): `38 00 00 00` 뒤에 0이 아닌 바이트가 983개다. 한글이 저장할 때 남긴 메모리 값으로 보인다.
- 스타일 레코드 22개는 모두 `serialize_style`이 같은 길이·끝 `00 00`·언어 1042로 다시 쓴다. 그러므로 스타일 조건은 통과한다.

새 문서는 이 서식을 파싱해 만들어지므로 저장 전 문서의 DocInfo에 이 레코드가 있다. HWP 기록기는 모델 밖 레코드를 그대로 쓰므로(`serializer/doc_info.rs`), 새 문서를 바로 HWP로 저장한 문서에도 같은 바이트가 남는다. 그래서 다음이 모두 거절됐다.

- 1·2번: 저장 전 문서의 HWP 사본과 실제 문서 가져오기
- 3번: 새 문서를 바로 HWP로 저장한 시료의 휴대용 내보내기

HWPX로 저장·재열기하면 이 레코드가 0으로 바뀌어 통과한다. nr11-style-defs가 자기 시험 시료를 HWPX로 거쳐 만든 이유가 이것이다.

**수정** (`6d9ae1965`)

- `check_style_reference_resources`는 엔진 자신의 빈 서식이 가진 변경 추적 레코드와 바이트까지 같은 레코드를 알려진 값으로 받는다(`blank_template_track_change`, 첫 호출 때 새 문서 하나로 읽어 `OnceLock`에 둔다). 그 밖의 0이 아닌 내용은 종전대로 불투명으로 거절한다. 이 바이트는 엔진이 만든 모든 문서에 같고, 스타일 편집이 건드리지 않는다.
- G038 시험 `g038_refuses_opaque_style_records_and_special_stories`의 첫 단언(새 문서를 바로 HWP로 저장한 문서의 이동 거절)은 이 서식 레코드를 불투명 레코드의 예로 쓰고 있었다. 이제 그 레코드는 알려진 값이므로, 시험이 레코드 한 바이트를 바꿔 불투명하게 만든 뒤 거절을 단언한다. 불투명 DocInfo 레코드 거절이라는 단언의 뜻은 같다.
- 새 래퍼 시험 `rhwp::style_order_all::tests::n013_new_documents_keep_a_known_track_change_record`
  - 저장 전 새 문서와 바로 HWP로 저장한 문서가 이 레코드를 가지고 검사를 통과한다.
  - 한 바이트를 바꾸면 거절한다.
- N013 시험 세 개는 바꾸지 않았다. 이 검사가 원인이었다면 그대로 통과해야 한다.

**확인이 필요한 것**

- 다른 시험 중 새 문서를 바로 HWP로 저장한 시료가 스타일 포트에서 거절되기를 기대한 것이 있으면 이제 진행된다. 주석을 찾아본 범위에서는 위 G038 단언만 그랬다. nr11-style-defs의 `character_style_link.rs`, `owned_character_style.rs`, `portable_construction.rs` 시료 주석('바로 HWP로 저장하면 거절')은 이제 사실이 아니지만, 시료가 HWPX를 거치므로 시험에는 영향이 없다.
- 저장 전 문서의 `doc_info_can_rebuild` 통과는 코드를 읽어 판단했다(서식에서 온 문서의 캐럿 예외가 이 경우를 위한 것). 새 래퍼 시험이 처음 확인한다. 시험은 실행하지 않았다.

### G038 · 편집기 통합 시험 실패 3건 정리 (통합 `cb8644793`)

세 건 모두 HWP에서 `Unsupported`였다. 시작 전에 `claude/native-integration-20261201`(`4be9eee13`)을 합쳤다.

**앱 계층 사전 검사는 없다.** `Jueony::move_paragraph_style` → `Host` → `Editing`은 버전과 원본 파일 고정만 확인하고 래퍼 `move_paragraph_style`을 그대로 부른다. 실패 행을 대조하니 두 건은 이동 성공 뒤의 읽기 단언이었고, 이동 자체가 거절된 것은 메모 한 건뿐이다.

- **`g038_hwp_master_page_reference_moves_into_the_saved_file`(96행).** 이동은 성공했다. 바로 앞 행에서 저장한 HWP의 바탕쪽 스타일이 바뀐 것까지 통과했다. 96행의 `section_master_line`은 엔진의 '편집 가능한 바탕쪽'만 읽는다(`get_master_pages_native`의 `master_plain`). 그 조건에는 바탕쪽 문단 스타일이 0이어야 한다는 것이 있는데, 이 시험은 바탕쪽 문단에 사용자 스타일을 붙이므로 읽기가 거절됐다. 시험을 고쳤다. 바탕쪽 글은 HWPX 투영에서 (스타일, 원문)으로 읽어 `[(앞 스타일, "바탕쪽 글")]`을 단언한다.
- **`g038_style_order_renumbers_hidden_comment_and_ruby_references_in_both_formats`(123행).** 이동, 참조 교환, 재열기 대조(121행)까지 통과했다. 123행의 `paragraph_style`(래퍼 `body_paragraph_style`)은 구조 편집이 가능한 본문 문단만 읽는데, 이 본문 문단은 숨은 설명과 덧말 컨트롤을 가진다. 시험을 고쳤다. 본문 문단의 스타일은 이미 대조한 참조 목록의 `paragraph` 항목으로 확인한다. HWP가 먼저 돌아 실패해서 HWPX는 이번 실행에서 확인되지 않았다.
- **`g038_style_order_renumbers_field_memo_references_in_both_formats`(117행).** HWP 이동 자체가 래퍼에서 `UnsupportedContent`로 거절됐다. HWP의 메모 글은 구역 끝 `MEMO_LIST`에 저장된다. 판독기(`parser/body_text/memo_tail.rs`)는 운반 문단과 목록 번호가 엄격한 조건을 모두 맞출 때만 그 글을 필드에 붙이고, 아니면 원시 레코드로 남긴다. 이런 문서에서는 전체 순회 이동의 증명(원시 구역 재생성 또는 저장·재열기 대조)이 성립하지 않아 이동 전에 거절된 것으로 본다. 정확히 어느 대조인지는 실행으로만 알 수 있다. 거절은 문서를 바꾸지 않는 안전한 결과다. 시험은 HWP에서 거절과 바이트 불변을 단언하도록 바꾸고, HWPX는 메모 참조 교환을 그대로 단언한다.

**커밋** `f8f961f9e`: 두 시험 파일. 코드는 바꾸지 않았다.

**남은 것.** HWP 메모 필드가 있는 문서의 스타일 순서 이동은 거절된다. 이 이동을 열려면 엔진의 HWP 메모 목록 왕복(쓰기와 다시 읽기가 같은 모델과 바이트를 내는지)부터 실행으로 확인해야 한다.

### N013 · 저장 전 가져오기의 `EngineFailure` (통합 `08d01b63b`)

`6d9ae1965` 뒤로 두 시험(`jueony_gallery_before_save.rs` 63행·138행)의 오류가 `Unsupported`에서 `EngineFailure`로 바뀌었다. 변경 추적 레코드 거절은 풀렸고, 그다음 단계에서 막힌 것이다. 시작 전에 `claude/native-integration-20261201`(`08d01b63b`)을 합쳤다.

**원인(코드 읽기).** `EngineFailure`는 래퍼의 `EditFailed`를 앱이 옮긴 값이다(`adapters::rhwp_wrap::edit_error`). 2차의 저장 전 경로는 세 번 가져왔다: HWP 사본, HWPX 사본, 그리고 실제 문서(`import_portable_styles`, 검증 형식 HWPX). 앞의 두 사본은 각 형식으로 저장·재열기한 문서라 통과할 수 있다. 마지막 실제 문서가 문제였다.

래퍼의 가져오기 설치(`paragraph_alignment.rs`의 `install_portable_styles`)는 계획 문서를 검증 형식으로 저장·재열기한 뒤 다음을 계획과 비교한다.

- DocInfo 모델 다이제스트(원시 레코드 캐시, 모델 밖 레코드, 문서 속성 포함)
- HWP 추가 스트림과 HWPX 보조 항목
- 구역 다이제스트

저장한 적 없는 문서의 모델은 HWP 서식(`blank2010.hwp`)과 메모리 편집으로 이루어져 있다. 이를 HWPX로 저장·재열기하면 원시 캐시, HWP 스트림, 서식 레코드가 사라지고 HWPX 항목이 생긴다. 그래서 이 비교는 구조적으로 같을 수 없고 `EditFailed`로 끝났다. 검증 형식을 HWP로 바꿔도 메모리 편집으로 생긴 문단·캐럿 상태가 재열기 사본과 같다는 보장이 없다.

**수정**

- `78af86070` 래퍼
  - 새 파일 `rhwp/memory_style_import.rs`(`rhwp.rs` 한 줄)와 공개 API `Document::import_portable_styles_before_first_save`를 추가했다. 메모리에서 만든 문서(`opened_format == None`)만 받는다.
  - 현재 리비전을 HWP와 HWPX로 저장해 다시 연 사본마다, 그 형식의 기존 증명을 그대로 거쳐 가져온다. 두 사본은 스타일 레코드만 덧붙여야 하고(다른 DocInfo 목록 수 불변), 새 스타일 ID와 서명이 같아야 한다. 서명은 이름, 영문 이름, 종류, 다음 스타일, 언어(0은 1042로 맞춤), 문단·글자 모양 ID, 양식 잠금이다.
  - 실제 문서는 그 레코드를 덧붙이는 한 편집이다. 편집 안에서 구역이 그대로인지 확인하고, HWP와 HWPX로 저장·재열기해 같은 스타일이 읽히는지 확인한다. 하나라도 어긋나면 되돌린다.
- `47defb830` 앱: `Host::import_reviewed_gallery_styles_before_first_save`는 이 래퍼 경로 하나만 부른다(`Editing::import_portable_styles_before_first_save`, `RhwpWrap::import_portable_styles_before_first_save`). 사본 두 번 가져오기는 래퍼로 옮겼다.
- `218ede77e` 래퍼 시험 `rhwp::memory_style_import::tests::n013_in_memory_import_holds_for_both_first_saves`
  - 새 문서에 글을 넣고 가져온 뒤 HWP·HWPX 첫 저장본에서 선언과 원문을 확인한다.
  - 체크포인트 복원으로 한 편집임을 확인한다.
  - 파일에서 연 문서는 거절한다.

**엔진 오류를 보이게 한 것.** `DocumentError`·`EditDocumentError`는 값이 없는 열거형이라 문자열을 실을 수 없다. 그래서 거절 지점에서 표준 오류로 단계와 원래 오류를 출력한다. 실패한 시험의 출력에 그대로 나온다.

- 새 경로는 `[rhwp-wrap N013] import into a document created in memory: <단계>: <오류>` 형식으로 출력한다. 단계는 사본 저장·열기·가져오기, 덧붙인 레코드 불일치, 실제 문서 저장·재열기다. 저장 실패는 엔진의 `HwpError`를, 사본 가져오기 실패는 래퍼 오류를 그대로 찍는다.
- 공용 `install_portable_styles`의 두 `EditFailed` 지점도 출력한다. 하나는 저장·재열기 비교에서 DocInfo·스트림과 구역 중 무엇이 달랐는지, 다른 하나는 설치 뒤 사후 확인이다. 동작은 바꾸지 않았다.

시험은 실행하지 않았다. 두 N013 시험은 바꾸지 않았다. 다음 실행에서 실패하면 위 출력이 원인 단계를 알려 준다.

### G038 바탕쪽 패치와 셀 나누기 회귀 의심 (통합 `08d01b63b`)

통합 담당은 `tests/native_cell_subdivision.rs`의 `cell_subdivision_same_format_reopen_and_single_undo` 79행 회귀를 보고했다. 내용은 다음과 같고, 원인 후보로 바탕쪽 엔진 패치(`-g038-hwp-master.patch`)를 들었다. 시작 전에 `claude/native-integration-20261201`(`766b7424a`)을 합쳤다.

- 시료: HWPX로 만든 표 문서를 HWP로 변환해 다시 연 것
- 동작: 1×3 셀 나누기
- 기대 `Err(Unsupported)`, 실제 `Ok(revision 1)`

**판단: 이 패치는 이 문서에서 작동하지 않는다(코드 읽기).**

- 시료는 새 문서에 표를 넣은 것이다(`tests/support/cell_subdivision_fixture.rs`). 새 문서 서식에는 바탕쪽이 없다(편집기로 만든 HWPX 시료의 `masterPageCnt="0"`). 그래서 HWP로 변환·재열기한 구역 정의에는 바탕쪽 원시 목록(`LIST_HEADER`)이 없다.
- 패치의 봉인(`seal_raw_master_pages`)은 원시 목록이 있을 때만 값을 둔다. 없으면 `None`이다.
- 기록기 변경(`without_stale_master_page_lists`)은 봉인이 있고 바탕쪽 모델이 바뀐 경우에만 사본을 바꾼다. 그 밖에는 받은 문단을 그대로 돌려주므로 출력 바이트는 패치 전과 같다.
- 봉인 필드는 `#[serde(skip)]`라 구역 다이제스트(`section_model_digest`)와 직렬화 판정에 들어가지 않는다.
- 셀 나누기의 HWP 판정(`raw_section_can_rebuild`, `HwpSubdivisionProof`의 원시 레코드·저장 사본 대조)이 쓰는 기록 경로는 이 문서에서 패치 전과 같다. 그리고 패치가 작동하는 경우에도 원시 목록 대신 모델 기록을 쓰게 될 뿐이어서, 재구성 판정은 더 엄격해지는 쪽이다. 거절이 성공으로 바뀌는 방향이 아니다.

**확인 시험** (`ef24bf3d6`). `rhwp::style_order_all::tests::g038_master_page_seal_is_absent_without_master_pages`는 위 시료와 같은 구성(새 문서 + 2×2 표 → HWPX → HWP)에서 HWPX·HWP 모든 구역 정의가 다음을 만족하는지 확인한다. 이 판단이 틀렸다면 이 시험이 먼저 실패한다.

- 바탕쪽 없음
- 원시 목록 없음
- 봉인 없음
- stale 없음

**참고할 사실**

- 이 단언(HWPX를 HWP로 바꾼 문서의 1×3 거절)은 `5940002ea`(11-25, '1×3 HWPX 셀 나누기 허용')에서 들어갔다. 그 뒤 11-27에 HWP 셀 나누기 증명(`HwpSubdivisionProof`, '네 트랙·여덟 축까지 정확한 셀 나누기 검증')이 추가되어 HWP 1×3도 검증 경로를 가진다.
- 이 시험이 11-27 뒤에 통과한 기록이 있는지 먼저 확인하면 좋겠다. 통과 기록이 없다면 이 단언은 HWP 확장 전의 기대일 수 있다.
- 오늘 들어온 엔진 패치 중 HWPX→HWP 변환기, HWP 기록기, 출처 봉인, 셀 나누기 명령을 고친 것은 이 패치뿐이다. 셀 나누기 래퍼와 그 도우미(`table_rows.rs`, `preservation.rs`)도 오늘 동작이 바뀌지 않았다(`8a75fcc21`은 하위 모듈 추가뿐).
- 셀 나누기는 이 세션의 ID가 아니어서 시험과 코드는 바꾸지 않았다. 패치도 바꾸지 않았다. 확인 방법: 이 패치 파일 하나를 빼고 엔진을 준비해 같은 시험을 한 번 돌리면 패치와의 관계가 바로 갈린다.

## N013 · 가져오기와 함께 하는 번호 선언 일괄 배정 (통합 `ae83b3e6a` 뒤)

12-01 인계(`docs/nr-11-12-handoff-20261201.md`)가 별도 범위로 남긴 '프로필에 선언한 번호키의 일괄 적용'을 기관 스타일 가져오기(1899)에 연결했다. 1차의 메뉴 1705는 같은 배정을 따로 실행하는 명령이었다. `a674d0bad`. 빌드·시험은 실행하지 않았다.

**사용자 동작**

- 가져오기 확인 창에 프로필의 번호 선언(`Ctrl+N: 스타일 이름`)과 다음 조건을 함께 보여 준다: '가져온 뒤 모든 선언이 문서의 스타일과 정의에 맞을 때만 한 번에 배정'. 이 승인이 가져오기와 번호 배정을 함께 덮는다.
- 가져오기(한 편집)와 적용 제안이 끝나면 1705와 같은 판정으로 선언을 해석한다. 판정은 정의 대조, 이름 하나, 기본 스타일 제외, 중복 선언이다.
  - 모두 맞으면 번호를 한 번에 바꾸고 알림에 '프로필의 번호 선언 N개를 배정했습니다'를 덧붙인다. 번호 배정은 문서 편집이 아니다.
  - 하나라도 맞지 않으면 1705의 읽기 전용 검토 창에 선언별 사유를 보여 주고 아무 번호도 바꾸지 않는다. 예: 프로필에 없는 이름, 같은 이름의 다른 정의.
  - 이미 모두 배정되어 있으면 아무것도 하지 않는다.
- **재시작 복원.** 가져오기 뒤의 문서는 항상 변경된 상태라, 배정은 기존 규칙대로 창 세션에 있다. 새 저장 후크(`persist_session_user_style_shortcuts`, `window_document_save.rs`의 저장 성공 직후 한 줄)가 문서를 깨끗하게 만든 저장 뒤에 세션 번호를 저장본 기록에 쓴다. 기록은 수동 번호 배정과 같은 저장소이고, 문서·업무·저장 내용 지문에 묶인다. 그래서 재시작 뒤 같은 파일을 열면 복원된다.
  - 이 문서의 번호만 쓰고, 각 번호가 저장된 문서에서 같은 ID·이름의 스타일을 가리킬 때만 쓴다(`restore_user_style_shortcuts` 검증).
  - 번호가 없는 세션은 기존 기록을 지우지 않는다. 저장 전 새 문서의 첫 저장에도 적용된다.
- **Undo와의 관계.** 가져오기를 Undo하면 그 스타일이 사라진다. 남은 세션 번호는 기존 보호대로 사용 시 '배정 만료'로 거절된다. 그 뒤 저장해도 스타일 검증에 걸려 기록되지 않는다. 번호 배정 자체는 문서 기록(Undo)에 들어가지 않는다. 수동 번호 배정과 같다.
- 미리보기(1701) 안내 문구를 '번호 선언은 기관 스타일 가져오기 검토 또는 '기관 프로필 번호 선언 적용…'에서 확인한 뒤에만 배정합니다.'로 바꿨다.

**바꾼 파일**

- `window_gallery_style_shortcuts.rs`: 1705의 검토·배정 본체를 `bind_declared_gallery_shortcuts(…, DeclaredApproval)`로 나눴다. 1899용으로 `bind_declared_after_gallery_import`를 추가했다.
- `window_body_style.rs`: 가져오기 확인 문구, 가져오기 뒤 호출, 저장 후크 본체, 미리보기 문구
- `window_document_save.rs`: 저장 성공 직후 후크 호출 한 줄

**시험** (`native-isolated-desktop-tests`)

- 새 시험 `window::window_body_style::gallery_style_shortcuts::tests::n013_gallery_import_binds_declared_digits_and_restores_them_after_save_in_both_formats`. HWP·HWPX에서 확인한다.
  - 알 수 없는 선언이 섞인 프로필: 가져오기는 되고 검토 창에 사유, 번호 무변경
  - 정상 프로필: 가져오기 한 편집, 알림의 배정 문구, Ctrl+2가 가져온 스타일을 한 편집으로 적용, Undo
  - 저장 메뉴 뒤 저장본 기록의 Ctrl+2, 세션을 비우고 다시 연 뒤 Ctrl+2 복원 적용, 다른 이름 저장본의 스타일·원문
  - 프로필 바이트 불변
- 기존 시험 조정: `n013_gallery_import_only_and_apply_are_separate_edits_in_both_formats`는 이제 알림 앞부분을 비교하고 배정 문구를 확인한다. `n013_saved_gallery_basics_…`의 미리보기 문구 단언을 새 문구로 바꿨다.

**N013·G038 수용 기준의 다른 공백**

- 수용 기준은 두 행 모두 '파일 재열기의 참조·상속과 한글 단축키·서식 결과'다. N013 범위 문장에 다음 항목이 있는데, 지금까지의 구현으로 코드상 대응이 있다.
  - 내용 없는 새 문서의 경고·확인·stale 차단: 2차의 저장 전 가져오기와 `memory_style_import`
  - 가져온 뒤 정의 대조: 선언 해석의 정의 비교
- G038의 남은 코드 항목은 HWP 메모 필드 문서의 이동 거절이다. 엔진의 HWP 메모 목록 왕복을 실행으로 확인해야 하므로 이번에 하지 않았다.
- 한글 2024 대조는 외부 환경 필요(12-01 결정대로 후속 환경 검증).

## N013 · 17차 창 시험 두 건과 모달 후크 (통합 `d0b7efed6` 뒤)

통합 `09f0e76b7`의 17차에서 N013 창 시험 두 건이 실패했다. 하나는 시험 실행 파일 전체를 중단시켰다. `681493f8d`, `63238035e`. 빌드·시험은 실행하지 않았다.

**저장 전 가져오기 뒤 첫 저장** (`n013_gallery_import_before_first_save_applies_and_saves_in_both_formats`)

- 원인: 첫 '다른 이름으로 저장'에 `first-save.hwp`를 넣었는데 `first-save.hwp.hwpx`가 돌아왔다. 저장한 적 없는 문서의 저장 창은 HWPX 형식으로 열린다. Shell은 고른 파일 형식의 확장자를 붙이므로 HWPX 형식에서 친 `.hwp` 이름에도 `.hwpx`가 붙는다.
- 의도한 동작: 형식과 확장자는 저장 창의 파일 형식이 정한다. 제품은 바꾸지 않았다.
- 시험 수정: 사용자처럼 저장 창의 파일 형식을 고르게 했다(`DOCUMENT_SAVE_FORMAT_REQUEST`). 처음은 HWPX에서 HWP로 바꾸고, HWP로 저장한 뒤의 다른 이름 저장은 HWP에서 HWPX로 바꾼다. 같은 방식은 `recovery_process_test`가 이미 쓴다. 저장 뒤에는 바인딩된 파일 이름이 친 이름과 같은지도 확인한다.
- 중단 원인: 경로 단언이 `check_dialog` 안에서 실패했다. 이 후크는 창 프로시저(`extern "system"`) 아래에서 돈다. 여기서 난 panic은 풀리지 못하고 프로세스를 끝낸다.

**모달 후크의 실패 처리** (`file_dialog/modal_test.rs`)

- 제품 코드가 부르는 시험 후크를 `contained`로 감쌌다.
  - 대상 후크: 저장·선택 창 구동, 첨부 선택, 업무 첫 저장, 형식 선택, 암호 사본 필터 단언, 선택 뒤 실행하는 `AFTER_*` 클로저, 문서 열기 단계 단언
  - panic을 잡아 첫 실패 문구를 `HOOK_FAILURE`에 남기고 표준 오류에 찍은 뒤, 취소된 대화상자처럼 돌아간다.
- `on_test_desktop`과 캡션 데스크톱 시험틀은 시험 본문이 끝나면 남은 실패를 시험 스레드에서 panic으로 보고한다. 그 뒤 단언이 취소 때문에 먼저 실패해도 후크 문구는 출력에 남는다.
- 시험틀 밖에서 대화상자를 직접 부르는 두 시험은 직접 확인한다: 업무 첫 저장, 인쇄 미리보기 PDF 사본.
- 이 외의 별도 데스크톱 시험틀은 바꾸지 않았다. 그 시험틀에서는 실패한 후크가 취소처럼 보이고, 문구는 표준 오류에만 남는다.

**번호 선언 한 번 승인** (`n013_gallery_declared_digits_apply_in_one_approval_in_both_formats`)

- 실패 문구는 중단으로 사라졌다. `a674d0bad`와 대조한 결과는 다음과 같다.
  - 가져오기 뒤 배정은 세션 번호만 바꾼다. 시험은 저장본을 다시 연 직후 세션을 비우므로 이 변경과 관계없다.
  - 1705 경로의 판정·문구·저장은 바뀌지 않았다.
  - 저장 후크는 창의 저장 명령에서만 돈다. 이 시험은 `save_new_file`을 직접 부르므로 영향이 없다.
- 찾은 원인은 이 시험 자체의 가정이다(`021dbb8f9`부터). HWP 회차 끝에서 저장본 기록의 Ctrl+2를 복원하면 그 번호가 창 세션에 남는다. 문서를 열어도 세션 번호는 지워지지 않는다. 그래서 HWPX 회차의 '아무 번호도 배정하지 않음' 단언(`user_style_shortcuts`가 비어 있음)이 실패한다.
- 수정: 회차마다 일반 문서를 연 뒤 세션을 비워 새 창처럼 시작한다. 다른 문서의 남은 번호는 판정에서 `ScopeChanged`로 다시 잡히므로 제품 동작은 맞다.
- 같은 묶음의 `…_import_binds_declared_digits_…`는 이미 회차마다 세션을 비운다. 저장 메뉴 경로도 확인했다: 세션 번호는 문서 ID로 판정하므로 Undo 뒤에도 저장 후크가 기록한다.

## N013 · 18차 가져오기 시험 실패와 멈춤 방지 (통합 `4cc77b375` 뒤)

통합 `4cc77b375`의 18차에서 N013 시험 한 건이 실패했다. 실패 직후 다음 시험은 18분 동안 멈춰 강제로 끝냈다. `5eef2c6e2`, `27e30975a`. 빌드·시험은 실행하지 않았다.

**가져오기만·가져오고 적용** (`n013_gallery_import_only_and_apply_are_separate_edits_in_both_formats`)

- 원인: 한 회차에서 `author_profile`을 두 번 부른다(원래 프로필과 승인 중 바꿔 넣을 프로필). 두 번째 내보내기가 같은 `package-{ext}.json`을 만들려다 `TargetExists`로 거부됐다. 내보내기는 기존 대상을 덮어쓰지 않는다.
- 수정: 호출마다 `scratch` 안에 자기 폴더를 만들어 seed와 패키지를 쓴다. 이 폴더를 편집기보다 먼저 선언했으므로, 폴더를 지우기 전에 편집기가 먼저 해제돼 파일을 닫는다.

**실패 뒤 멈춤** (`window::window_body_style::tests::body_style_menu_applies_and_cancels_through_win32`)

- 위 실패는 대화상자나 메뉴를 열기 전, 프로필을 만드는 단계에서 났다. 그 시점에 열린 것은 시험 창뿐이었다.
- 시험 본문은 대화상자 루프 밖에서 돌므로, 본문의 단언이 실패할 때 같은 스레드에 열린 모달은 없다.
- 게다가 스레드가 끝나면 그 스레드의 창과 메뉴는 Windows가 없앤다. 갤러리 시험 하나가 실패했다고 다음 시험 스레드에 팝업이 남지는 않는다.
- 멈춘 문단 스타일 시험은 별도 원인을 확인해야 한다. 응답 없는 모달 하나가 그 원인일 수 있다. 예를 들어 `open_document_path`는 열기가 실패하면 `MessageBoxW`로 오류를 띄운다. 이 상자를 닫는 구동기가 없으면 시험은 끝없이 기다린다. 이 시험은 이 묶음 밖이라 고치지 않았다.

**갤러리 시험의 감시 타이머** (`window_gallery_style_shortcuts_test.rs`)

- 네 시험 모두 창을 만든 직후 `Watchdog`를 시작한다. 250 ms 타이머가 시험 창 스레드의 보이는 대화상자(`#32770`)와 메뉴(`#32768`)를 본다.
- 맨 위 창이 20초 동안 그대로면 다음을 한다.
  - 메뉴를 닫는다.
  - 취소 단추가 있는 대화상자는 취소로 닫고, 예/아니요 질문은 취소로 끝낸다.
  - 남은 단계를 버리고, 그 이유를 `HOOK_FAILURE`에 남긴다.
- 시계는 한 모달 루프가 기다리는 동안만 간다. 맨 위 창이 바뀌거나 틱 사이가 2초 넘게 벌어지면(루프 밖에서 시험이 돈 것) 다시 잰다.
- 단계 구동 타이머(`drive`)도 `contained` 아래에서 돈다. 단계의 단언이 실패해도 창 프로시저를 넘어 풀리지 않는다. 그때 남은 대화상자는 감시 타이머가 닫는다.
- `run()`은 명령이 끝나면 남은 실패를 먼저 보고한다. 감시 타이머를 해제하면(실패로 풀릴 때도) 두 타이머를 멈추고 후크 요청을 비운다.
- 이를 위해 `modal_test`의 `contained`를 크레이트 안에 열었고, 실패 기록은 `record_hook_failure`로 나눴다.

## 19차 문단 스타일 메뉴 시험 멈춤과 G120 (통합 `f45c110a3` 뒤)

통합 `f45c110a3`의 19차에서 N013 시험은 모두 통과했다. 그러나 근처 창 시험 두 건이 앱 시험 실행을 깨뜨렸다. `bbe1b948f`, `04232d5c4`. 빌드·시험은 실행하지 않았다.

**문단 스타일 메뉴 시험 멈춤** (`window::window_body_style::tests::body_style_menu_applies_and_cancels_through_win32`)

- 무엇이 기다리나: `exercise_style_menu`의 첫 `send_command(hwnd, MenuCommand::ParagraphStyle)`이다. 구동 타이머 없이 커서만 둔 채 명령을 보내고 "본문 범위" 안내를 기대했다.
- 원인: `1d1ce4ad0`(11-29, "Apply a stored paragraph style directly at a plain body caret")부터 `choose_body_style`이 `capture_body_style_application`을 쓴다. 이 함수는 일반 본문 커서도 대상으로 받는다. 그래서 같은 명령이 이제 스타일 팝업 메뉴를 연다. 아무도 닫지 않으므로 `TrackPopupMenu` 루프에서 끝없이 기다린다.
- 오늘 이 파일을 바꾼 네 커밋(`a674d0bad`, `93cf05848`, `e6661cd38`, `a7fe19563`)은 이 경로를 바꾸지 않았다.
- 판단: 커서 적용은 의도된 제품 동작이다. 제품은 그대로 두고 시험을 고쳤다.
- 시험 수정: 첫 명령을 팝업 구동기(`operate_popup`, 키 없음)로 열고 취소한다. 수정본이 변하지 않았는지 확인하고, 감시 타이머가 남긴 실패가 없는지 본다. 범위를 고른 뒤의 나머지 단계는 그대로다.

**감시 타이머 공유** (`file_dialog/modal_test.rs`)

- 갤러리 시험의 감시 타이머를 `ModalWatchdog`로 옮겨 다른 창 시험도 쓰게 했다. 동작은 18차와 같다: 20초 동안 응답 없는 대화상자나 메뉴를 취소하고, 이유를 `HOOK_FAILURE`에 남긴다.
- 시작할 때 문맥 함수를 받는다. 갤러리 시험은 남은 단계를 보고하고 버린다.
- 문단 스타일 메뉴 시험(두 형식 회차마다)과 N013 사용자 스타일 번호 시험(`N013UserStyleShortcuts`)도 창을 만든 직후 이 타이머를 시작한다.

**G120** (`window::window_body_font::tests::g120_format_modal_checks_bound_source_and_scope`)

- 단독으로는 통과하고 전체 단일 스레드 실행에서는 실패했다. 실패 문구는 위의 멈춤으로 강제 종료되며 사라졌다.
- 남은 시험용 정적 값 가설을 확인했다.
  - `STYLE_TEST_ANCHOR`(`set_test_style_menu_position`), `MACRO_TEST_PROFILE`, `TEST_WINDOW_DPI`, `DECLARATION_POPUP_ANCHOR`, `HOOK_FAILURE`, 파일 대화상자 요청은 모두 `thread_local!`이다.
  - 이 시험들은 값을 `on_test_desktop`이 시험마다 새로 띄우는 스레드 안에서 정한다. 그 스레드가 끝나면 값도 사라지므로 다음 시험으로 넘어갈 수 없다. 정리 가드를 더해도 하는 일이 없어 넣지 않았다.
- G120은 스타일 메뉴 위치를 읽지 않는다. 글꼴 팝업은 캐럿 위치(`body_font_popup_anchor`)에, 탭 위치는 대화상자에 기댄다.
- 프로세스 전역 정적 값도 찾아봤다. 탭 컨트롤 ID 카운터, 모델 요청 표 같은 것뿐이다. 오늘 들어온 환경 설정·업무 세션 계층에도 전역 캐시는 없다.
- 원인은 아직 모른다. 멈춤을 고쳤으니 다음 전체 실행에서 G120 실패 문구가 남을 것이다. 그 문구로 다시 보아야 한다.
  - 전역 자원 소진(USER/GDI 핸들, 데스크톱 힙)이 후보다. 단독으로는 통과하고 앞선 시험이 많을 때만 실패하는 양상과 맞는다.
  - G120은 이 묶음 밖이므로 바꾸지 않았다.

## G038 · 창 시험 두 건의 기대 갱신 (통합 `889d65063` 뒤)

통합 `f45c110a3`에서 G038 창 시험 두 건이 단독 재실행으로도 실패했다. `4e58bb21b`, `99aeab240`. 제품과 래퍼는 바꾸지 않았다. 빌드·시험은 실행하지 않았다.

**모든 소유자 이동** (`g038_native_all_owner_style_order_in_both_formats`)

- 실패 위치는 이동이 아니라 이동 전 확인이다. `reference("opened", false)`에서 저장본의 본문 0번 문단 스타일을 읽다가 `Err(Unsupported)`가 났다.
- 원인: object-stories의 본문 0번 문단은 사각형 글상자를 품고, 1번 문단은 표를 품는다.
  - 문단 스타일 읽기(`body_paragraph_style`)는 구역·단 정의 외의 컨트롤이 있는 문단을 일반 문단이 아니라며 거부한다.
  - 따라서 HWP만의 문제가 아니다. HWP 회차가 먼저 돌아 먼저 실패했을 뿐이다.
  - 창의 이동 사전 검사는 이 시험에서 아직 불리지도 않았다. 래퍼(`ce609a72b`)와 어긋나는 쪽도 없다.
- 수정: 본문 참조는 표 뒤의 빈 일반 문단(본문 2번)에서 읽는다.
  - 문서 순서로 일곱째 문단 목록이므로 0번 문단과 같은 `first`를 참조한다.
  - 문단 글자가 비어 있는지도 확인한다. 이동 뒤와 다른 이름 저장 뒤의 기대(`second`)는 그대로다.

**두 문단 캡션 이동** (`g038_native_style_order_roundtrips_and_undoes_once`의 캡션 단계, `assert_g038_caption_style_order`)

- 실패 위치: 두 문단 캡션의 스타일 이동이 거부되리라 기대했는데 받아들여졌다.
- 원인: 두 문단 캡션은 직접 캡션 경로가 아니어서 모든 소유자 경로(`move_paragraph_style_everywhere`)로 간다.
  - 이 문서는 새 문서(빈 서식)에서 만들었다. 서식의 변경 추적 레코드 때문에 `check_style_reference_resources`에서 걸렸었다.
  - `6d9ae1965`가 그 레코드를 아는 내용으로 받아들이면서 이 경로에 닿는다.
  - 래퍼는 object-stories의 두 문단 캡션으로 같은 경로를 두 형식에서 이미 증명한다. 따라서 의도된 결과로 보고 기대를 바꿨다.
- 새 기대(두 형식 모두):
  - 한 번 이동하면 두 캡션 문단, 두 셀, 본문 이웃 문단의 참조와 다음 스타일 연결이 함께 바뀐다. 쪽 배치는 같다.
  - 실행 취소 한 번이 연 직후의 바이트로 되돌리고, 두 번째 실행 취소는 아무것도 바꾸지 않는다.
  - 다시 실행과 다른 이름 저장을 거친 파일도 이동한 참조를 지닌다. 연 파일은 다시 쓰지 않는다.
  - 캡션 문단 참조는 새 보조 함수 `g038_caption_styles`로 HWPX 검사본에서 읽는다.

## A008·A011–A015 · ID 이름의 확인 시험 (통합 `7b9ea39ba` 뒤)

구현은 끝났지만 ID 이름의 시험이 없어 통합 실행으로 확인되지 않던 여섯 항목에 시험을 더했다. 모두 `apps/editor-native/tests/nr11_style_list_acceptance.rs`에 있다. 퍼사드(`jueony_editor_native`) 수준의 시험이며 창이나 데스크톱이 필요 없다. 빌드·시험은 실행하지 않았다.

| ID | 시험 | 커밋 |
|---|---|---|
| A008 다음 문단 스타일 | `a008_next_paragraph_style_continues_on_enter_after_reopen_and_undoes_once_in_both_formats` | `bce4bc41f` |
| A011 구역 개요 수준 적용·해제 | `a011_section_outline_level_applies_and_clears_after_reopen_and_undoes_once_in_both_formats` | `9ae130d53` |
| A012 새 기본 문단 번호 | `a012_basic_numbering_creation_reopens_undoes_once_and_refuses_invalid_plans_in_both_formats` | `9dd2f9bc1` |
| A013 문단 번호 모양 복제 | `a013_basic_numbering_clone_is_a_separate_definition_with_one_undo_in_both_formats` | `1e42fa121` |
| A014 기본 글머리표 생성 | `a014_basic_bullet_creation_reopens_undoes_once_and_refuses_invalid_characters_in_both_formats` | `722b9c606` |
| A015 저장된 번호·글머리표 적용·해제 | `a015_stored_numbering_and_bullet_apply_and_clear_keep_shared_definitions_in_both_formats` | `c29c3a2d9` |

**공통 흐름**

- HWP와 HWPX 각각으로 저장한 뒤 다시 연 문서에서 편집한다.
- 잘못된 입력은 저장 바이트를 바꾸지 않고 거부된다: 없는 정의·문단·수준, 기본 집합 밖 문자, 이미 목록이 있는 문단, 이전 판.
- 같은 편집을 다시 하면 판이 바뀌지 않는다.
- 저장하고 다시 열어 참조와 본문, 이웃 문단을 확인한다.
- 실행 취소 한 번이 편집 전 바이트로 되돌리고, 다시 실행이 편집을 되살린다.

**항목별 확인**

- A008: 문단 끝에서 Enter를 누르면 다음 스타일로 이어진다. 다시 연 뒤에도 같다. 본문 중간에서 나누면 스타일을 유지한다.
- A013: 복제본은 원본 정의와 원본 문단을 건드리지 않는 별도 정의다.
- A015: 한 문단을 해제해도 공유 정의와 이웃의 번호는 남는다. 한 문단은 번호와 글머리표 중 하나만 가진다.

**제품 공백과 외부 확인**

- 수용 기준 중 제품에서 빠진 부분은 찾지 못해 제품 코드는 바꾸지 않았다.
- 한글 2024의 단축키·서식 결과와의 대조는 외부 환경 확인으로 남긴다.

## N011·N013 · AI Agent 연결 (통합 `963dd78f1` 뒤)

`docs/native-rust-migration.csv`에서 `native_agent`가 PLANNED이던 두 항목을 CONNECTED 항목과 같은 방식으로 연결했다. 모델은 N012와 같다(`window_character_style_agent.rs`, `agent_review/character_style_definition.rs`). 빌드·시험은 실행하지 않았다. CSV는 바꾸지 않았다.

| ID | 메뉴 | 커밋 | 시험 |
|---|---|---|---|
| N011 스타일 가져오기 | 2141 `ModelStyleImport` "OpenAI 다른 문서의 문단 스타일 가져오기 제안…" | `72821ff75` | `n011_agent_call_parsing_refuses_unknown_missing_or_padded_fields`, `n011_agent_style_import_is_reviewed_preflighted_and_applied_once_in_both_formats`, `n011_agent_strict_reply_is_bound_to_the_source_style_list`, `n011_agent_strict_turn_through_an_injected_port_imports_once_in_both_formats` |
| N013 스타일마당 | 2142 `ModelGalleryImport` "OpenAI 기관 스타일마당 항목 가져오기 제안…" | `4590d33f6` | `n013_agent_call_parsing_refuses_unknown_or_padded_entries`, `n013_agent_gallery_import_is_reviewed_preflighted_and_applied_once_in_both_formats`, `n013_agent_gallery_import_into_a_never_saved_document_checks_both_formats`, `n013_agent_strict_reply_is_bound_to_the_profile_entry_list`, `n013_agent_strict_turn_through_an_injected_port_imports_the_chosen_entry_once_in_both_formats` |

**단계**

1. 엄격 도구 요청
   - 원본 파일이나 기관 프로필은 사용자가 로컬에서 고르고 로컬에서 읽는다.
   - N011은 원본의 문단 스타일 이름만, N013은 가져올 수 있는 항목의 ID와 이름만 요청 문구와 함께 보낸다.
   - 전송 동의 한 번 뒤 `model_launch::strict_turn_port`로 엄격 도구 호출 한 번을 보낸다. 도구 스키마의 `enum`이 그 목록이다.
   - 응답이 목록 밖을 가리키면 버린다.
2. 로컬 포착과 확인
   - 응답이 오면 탭, 리비전, 업무 범위(`NextStyleScope`), 기관 전송 정책 스냅샷을 다시 대조한다.
   - 검토 모듈(`agent_review/style_import.rs`, `agent_review/gallery_import.rs`)은 같은 형식의 임시 사본에서 가져오고, 저장하고, 다시 연다.
     - N013에서 라이브 문서가 파일에 묶여 있으면 사본도 같은 형식 파일에 묶어 같은 경로로 가져온다. 저장한 적 없는 문서는 두 형식 검증 경로를 쓴다.
   - 표준 검토 대기열에 구조 단위로 올린다: 새 스타일마다 `StructureKind::Style` 삽입 단위 하나.
3. 승인 시 재확인
   - 적용할 때 탭과 업무 범위를 다시 받아 대조한다.
   - 검토 때 고정한 리비전, 문단·글자 스타일 목록, 원본 파일 지문(N011) 또는 프로필·업무 식별(N013)을 다시 확인한다.
   - N013은 저장한 문서에 변경이 없는지와 캐럿이 일반 본문 문단에 있는지도 다시 본다.
4. 단일 적용
   - 라이브 문서를 한 번 편집해 실행 취소 한 단계가 된다.
   - 이전 리비전, 다른 탭·범위, 바뀐 스타일 목록, 바뀐 원본이나 프로필은 거절한다.

**공유 코드에 더한 부분**

- `PendingDocumentEdit::{StyleImport, GalleryImport}`와 그 확인·구조 단위·종류의 각 갈래.
- `ModelSession::{prepare_style_import, prepare_gallery_import}`와 적용 갈래.
- 메뉴 두 개와 디스패치.
- `AgentLoopSlot::transfer_request`, 그리고 `window_agent_loop.rs`에서 응답 차례 판정·작업 중 판정·응답 처리에 각각 갈래 하나.

**시험과 남은 일**

- 시험은 실제 계정 없이 돈다.
  - 검토 모듈 시험은 원본·대상 형식 네 조합(N011)과 두 형식 및 저장한 적 없는 문서(N013)를 다룬다.
  - 창 모듈 시험은 `StrictTurnPort`에 대본 공급자를 주입해 요청 문구와 도구 목록만 포트에 닿는지 확인한다. 응답을 해석해 한 번 적용하고 한 번 취소한다.
- N013에서 기관 프로필의 번호 선언은 이 제안으로 배정하지 않는다. 번호 배정은 기존 메뉴 1705와 1899가 맡는다.
- 메뉴 ID는 다른 세션과 겹치지 않도록 2141·2142를 골랐다.
- 실제 공급자, 정규 설치, 한글 2024 대조는 외부 확인으로 남는다.

## N011·N013 · Agent 병합 점검과 창 시험 (통합 `222229d42` 뒤)

빌드·시험은 실행하지 않았다.

**병합 뒤 점검**

- 모든 세션의 Agent 차수를 합친 통합 `222229d42`를 빨리 감기로 받았다. 내 변경을 아래 공유 지점과 대조했다. 고칠 것은 없었다.
  - 메뉴 ID: 2141·2142는 겹치지 않는다. 다른 세션은 2134 `ModelAgentRecipe`를 썼다.
  - 디스패치 갈래와 `PendingDocumentEdit::{StyleImport, GalleryImport}`, 확인 목록, 구조 단위·종류 갈래, `prepare_*`와 적용 갈래가 모두 한 번씩 있다.
  - `AgentLoopSlot::transfer_request`가 그대로 있다. 다른 세션이 더한 G089 `draft_request`와 함께, 작업 중 판정·응답 차례 판정·응답 처리에 각각 한 번씩 들어 있다. `agent_loop_busy`는 `pub(super)`가 되었고 내 호출은 그대로 맞다.
  - `agent_context.rs`·`agent_loop.rs`의 프로토콜 변경(G018 지원하지 않는 단계, N029 구조별 수신)은 Agent 루프 단계 해석에만 쓰인다. 내 두 메뉴는 그 해석을 거치지 않는 단일 엄격 도구 호출이라 영향이 없다.
  - 다른 세션이 N011·N013 Agent 경로를 따로 만든 곳은 없다.
  - 내가 부르는 함수(`confirm_scoped_model_request`, `strict_turn_port`, `agent_turn`, `confirm_staged_agent_review`, `next_style_scope`, `preflight_document` 등)의 서명도 바뀌지 않았다.

**격리 데스크톱 창 시험** (`window_agent_style_transfer_test.rs`)

| ID | 시험 | 커밋 |
|---|---|---|
| N011 | `n011_agent_window_style_import_declines_once_applies_once_and_undoes_in_both_formats` | `1086d82eb` |
| N013 | `n013_agent_window_gallery_import_declines_once_applies_once_and_undoes_in_both_formats` | `c5390405e` |

- 두 시험 모두 HWP와 HWPX에서 같은 순서로 확인한다.
  1. 메뉴를 보내고, 로컬 선택에 답한다. N011은 원본 경로 창, N013은 프로필 선택 후크다.
  2. 전송 동의 한 번에 답한다(`with_review_driver`).
  3. 엄격 호출 한 번이 로컬 목록만 싣고, 문서 본문과 파일 이름은 싣지 않는지 확인한다.
  4. 합성 Responses 루프백으로 응답한다.
  5. 표준 검토 "AI 본문 변경 확인"의 전후 내용을 읽는다.
  6. 한 번 거절해 문서가 그대로인지 보고, 한 번 승인한다. 적용 메시지를 두 번 보내도 한 번만 적용된다.
  7. 저장·재열기 뒤 스타일을 확인하고, 실행 취소 한 번으로 되돌린다.
- N013은 창 프로필에 활성 업무를 두고, 거절과 승인에 서로 다른 항목을 써서 고른 항목만 가져오는지도 본다. 이를 위해 검토 시험의 프로필 작성 부분을 `write_gallery_profile`로 나눴다.
- 데스크톱 클로저는 아무것도 캡처하지 않는다. 창에는 공유 응답 없는 대화상자 감시(`ModalWatchdog`)를 건다.
- 기존 승인 대화상자 구동기(`drive_bookmark_dialog`, `REVIEW_ACTION`)를 쓰도록 `window_agent_bookmark_test.rs`의 `model-loopback-tests` 아래에 모듈 한 줄로 붙였다.

## 교차 검토 · nr11-style-defs의 오늘 시험(통합 `0d1c87e2d` 뒤)

통합 `0d1c87e2d`를 빨리 감기로 받은 뒤, `claude/nr11-style-defs-fe15e9`가 12-01 20:00 이후 더하거나 고친 시험 13건을 현재 제품 코드와 픽스처에 대고 읽었다. 빌드·실행 없이 읽기만 했다. 다음을 대조했다.

- 메서드 이름과 서명
- 오류 변형
- 픽스처가 주장하는 상태와 배치
- 다른 문서끼리의 `DocumentVersion` 비교
- Win32 클로저의 캡처
- 감시 타이머와 기능 게이트

| 묶음 | 시험 | 판정 |
|---|---|---|
| 확인 시험 | `a029_body_font_and_character_formats_…`, `a030_body_paragraph_formats_…`, `a039_existing_paragraph_style_applies_…`, `g021_paragraph_measure_steps_…`, `g021_each_chord_moves_one_measure_by_one_point` | 이상 없음 |
| Agent 시험 | `a016_agent_clears_background_and_border_over_an_injected_strict_port`, `a017_agent_tab_lists_and_clearing_over_an_injected_strict_port`, `n012_agent_definition_change_over_an_injected_strict_turn_port`, `n012_agent_definition_edit_…`(범위 거절 추가분과 바뀐 서명의 모든 호출처) | 이상 없음 |
| 창 시험 | `a016_agent_window_…`, `a017_agent_window_…`, `n012_agent_window_…` | 이상 없음 |
| 창 시험 | `g120_format_modal_checks_bound_source_and_scope`(복원 가드, n023·G113의 가드 교체 포함) | 감시 타이머 누락 → 고침 |

**고친 것**

- `848ecea27`: G120에 공용 `ModalWatchdog`를 걸었다.
  - G120은 격리 데스크톱에서 단일 행 대화상자와 글꼴 팝업을 구동한다.
  - 감시 타이머가 없어서, 답하지 않은 대화상자가 생기면 실행 전체가 멈출 수 있었다.

**제품 버그 의심**

- 없다.

**첫 실행에서 볼 위험**(제품 판단은 실행 결과로)

- A016 테두리 지우기 단계의 거절 가능성
  - 테두리를 지운 결과 채움이 이웃 문단의 기본 테두리 채움과 같아질 수 있다.
  - 그때 대상 문단 모양에 `CONNECT_BORDER`(attr1 비트 28)가 켜져 있으면, `apply_paragraph_border_fill`의 의도된 공유 테두리 보호(`paragraph_alignment.rs:179-199`)가 `UnsupportedContent`로 거절한다.
  - 그러면 `a016_agent_clears_…`의 테두리 단계에서 `ReviewApplication::Changed` 단언이 실패한다. 빈 서식의 문단 모양 비트에 달렸고, 읽기만으로는 정하지 못했다.
  - 창 시험은 이웃 배경색을 따로 주므로 이 경로에 덜 노출된다.
- G021: 저장된 음수 왼쪽 여백(`-200`)을 엔진이 받아들이는지는 다른 시험이 다룬 적이 없다. 래퍼와 rhwp 파싱에 제한이 없어 받아들일 것으로 본다.
- A029: HWP로 다시 연 문서에서 취소선 다음 글자색 편집이 `simple_strike`의 `Some`에 기대는 순서다. 취소선 편집이 스스로 같은 확인을 통과해야 성공하므로 성립할 것으로 본다.

## 교차 검토 2 · nr12-nested의 12-02 커밋(통합 `8d35ffcbf` 뒤)

통합 `8d35ffcbf`를 빨리 감기로 받은 뒤, nr12-nested가 12-02 00:00 이후 통합에 올린 커밋을 병합된 코드와 대조해 읽었다. 빌드·실행 없이 읽기만 했다.

**대상**

- 제품 연결 커밋 4개: `a36bcf753` N005, `d65a629ed` N006, `a74b82295` G132, `d8f592ddf` 나누기 메뉴 1980 이동.
- 시험 12개.
  - `n005_agent_test.rs` 5개
  - `preview/nested_cell_agent_test.rs` 2개(N006)
  - `preview/nested_span_agent_test.rs` 2개(G132)
  - 창 시험 3개: `n005_agent_window_…`, `n006_agent_window_…`, `g132_agent_window_…`

이 묶음은 nr18-selection이 `0d1c87e2d`에서 한 번 읽었다. 이번에는 그때 없던 다음 항목을 더 봤다.

- 되돌리기 뒤의 판: `restore`가 판을 하나 올린다(`editing.rs` 2533행).
- `set_notice`·모달을 지나는 빌림
- 다른 대화상자를 여는 키
- 메뉴 ID

**판정**

- 단위 시험 9개: 이상 없음.
  - 되돌리기 뒤에는 판이 아니라 인코딩 바이트를 비교한다. N005는 판이 달라졌음을 직접 단언한다.
  - 낡은 두 번째 승인은 판 불일치를 `ChangedContext`로 받는다. 이는 `check_agent_nested_cell_text`가 판을 범위·형식과 함께 먼저 비교하는 것과 맞다.
- 창 시험 N005·N006: 이상 없음.
  - 감시 타이머가 있다. 데스크톱 클로저는 캡처하지 않는다.
  - 메뉴 1967·1968·1969·1980은 정의·메뉴 표·ID 시험 목록·디스패치에 각각 한 번씩 있고 겹치지 않는다.
  - 제품 쪽 빌림은 대화상자와 `set_notice` 전에 모두 끝난다.
  - 보내는 키는 G132의 F5(셀 블록)와 오른쪽 화살표뿐이고, 다른 대화상자를 열지 않는다.
- 창 시험 G132: 실패 → 고침.

**고친 것**

- `2abc75240`: G132 창 시험이 형식마다 승인한 병합과 승인한 나누기를 같은 `g132-applied.{ext}`에 저장했다.
  - `Preview::save_new_file`은 빈 대상에만 쓴다(`file_storage.rs` `new_target` → `TargetExists`).
  - 그래서 두 번째 저장인 나누기가 두 형식 모두에서 `unwrap`으로 패닉했을 것이다.
  - 편집마다 `g132-merge-applied`·`g132-split-applied`로 나눴다.

**제품 결함 의심**

- 없다.

**첫 실행에서 볼 가정**

- HWP에서 되돌리기 한 번 뒤의 인코딩 바이트가 편집 전과 같은지. 기존 HWP 시험은 배치만 비교했다.
- G132 HWP 중첩 병합이 사본 증명을 통과하는지.

## N013 · 번호키 재할당·순서 이동·묶음 바로 적용의 Agent 연결 (통합 `61036948c` 뒤)

N013의 Agent 열이 PLANNED여서, 이미 있던 스타일마당 가져오기 Agent(2142)에 명령 두 개를 더했다. 둘 다 검토 사본 → 승인 1회 적용 → 되돌리기 순서이고, 원본 파일은 고치지 않는다. 빌드·시험은 실행하지 않았다. CSV·진행 문서는 바꾸지 않았다.

| 명령 | 메뉴 | 커밋 |
|---|---|---|
| 스타일마당 묶음 가져오기·바로 적용 | 2142 (기존 메뉴, 도구에 `apply` 추가) | `256b2750a` |
| 문단 스타일 순서 이동 | 2143 `ModelStyleOrder` "OpenAI 문단 스타일 순서 이동 제안…" | `e72984ab7` |
| 스타일 번호키(Ctrl+1~0) 재할당 | 2144 `ModelStyleShortcut` "OpenAI 스타일 번호키(Ctrl+1~0) 재할당 제안…" | `e72984ab7` |
| 번호키 재할당 되돌리기 | 2145 `ModelStyleShortcutUndo` "AI 스타일 번호키 재할당 되돌리기" | `e72984ab7` |

**149 "기관 스타일 항목과 묶음 가져오기·바로 적용"이 Agent에서 되는지**

- 된다(코드 기준). 실행 확인은 관리자 일괄 실행에 남는다.
  - 엄격 도구 `import_style_gallery_entry`는 이제 `entry`와 `apply`(그 항목의 문단 스타일 이름 하나 또는 null)를 둘 다 필수로 받는다. 프롬프트는 항목마다 연결 순서대로 스타일 이름을 보여 준다.
  - 연결된 묶음 항목을 고르면 묶음의 스타일과 다음 스타일 연결이 편집 한 번으로 들어온다.
  - `apply`가 있으면 캡처 때의 캐럿 문단에 그 스타일을 두 번째 편집으로 적용한다. 수동 메뉴처럼 실행 취소가 두 단계다.
  - 사본 증명도 가져오기와 적용을 같은 사본에서 둘 다 거친다. 적용할 스타일은 그 항목이 가져오는 문단 스타일이어야 한다. 다른 항목의 이름은 `OutsideScope`로 거절한다.
  - 가져오기 뒤 적용만 실패하면 가져온 정의는 남는다. 알림이 그 사실을 말하고, 그 정의는 자기 실행 취소 단계로 되돌린다.

**순서 이동**

- 보내는 것은 옮길 수 있는 문단 스타일 이름(현재 순서)과 요청 문구뿐이다.
  - 옮길 수 있는 스타일은 ID 0이 아니고, 이름이 하나뿐이며, 위나 아래에 ID가 1 차이 나는 이웃이 있는 것이다. 스타일 관리자의 `move_body_style` 조건과 같다.
- 모델은 `style`과 `direction`(up/down)만 답한다.
- 검토는 스타일·이웃·목록·탭·업무 범위를 고정한다. 같은 형식 사본에서 두 정의를 맞바꾸고 이름이 서로 바뀌었는지 확인한 뒤 저장하고 다시 연다.
- 승인하면 `move_paragraph_style` 한 번이 편집 한 번, 실행 취소 한 단계다. 그 스타일을 쓰던 문단은 바뀐 ID를 따라간다.

**번호키 재할당**

- 번호키는 문서 편집이 아니다. 창 세션과, 깨끗한 저장 문서라면 그 내용과 함께 저장한 프로필 기록에 있다. 기존 시험도 "번호 배정은 문서 편집이 아니다"를 단언한다.
- 그래서 적용과 되돌리기를 창에서 한다.
  - 창 모듈 `window_style_shortcut_agent.rs`(`window_body_style`의 자식)는 번호 대화상자와 같은 방법으로 키를 읽는다.
  - 검토를 띄우기 전에, 검토한 변경을 설치하지도 저장하지도 않는 키 사본에 적용해 결과가 검토와 같은지 본다. 이것이 검토 사본이다.
  - 승인 뒤 `apply_queued_agent_review`가 `take_confirmed_style_shortcut`으로 받아 한 번 적용한다. 이때 탭·리비전·키를 다시 대조하고, 번호 대화상자처럼 저장 기록을 비교 후 교체한다.
- 문서의 실행 취소는 번호키에 닿지 않는다. 대신 메뉴 2145가 역변경을 같은 대조로 한 번 적용한다.
  - 역변경은 검토 때의 키로 정확히 돌아간다. 다른 번호에 있던 스타일을 옮긴 경우에는 그 번호도 되돌린다.
- 보내는 것은 현재 배정, 번호를 줄 수 있는 스타일 이름, 요청 문구뿐이다. 모델은 `digit`(0–9)과 `style`(이름 또는 null)만 답한다.
- 응답이 오면 키를 다시 읽는다. 보낸 것과 다르면 제안을 버린다.

**공유 코드에 더한 부분**

- `PendingDocumentEdit::{StyleOrder, StyleShortcut}`와 확인·구조 단위·종류의 갈래.
- `ModelSession::{prepare_style_order, prepare_style_shortcut, take_confirmed_style_shortcut}`.
- 적용 갈래: `StyleShortcut`은 창에서 먼저 가져가므로 이 갈래에는 오지 않는다.
- 메뉴 세 개와 디스패치. `TransferRequest::{Order, Shortcut}`.
- 새 검토 모듈 둘(`agent_review/style_order.rs`, `agent_review/style_shortcut.rs`)은 `super::*`, `jueony_editor_native`, `crate::review_structure`, `crate::document_tabs`만 써서 `native_r10_context_boundary`에도 컴파일된다.
- `GalleryImportReview::capture`에 문단 인자가 생겼다. `ApprovedGalleryImport::apply`는 `GalleryApplied`를 돌려준다. `gallery_parameters`·`parse_gallery_call`은 스타일 목록을 받는다. g131 시험을 포함해 모든 호출부를 고쳤다.

**추가한 시험**

- 검토 모듈:
  - `n013_agent_gallery_bundle_imports_linked_styles_and_applies_one_as_a_second_undo_step_in_both_formats`
  - `n013_agent_gallery_bundle_direct_apply_into_a_never_saved_document_keeps_both_formats`
  - `n013_agent_style_order_call_parsing_refuses_unknown_or_padded_fields`
  - `n013_agent_style_order_lists_only_styles_with_a_movable_neighbor`
  - `n013_agent_style_order_is_reviewed_preflighted_applied_once_and_undone_in_both_formats`
  - `n013_agent_style_shortcut_call_parsing_refuses_other_digits_and_fields`
  - `n013_agent_style_shortcut_review_moves_a_style_between_digits_and_reverses_exactly`
  - `n013_agent_style_shortcut_changes_and_reverse_hold_in_the_key_model`
- 주입 포트:
  - `n013_agent_strict_turn_through_an_injected_port_imports_a_bundle_and_applies_one_style_in_both_formats`
  - `n013_agent_style_order_strict_reply_is_bound_to_the_movable_style_list`
  - `n013_agent_style_order_strict_turn_through_an_injected_port_moves_once_and_undoes_in_both_formats`
  - `n013_agent_style_shortcut_strict_reply_is_bound_to_the_numberable_style_list`
  - `n013_agent_style_shortcut_strict_turn_through_an_injected_port_reassigns_once_and_reverses`
- OpenAI 루프백 창 시험(`model-loopback-tests`, 감시 타이머와 캡처 없는 클로저):
  - `n013_agent_window_gallery_bundle_imports_and_applies_one_style_with_two_undo_steps_in_both_formats`
  - `n013_agent_window_style_order_declines_once_applies_once_and_undoes_in_both_formats`
  - `n013_agent_window_style_shortcut_declines_once_applies_once_and_reverses_in_both_formats`
- 기존 시험의 기대도 바꿨다. `n013_agent_call_parsing_refuses_unknown_or_padded_entries`와 `n013_agent_strict_reply_is_bound_to_the_profile_entry_list`는 이제 `apply`의 허용과 거절을 함께 본다.

**제품 결함 의심**

- 없다.
- 다만 가져오기 뒤 바로 적용만 실패한 경우는 알림으로 끝나고, 가져오기의 업무 문서 이력은 기록하지 않는다. 사본 증명을 통과한 뒤라 드문 경우다.

**첫 실행에서 볼 가정**

- `create_paragraph_style`로 만든 세 스타일을 연결하고 저장해 다시 연 뒤, 첫 스타일에서 내보낸 묶음이 세 스타일을 모두 담는지.
- 빈 문서에 사용자 스타일 두 개를 만든 HWP·HWPX에서 `move_paragraph_style`이 사본·라이브 모두 허용되는지.
- 번호키 창 시험에서 깨끗한 저장 문서의 기록이 승인과 되돌리기 뒤 다시 읽히는지(`saved_user_style_scope`의 경로 정규화 포함).
