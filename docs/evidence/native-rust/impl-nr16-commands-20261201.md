# NR-16 명령 대응표와 단축키 매트릭스 구현 (N019 · N021)

브랜치 `claude/nr16-commands-912782`, 기준 `e9481b385`. 2026-12-01 구현만 했다. 이 worktree에는 `build/`·`upstream/`·`.tools/`가 없어 `cargo` 빌드·검사·시험과 Windows GUI 시험을 실행하지 않았다. 아래 시험은 작성만 했고 합본 빌드에서 처음 실행한다.

| 커밋 | 내용 |
| --- | --- |
| `0757a330c` | N019 명령 대응표, 빠른 메뉴, 키 전용 기능의 메뉴 항목, 허브 연결 |
| `76786b312` | N021 단축키 매트릭스, 빠진 한글 단축키·연속키, 격리 Win32 시험 |

두 커밋은 함께 빌드한다. 첫 커밋의 `window.rs`가 둘째 커밋의 `window_hangul_shortcuts.rs`와 `shortcut_matrix.rs`를 부르므로 첫 커밋만으로는 컴파일되지 않는다.

## N019 · 한글 리본·빠른 메뉴·문맥 메뉴와 네이티브 명령 대응

### 사용자 동작

- **보기 › 한글 명령 대응표…** 를 열면 한글 2024 명령 182개(`docs/hangul-2024-feature-audit.csv`의 B001~B182)마다 네이티브 메뉴·키 경로, 실행 조건과 대응 범위(대응 54 · 부분 39 · 키 전용 4 · 없음 85)를 읽기 전용 창에서 본다. 부분과 없음에는 빠진 범위나 이유가 붙는다.
- 본문에서 **오른쪽 단추·Shift+F10·메뉴 키**를 누르면 본문 빠른 메뉴(잘라내기·복사·붙여넣기·골라 붙이기·지우기·전체 선택, 굵게·기울임·밑줄·글자/문단 스타일, 정렬·문단 번호·글머리표·탭, 모양 복사·적용, 표·문자표·날짜·각주·미주·책갈피 넣기, 찾기·바꾸기, AI 수정 제안)가 열린다.
- 병합 셀·중첩 셀·여러 칸 셀 블록·보호된 셀처럼 기존 한 칸 크기 메뉴가 받지 않는 표 셀에서는 표 셀 빠른 메뉴(크기·여백, 행·열 넣기·삭제, 병합 시작·병합·나누기, 표 계산·저장 수식, 표 나누기·붙이기·제목행, F5 셀 블록)가 열린다. F5 셀 블록에서는 셀 블록 빠른 메뉴(현재 셀 편집, 높이·너비 같게, 정수·날짜·수식 채우기, 행·열 삭제, 블록 끝내기)가 열린다. 여러 구역 읽기 선택에서는 복사·전체 선택·찾기만 있는 메뉴가 열린다.
- 빠른 메뉴 항목의 켜짐·꺼짐은 편집 메뉴의 기존 판정(`refresh_edit_popup`)과 대응표의 실행 조건(`Activation::holds`)을 함께 쓴다. 입력 조합 중, 대화상자 중, 업무 보호 문서, 읽기 선택에서는 바꾸는 항목이 꺼진다. 메뉴를 연 뒤 탭·문서 개정·문맥이 바뀌면 고른 명령을 실행하지 않고 알린다.
- 키로만 실행하던 기능을 메뉴에서도 실행한다: 편집 › 골라 붙이기(Ctrl+Alt+V)·지우기(Ctrl+E)·블록 확대(F3)·셀 블록(F5)·다음 찾기(Ctrl+L)·위/아래 첨자·글자 크게/작게, 보기 › 화면 확대/축소·다음/이전 문서 탭·단축키 일람·한글 명령 대응표. 편집 메뉴를 열 때 같은 조건으로 켜고 끈다.

### 바꾼 파일

- 새 파일: `apps/editor-native/src/hangul_command_map.rs`(대응표 데이터·실행 조건·창 문구), `apps/editor-native/src/window_quick_menu.rs`(빠른 메뉴, 새 메뉴 항목의 실행과 활성 판정, 캐럿 기준점).
- `document_menu.rs`: `MenuCommand` 2160~2174 추가(편집·보기 메뉴 항목 15줄). 1960~1979는 다른 세션이 써서 피했다.
- `window.rs`: 모듈 선언 2개, `WM_CONTEXTMENU` 가드 끝의 `quick_context_menu`, 메뉴 분기 끝 한 갈래, `independent_section_selection_menu`에 보기 명령 6개, `prepare_edit_menu` 끝 한 줄, `dispatch_message` 맨 앞 라우터 호출(N021), 접두 취소 블록 한 줄(N021).
- `main.rs`: `mod hangul_command_map;`, `mod shortcut_matrix;`. `window_paste_choice.rs`: `open_paste_choice`를 `pub(super)`로.

### 작성한 시험 (합본 빌드에서 실행할 표적)

일반 단위 시험:

- `hangul_command_map::tests::n019_every_hangul_audit_row_is_listed_once_in_order`
- `hangul_command_map::tests::n019_mapped_rows_name_installed_menu_commands_and_a_keyboard_route`
- `hangul_command_map::tests::n019_activation_follows_the_same_document_state`
- `hangul_command_map::tests::n019_new_menu_ids_stay_in_the_reserved_range_and_are_installed`
- `hangul_command_map::tests::n019_command_lookup_and_text_cover_every_row`
- `window::window_quick_menu::item_tests::n019_quick_menus_list_installed_commands_once_per_context`
- `window::window_quick_menu::item_tests::n019_read_only_quick_menu_only_offers_commands_the_dispatcher_accepts`
- 기존 `document_menu::tests::win32_menu_ids_match_only_genuine_menu_commands`, `window::section_selection_keeps_independent_menu_commands_available`(메뉴 수가 늘어 다시 확인)

격리 Win32(`--features native-isolated-desktop-tests -- --ignored`):

- `window::window_hangul_shortcuts::tests::n019_quick_menu_and_edit_menu_follow_body_cell_and_block_state_in_both_formats` — HWP·HWPX의 본문·표 셀·셀 블록에서 빠른 메뉴 항목 상태, 고른 명령의 한 번 실행·저장 재열기, 편집 메뉴 새 항목 상태, 원본 바이트 보존.

```powershell
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native n019_
```

```powershell
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native n019_quick_menu_and_edit_menu -- --ignored
```

시험 빌드(`cfg(test)`)에서는 빠른 메뉴와 고르기 메뉴가 `TrackPopupMenu` 대신 시험이 미리 고른 항목을 쓰고, 고르지 않았으면 메뉴를 띄우지 않는다. 기존 시험이 `WM_CONTEXTMENU`를 보내도 모달로 멈추지 않는다. 실제 팝업 표시는 GUI 검수에서 확인해야 한다.

### 못 끝낸 것

- **외부 환경 필요**: 한글 2024 실물과 같은 문서 상태로 메뉴·리본·빠른 메뉴의 활성 여부를 대조하는 일. 이 PC에는 한글 2024가 없다(nr25-26-release 세션 확인). 대응표의 한글 키·메뉴 열은 저장소 비교 자료(`hangul-2024-feature-audit.csv`, `16-hangul-shortcuts-plan.md`, 한컴 도움말 링크)에서 옮겼다.
- 일반 표 셀 한 칸과 한 칸 셀 블록의 오른쪽 단추·Shift+F10은 기존 단일 항목 "표·셀 크기…" 메뉴가 먼저 받는다. 그 메뉴의 정규 검증(B202·B225)과 시험(`native_table_cell_size_modal_guards_target_and_preserves_units_in_both_formats`)이 단일 항목과 그 알림 문구를 전제로 해서 바꾸지 않았다. 전체 셀 빠른 메뉴로 합치려면 그 시험의 팝업 구동과 알림을 함께 고쳐야 한다(후속).
- 오른쪽 단추는 캐럿을 옮기지 않고 현재 캐럿·선택에 대해 메뉴를 연다.
- 리본·도구 상자(B054·B055·B056)는 만들지 않았다. 대응표에 메뉴 줄과 빠른 메뉴로 대신한다고 적었다.
- 대응표의 "없음" 85개는 네이티브 기능 자체가 없다(맞춤법, 변경 추적, 도형 넣기 등). 이 작업 범위에서 연결만으로 해결할 수 있는 것은 모두 연결했다.

## N021 · 본문/표/특수 영역 단축키 매트릭스

### 사용자 동작

- **보기 › 단축키 일람…** 에서 단축키 79줄의 영역별 동작(본문 / 표 셀 / 셀 블록 / 개체 선택 / 글상자 캐럿 / 읽기 선택 / 머리말·각주 창)을 실행·거절·입력·입력란으로 본다. 한글과 다른 키와 Jueony 전용 키를 표시한다.
- 새로 받는 한글 단축키(모두 기존 메뉴 명령으로 이어져 같은 대상·보호·조합·Undo 검사를 탄다):
  - Ctrl+F4 문서 탭 닫기, Ctrl+E 지우기, Ctrl+J 쪽 나누기, Ctrl+F10 문자표, Alt+X 창 닫기, Alt+Shift+Enter 구역 나누기.
  - Ctrl+Shift+L 왼쪽 · Ctrl+Shift+C 가운데 · Ctrl+Shift+T 배분 정렬. (Ctrl+Shift+R·M은 기존 AI 단축키라 그대로 둔다.)
  - Alt+C 모양 복사: 선택이 없으면 현재 모양을 복사하고, 편집 가능한 선택이 있으면 적용 확인을 연다.
  - Alt+Insert 행·열 추가, Alt+Delete 행·열 삭제: 캐럿 옆에 위/아래 행·왼쪽/오른쪽 열(삭제는 행/열)을 고르는 메뉴를 연다.
  - 셀 블록의 M 병합(한 단계 중첩 표의 같은 행 블록), 캐럿 없이 선택한 병합 셀의 S 나누기. 글자를 받는 셀 캐럿과 본문에서는 M·S가 글자다.
  - 연속키 Ctrl+K,N 문단 번호 설정, Ctrl+K,B 책갈피 추가, Ctrl+N,S 쪽 감추기, Ctrl+N,H 머리말·꼬리말(편집·만들기 고르기 메뉴), Ctrl+G,P 쪽 맞춤, Ctrl+G,W 폭 맞춤.
- 연속키는 0.5초 안의 둘째 키를 받고 키를 뗄 때 한 번 실행한다. 둘째 키의 자동 반복은 글자로 넘기지 않는다. Windows 메시지 시각으로 간격을 재며 32비트 시각 넘김도 처리한다. 다른 키, Alt 조합, 포커스 이동·메뉴 진입·마우스 단추, 탭·문서 개정 변경, 입력 조합 중에는 대기를 버리고 원래 입력으로 돌려보낸다. 기존 Ctrl+N,E·I·M·N·P·T, Ctrl+K,D, Ctrl+Q,F·A·L은 원래 처리기가 그대로 받는다.
- 읽기 선택에서는 선택과 무관한 명령(탭 닫기·창 닫기·새 탭)만 새 키로 받고, 나머지는 기존 읽기 선택 처리(Ctrl+Shift+C는 복사)를 따른다. AltGr 입력은 가로채지 않는다.

### 바꾼 파일

- 새 파일: `apps/editor-native/src/shortcut_matrix.rs`(매트릭스 데이터·창 문구), `apps/editor-native/src/window_hangul_shortcuts.rs`(단축키·연속키 라우터, 행·열·머리말 고르기 메뉴), `apps/editor-native/src/window_hangul_shortcuts_test.rs`(격리 Win32 시험).
- 허브 줄은 N019 절의 `window.rs` 목록과 같다.

### 작성한 시험

일반 단위 시험:

- `shortcut_matrix::tests::n021_matrix_rows_are_unique_and_name_installed_commands`
- `shortcut_matrix::tests::n021_special_areas_never_run_document_structure_shortcuts`
- `shortcut_matrix::tests::n021_cell_block_letters_stay_text_outside_the_block`
- `shortcut_matrix::tests::n021_text_lists_every_row_and_area`
- `window::window_hangul_shortcuts::key_tests::n021_hangul_alias_keys_resolve_only_with_exact_modifiers`
- `window::window_hangul_shortcuts::key_tests::n021_chord_second_keys_leave_existing_prefix_keys_alone`
- `window::window_hangul_shortcuts::key_tests::n021_chord_expires_by_message_time_across_the_tick_wrap`

격리 Win32:

- `window::window_hangul_shortcuts::tests::n021_hangul_keys_reach_existing_commands_once_in_both_formats` — HWP·HWPX에서 Ctrl+Shift+C/L 정렬의 저장 재열기, 자동 반복 한 번, Ctrl+E와 Undo, Ctrl+J, Ctrl+G,W/P와 시각 넘김·만료, Ctrl+K,D 비간섭, 합성 IME 조합 중 연속키 거절, WM_CHAR 미생성.
- `window::window_hangul_shortcuts::tests::n021_table_strip_keys_open_the_choice_menu_and_insert_once_in_both_formats` — Alt+Insert·Alt+Delete의 취소·한 번 적용·자동 반복·두 번 Undo.

```powershell
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native n021_
```

```powershell
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native n021_ -- --ignored
```

새 라우터가 `dispatch_message` 맨 앞에 들어가므로 다음 기존 격리 시험도 같이 돌린다: `window_page_number_position::prefix_tests`(Ctrl+N 연속키), `window_calendar_stamp`의 Ctrl+K,D, `window_tabs_test`의 Ctrl+N 즉시 새 문서와 Ctrl+Tab, `window_paste_choice_test`, `window_body_size_test`, `window_word_delete_test`, `window_cell_find_test`, `window_table_caption_test`·`window_table_cell_size`의 문맥 메뉴 시험.

### 못 끝낸 것

- **실제 Windows 키보드·고DPI·화면 낭독기와 한글 동작 비교**(완료 기준): 합본 빌드 실행과 활성 데스크톱이 필요하다. 한글 2024 대조는 **외부 환경 필요**.
- Ctrl+N,S·Ctrl+N,H는 Ctrl+N을 0.5초 기다리는 문맥(쪽 번호 위치를 지원하는 본문)에서만 동작한다. 그 밖에서 Ctrl+N은 사용자가 정한 대로 새 문서를 바로 연다([Ctrl+N 결정](nr-16-n021-ctrl-n-prefix-decision.md#사용자가-선택한-연속키-우선과-150차-검수)). 같은 이유로 표 셀의 Ctrl+N,A·Z·F·K·C 연속키는 넣지 않았고 메뉴·빠른 메뉴로 실행한다.
- 최상위 표 셀 블록의 M 병합: 기존 병합은 병합 시작 셀 지정과 셀 캐럿을 쓰고 블록 병합 API가 없어 넣지 않았다. S는 셀 블록 나누기 대신 선택한 병합 셀 풀기만 받는다.
- 엔진·미리보기 기능이 없어 넣지 않은 키: 셀 블록 F7·F8(칸·줄 전체 블록, F7은 용지 설정), Shift+Tab 빠른 내어쓰기, Alt+Shift+C 보통 모양, Ctrl+Shift+Enter 단 나누기, Ctrl+Alt+Enter 다단 설정 나누기, Ctrl+=/Ctrl+Shift+= 커서 위치 이력, Shift+F10 외 개체 이동 키. 매트릭스와 대응표에 이유를 적었다.
- **동작 변경**: Ctrl+Shift+C는 이전에 Ctrl+C처럼 복사했으나 이제 한글처럼 가운데 정렬이다(읽기 선택에서는 복사 유지). Alt 조합(Alt+X·Alt+C 등)을 먹은 뒤 Alt를 뗄 때 메뉴 줄이 켜지는지는 기존 Alt+O·Alt+S와 같은 방식이라 실제 입력에서 함께 확인해야 한다.

## 통합 때 충돌할 수 있는 공유 파일

`apps/editor-native/src/window.rs`(위 7곳), `document_menu.rs`(enum 15줄과 편집·보기 메뉴 15줄, ID 2160~2174), `main.rs`(2줄), `window_paste_choice.rs`(1줄), `.dosa/document_menu.md`(끝 절). 다른 세션 노트 기준으로 nr23-forms(1960), nr12-nested(1961~1969), nr18-state(1970~1979), nr11-gallery(1705~1709)와 ID가 겹치지 않는다.

## 2차

통합 담당의 2차 지시에 따라 1차 노트의 남은 항목 중 코드로 할 수 있는 것을 이어서 구현했다. 항목마다 `claude/native-integration-20261201`을 먼저 합쳤다. 빌드·시험은 여전히 실행하지 않았다.

| 커밋 | 내용 |
| --- | --- |
| `0f938cb5a` | N021: 최상위 셀 블록 M·S, F7·F8, Shift+Tab, Alt+Shift+C, Ctrl+Shift+Enter, Ctrl+=·Ctrl+Shift+= |
| `e6e33a290` | 통합 병합. R12가 `menu_command`를 `window_menu_dispatch.rs`로 옮겨 그쪽에 메뉴 갈래를 다시 넣었다 |
| `63e6c8a15` | N021: 선택한 글자처럼 놓인 PNG의 Shift+화살표 크기 조절 |
| `bbdb5257d` | N019: 기본·서식 도구 상자와 도구 상자 사용자 설정 |
| `7815e41a2` | N019: 대응표 '없음' 7개를 기존 기능에 연결 |

메뉴 ID는 2175~2184를 더 썼다(공유 노트에 2160~2199를 이 세션 대역으로 적었다).

### N021 2차 · 빠진 키

사용자 동작:

- **최상위 표 셀 블록**: F5 블록에서 **M**은 블록 범위를 병합하고, 한 칸 블록의 **S**는 병합 셀을 나눈다. 기존에는 병합 시작 셀 지정과 셀 캐럿이 필요했다. 병합·나누기 뒤에는 결과 셀이 한 칸 블록으로 남는다. **F7**은 블록의 칸 전체, **F8**은 줄 전체를 잡는다(표시 중인 쪽의 셀 영역 기준). 셀 블록 밖의 F7은 그대로 용지 설정이다. 셀 블록 빠른 메뉴와 편집 메뉴에도 칸·줄 전체 블록이 있다.
- **Shift+Tab 빠른 내어쓰기**: 본문 문단 첫 줄의 캐럿 위치를 기준으로 둘째 줄부터 그 위치에 맞춘다. 첫 줄 시작은 그대로 두고 왼쪽 여백과 내어쓰기 값을 한 번의 편집으로 바꾼다. 표 셀의 Shift+Tab은 이전 셀 이동 그대로다.
- **Alt+Shift+C 보통 모양**: 한 문단 선택의 진하게·기울임·밑줄·취소선·위아래 첨자를 한 번의 편집으로 끈다. 글꼴·크기·색은 그대로다. 래퍼의 기존 원자 서식 편집과 결과 확인을 쓴다.
- **Ctrl+Shift+Enter 단 나누기**: 다단 구역에서 캐럿 뒤를 다음 단으로 보낸다. 래퍼에 쪽 나누기와 같은 예상 구역 모델 비교·원자 되돌리기를 둔 `insert_column_break`를 새로 만들었다(엔진 원본의 `insert_column_break_native` 사용). 한 단 구역에서는 알림만 하고 바꾸지 않는다.
- **Ctrl+= / Ctrl+Shift+= 이전·다음 커서 위치**: 두 문단 이상 떨어지거나 구역을 넘은 본문 캐럿 이동(찾기, 클릭, 책갈피·쪽 이동 등)을 창·문서별로 32개까지 기록하고 앞뒤로 오간다. 사라진 위치는 건너뛴다.
- **Shift+화살표 개체 크기**: 글자처럼 놓인 PNG를 골랐을 때 Shift+←→는 너비, Shift+↑↓는 높이를 1mm씩 바꾼다. 기존 그림 크기 편집(원본 확인·한 번 Undo)을 쓴다. 그림을 고르지 않았으면 기존 선택 확장이다.
- 편집 메뉴에 칸 전체 블록·줄 전체 블록·빠른 내어쓰기·보통 모양·단 나누기·이전/다음 커서 위치 항목을 더했다. 같은 판정으로 켜고 끈다.

바꾼 파일: 새 파일 `apps/editor-native/src/preview/cell_block_span.rs`, `preview/hangul_editing.rs`, `engine/rhwp-wrap/src/rhwp/column_break.rs`, `rhwp/plain_character_shape.rs`. 줄 추가: `preview.rs`(모듈 2줄, `can_edit_table_span`·`edit_table_span`에 블록 갈래 각 3줄), `engine/rhwp-wrap/src/lib.rs`·`rhwp.rs`, 앱 파사드 `contracts.rs`(기본 구현이 있는 메서드 3개)·`adapters/rhwp_wrap.rs`·`domain/services/editing.rs`·`host.rs`·`jueony.rs`, `document_menu.rs`, `window_menu_dispatch.rs`(메뉴 갈래), 내 파일 `window_hangul_shortcuts.rs`·`window_quick_menu.rs`·`hangul_command_map.rs`·`shortcut_matrix.rs`.

작성한 시험:

- 래퍼 단위: `rhwp::column_break::tests::n021_column_break_starts_the_rest_in_the_next_column_and_reopens`, `rhwp::column_break::tests::n021_plain_shape_clears_attributes_in_one_edit_and_keeps_neighbors` (`--manifest-path engine/rhwp-wrap/Cargo.toml n021_`)
- 앱 단위: `window::window_hangul_shortcuts::key_tests::n021_caret_history_records_only_jumps_and_walks_both_directions`, 기존 `n021_hangul_alias_keys_resolve_only_with_exact_modifiers`(새 키 포함), `preview::hangul_editing::tests::n021_hanging_indent_units_follow_paragraph_distance_scale`
- 격리 Win32: `window::window_hangul_shortcuts::tests::n021_second_round_body_keys_in_both_formats`, `…::n021_top_level_cell_block_lines_merge_and_split_in_both_formats`, `…::n021_shift_arrows_resize_the_selected_inline_png_once_per_press_in_both_formats`

```powershell
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path engine/rhwp-wrap/Cargo.toml n021_
```

못 끝낸 것:

- **Ctrl+Alt+Enter 다단 설정 나누기**: 엔진에 문단 중간에 새 단 정의를 넣는 원본 API가 없다. `engine/patches/`에 새 패치를 만들려면 패치를 적용할 엔진 원본(`upstream/`, gitignore)이 필요한데 이 worktree에 없어 문맥을 만들 수 없다. **외부 환경(엔진 원본 작업트리) 필요**.
- **떠 있는 개체 이동(화살표)·개체 순서(Shift+PageUp/Down)·글 앞뒤 배치(Shift+Home/End)**: 래퍼와 원본에 개체 위치·순서·배치를 바꾸는 API가 없어 같은 이유로 남겼다. 글자처럼 놓인 PNG의 크기 키만 구현했다.
- 단 나누기의 HWP 나누기 비트(`0x08`)는 문서 규격에서 가져왔고 엔진 원본으로 확인하지 못했다. 다르면 래퍼 확인 단계가 편집을 되돌리고 알림만 남는다. 합본의 래퍼 시험이 첫 확인이다.
- **동작 변경(사용자 확인 권장)**: 본문의 Ctrl+=는 이제 화면 확대가 아니라 이전 커서 위치다(Ctrl+N 연속키와 같은 한글 우선 방침). 화면 확대는 Ctrl+숫자판 +, 보기 메뉴로 남고, 읽기 선택에서는 Ctrl+=가 그대로 확대다.
- 빠른 내어쓰기는 첫 줄 캐럿에서만 받는다. 칸·줄 전체 블록은 최상위 표와 표시 중인 쪽 범위다.

### N019 2차 · 도구 상자와 대응표 연결

사용자 동작:

- **보기 › 기본 도구 상자 / 서식 도구 상자**: 편집 창이 소유한 떠 있는 도구 상자를 연다(다시 누르거나 닫기 단추로 숨긴다, 메뉴에 확인 표시). 기본: 새 문서·열기·저장·미리 보기·인쇄·되돌리기·다시 실행·오려 두기·복사·붙이기·찾기·바꾸기·표·그림·수식·문자표·쪽 나누기. 서식: 문단/글자 스타일·진하게·기울임·밑줄·위/아래 첨자·보통 모양·크게·작게·정렬 4종·문단 번호·글머리표·내어쓰기.
- 도구 상자는 활성화하지 않는 창의 표준 도구 모음이라 단추를 눌러도 문서 포커스와 캐럿이 그대로다. 단추는 메뉴 줄과 같은 `WM_COMMAND`를 편집 창에 보내므로 대상·보호·조합·대화상자 검사가 같다. 단추 켜짐은 0.4초마다 빠른 메뉴와 같은 판정으로 새로 고친다.
- **보기 › 도구 상자 사용자 설정…**: 두 도구 상자의 단추 목록에서 하나를 골라 보이기를 켜고 끈다. 프로필의 `toolbar-layout.txt`(숨긴 명령 ID 한 줄씩)에 저장하고 열린 도구 상자를 다시 만든다. 저장에 실패하면 이번 실행에만 적용한다고 알린다.
- 처음에는 도구 상자를 숨겨 두어 기존 문서 영역 좌표·배치와 기존 시험이 바뀌지 않는다.
- 대응표: B054·B055·B056을 도구 상자에, B003·B004(기관 양식 업무 템플릿·AI 새 문서 초안), B059(책갈피 이동), B066(스캔 PDF OCR), B133(저장 이력·본문 비교), B141(기관 양식 항목 채우기), B150(도구 상자·스타일 번호)을 기존 기능에 연결했다. 이제 대응 55 · 부분 55 · 키 전용 4 · 없음 68이다. 다른 세션이 만든 기능은 대응표에 연결만 했다.

바꾼 파일: 새 파일 `apps/editor-native/src/window_toolbar.rs`. 줄 추가: `window.rs`(모듈 선언 2줄, `independent_section_selection_menu`에 1줄), `window_menu_dispatch.rs`(메뉴 갈래), `document_menu.rs`(enum 3줄·보기 메뉴 3줄), `window_quick_menu.rs`(`command_states`, 메뉴 연결), `hangul_command_map.rs`.

작성한 시험:

- 앱 단위: `window::window_toolbar::tests::n019_toolbar_buttons_are_installed_menu_commands_once_per_toolbar`, `…::n019_toolbar_layout_round_trips_and_ignores_unknown_lines`, 갱신한 `hangul_command_map::tests::n019_new_menu_ids_stay_in_the_reserved_range_and_are_installed`(2160~2184)
- 격리 Win32: `window::window_toolbar::desktop_tests::n019_toolbars_toggle_without_focus_forward_menu_commands_and_keep_customization` — 두 도구 상자 열기·확인 표시·포커스 유지·단추 수, 단추의 `WM_COMMAND` 전달, 닫기와 다시 열기, 사용자 설정 저장·재읽기·숨긴 단추 제외

못 끝낸 것:

- 리본·아이콘 단추와 Ctrl+F1, 도구 상자 단추 순서 바꾸기·새 도구 상자 만들기는 없다(대응표에 부분으로 적음). 서식 도구 상자에 글꼴 이름·크기 입력 상자는 없다.
- 실제 Windows에서 도구 상자를 눌렀을 때 활성화·포커스가 그대로인지, 고DPI 배치와 화면 낭독기 이름은 합본 GUI 검수가 필요하다. 한글 2024 대조는 **외부 환경 필요**.

### 2차 공유 파일

1차 목록에 더해 `preview.rs`(모듈 2줄·블록 갈래), `contracts.rs`·`adapters/rhwp_wrap.rs`·`domain/services/editing.rs`·`host.rs`·`jueony.rs`(단 나누기·보통 모양 메서드), `engine/rhwp-wrap/src/lib.rs`·`rhwp.rs`(모듈 2줄·공개 메서드 3개), `window_menu_dispatch.rs`(메뉴 갈래). ID 2175~2184.

## 3차

통합 담당이 준비한 엔진 원본(`…/integration/build/rhwp-wrap/pinned-rhwp`, 읽기만 함)으로 2차에 남긴 엔진 의존 항목을 진행했다. 원본은 고치지 않았다. 고칠 파일은 worktree 밖 스크래치 복사본(LF)에서 고친 뒤 `a/src/…`·`b/src/…` 경로의 unified diff로 새 패치를 만들었다. 두 패치 모두 원본과 같은 기준 파일에 `git apply --check --whitespace=error-all`로 적용됨을 확인했고, CR과 줄 끝 공백이 없다. 파일 이름 접두는 통합 담당 지시대로 z 230개다. 접두 뒤를 길게 쓰면 파일 이름이 255자를 넘어 만들 수 없어 짧은 접미 `-nr16-mcol.patch`·`-nr16-zord.patch`를 썼다(246자). 빌드와 시험은 돌리지 않았다(이 PC의 SSD 문제로 금지).

커밋: `ae5b92452`(다단 설정 나누기) · `ad13252bc`(떠 있는 그림 키). 각 항목 전에 통합 브랜치를 합쳤다(`526571128` 등).

### 1. Ctrl+Alt+Enter 다단 설정 나누기

사용자 동작: 본문 캐럿에서 Ctrl+Alt+Enter(또는 편집 › 다단 설정 나누기…)를 누르면 새 단 영역의 단 수와 간격(HWPUNIT)을 묻는다. 지금 영역이 다단이면 `1, 0`을, 한 단이면 `2, 1200`(또는 지금 간격)을 먼저 제안한다. 확인하면 캐럿에서 문단을 나누고, 뒤 문단부터 같은 너비의 새 단 영역이 시작된다. 묻는 동안 캐럿·문서·탭이 바뀌었으면 나누지 않고 알린다. 표 셀·셀 블록·개체 선택·읽기 선택·보호 문서·한글 조합 중에는 받지 않는다. 되돌리기 한 단계다.

- 엔진 패치 `z…(230개)-nr16-mcol.patch`: 새 파일 `src/document_core/commands/multi_column_break.rs`와 `commands/mod.rs`의 모듈 1줄. `DocumentCore::insert_multi_column_break_native(section, para, char_offset, column_count, spacing)`은 구역 나누기와 같은 검사를 먼저 한다(글자 위치 범위, `char_offsets` 완전성, 필드·범위 태그와 구역/단 정의·머리말/꼬리말 밖의 컨트롤 거절). 그다음 `split_at`으로 나누고(탭 확장 정보도 나눔) 뒤 문단 머리에 단 정의 컨트롤과 8유닛 스트림 자리를 넣는다. 새 정의는 캐럿 문단을 다스리던 정의(`find_column_def_for_paragraph`)를 복사해 단 수·같은 너비·간격만 바꾸고, `raw_attr=0`으로 속성을 다시 만들게 한다. 뒤 문단은 `ColumnBreakType::MultiColumn`, HWP 나누기 비트 `0x02`다. 새 정의가 다스리는 문단(다음 단·구역 정의 앞까지)을 새 폭으로 다시 접고 vpos·조판·쪽 나눔을 갱신한다.
- 래퍼 `engine/rhwp-wrap/src/rhwp/multi_column_break.rs`: `Document::insert_multi_column_break(at, count, gap)`, `can_insert_multi_column_break(at)`, `region_columns_at(paragraph)`. 단 수 0이나 본문 폭을 넘는 단·간격은 `InvalidRange`이고, 한 단이면 간격을 0으로 맞춘다. 편집 결과는 예상 구역 모델과 다이제스트로 비교한다(앞 문단은 같은 `split_at` 결과, 뒤 문단은 실제 문단에 계획한 단 정의를 끼운 것). 뒤 문단은 글자, 글자 모양, 문단 모양, 스타일, 컨트롤 1개, 나누기 종류·비트, `char_count`·`char_offsets`의 8유닛 이동을 따로 확인한다. 다른 구역·문서 자원 상태와, 새 문단의 캐럿이 앞 영역 아래(또는 다음 쪽)에 있는지도 본다. 하나라도 다르면 원자적으로 되돌린다.
- 앱: 파사드 3메서드(`contracts.rs` 기본 구현 · `adapters/rhwp_wrap.rs` · `domain/services/editing.rs` · `host.rs` · `jueony.rs`), `preview/hangul_editing.rs`(`multi_column_break_target`, `insert_captured_multi_column_break`), `window_quick_menu.rs`(입력 창·실행·편집 메뉴 상태), `window_hangul_shortcuts.rs`(Ctrl+Alt+Enter, AltGr 제외), `document_menu.rs`(`InsertMultiColumnBreak = 2185`, 편집 메뉴 1줄), `window_menu_dispatch.rs`(갈래). 대응표 B123을 없음에서 부분으로 바꾸고 매트릭스에 행을 더했다.

작성한 시험:

- 래퍼 `rhwp::multi_column_break::tests::n021_multi_column_break_starts_a_new_column_region_and_reopens`(HWP·HWPX): 잘못된 위치·단 수 0·폭 초과 거절과 무변경, 나눈 뒤 두 문단의 글자, 앞 영역 1단과 새 영역 2단/1200, 같은 쪽 아래에서 시작, 새 영역에서 단 나누기 가능, 되돌리기 후 바이트 동일.
- 래퍼 `…::n021_multi_column_break_back_to_one_column_ends_the_region`.
- 앱 `window_hangul_shortcuts::key_tests`(Ctrl+Alt+Enter, Ctrl+Alt+Shift+Enter는 대상 아님), `shortcut_matrix::tests::n021_special_areas_never_run_document_structure_shortcuts`(Ctrl+Shift+Enter·Ctrl+Alt+Enter 추가), `hangul_command_map::tests::n019_new_menu_ids_stay_in_the_reserved_range_and_are_installed`(2160~2185).
- 격리 Win32 `window_hangul_shortcuts::tests::n021_third_round_multi_column_break_applies_only_to_the_captured_caret_in_both_formats`: 편집 메뉴 켜짐, 캐럿이 옮겨지면 무변경, 한 번의 편집, 저장·재열기 후 영역별 단 수.

못 끝낸 것:

- 한글의 단 설정 창(단마다 다른 너비, 구분선, 단 방향, 배분·평행) 대신 같은 너비 단의 수와 간격만 묻는다.
- 새 영역이 생긴 구역은 단 정의가 둘 이상이라 기존 `구역 단 설정`(`set_section_columns`)이 `UnsupportedContent`로 거절한다.
- HWPX에서 다단 나누기는 문단 속성이 아니라 단 정의 컨트롤로만 남는다. 재열기 시험이 첫 확인이다.
- 모달 입력 창 때문에 키로 입력 창을 여는 격리 시험은 쓰지 않았고, 미리보기 메서드를 직접 부르는 시험만 있다.
- 한글 2024와의 쪽 배치 대조는 **외부 환경 필요**.

### 2. 떠 있는 그림 이동·개체 순서·글 앞뒤 배치

사용자 동작은 떠 있는 PNG를 클릭해 고른 때만 바뀐다. 고르지 않았거나 글자처럼 놓인 그림이면 기존 캐럿·선택 키가 그대로다.

- 화살표: 1mm(283 HWPUNIT)씩 옮긴다. 용지의 긴 변을 넘는 위치는 거절한다.
- Shift+PageUp / Shift+PageDown: 같은 구역의 도형·그림 사이에서 한 단계 앞·뒤로.
- Shift+Home / Shift+End: 맨 앞·맨 뒤로.
- Ctrl+Shift+Home / Ctrl+Shift+End: 글 앞으로·글 뒤로(배치를 InFrontOfText·BehindText로).
- 키마다 되돌리기 한 단계이고 그림 선택은 유지된다. 이미 그 끝·그 배치면 문서를 바꾸지 않는다. 보호 문서와 한글 조합 중에는 받지 않는다.

**키 배정 판단**: 통합 담당 지시는 "글 앞뒤 배치(Shift+Home/End)"였다. 이 표현은 1차에 내가 대응표 B177에 적은 것을 따른 것이다. 한글 개체 순서 메뉴(맨 앞으로·맨 뒤로·앞으로·뒤로·글 앞으로·글 뒤로)에서 Shift+Home/End는 맨 앞·맨 뒤이고 Ctrl+Shift+Home/End가 글 앞·글 뒤로 알고 있어 그렇게 배정했다. 두 기능 모두 구현했다. 한글 2024 설치본으로 정확한 배정을 확인하는 일은 **외부 환경 필요**다. 다르면 `window_hangul_shortcuts.rs`의 `hangul_alias`에서 네 줄만 바꾸면 된다.

- 엔진 패치 `z…(230개)-nr16-zord.patch`: 새 파일 `src/document_core/commands/object_ops/object_order.rs`와 `object_ops/mod.rs`의 모듈 1줄. 기존 `change_shape_z_order_native`는 도형만 모은다. 새 `change_object_z_order_native`는 도형과 그림을 함께 (z_order, 문단, 컨트롤) 순으로 늘어놓고 같은 규칙으로 바꾼다: 이웃과 값이 다르면 맞바꾸고 같으면 대상만 ±1, 맨 앞·맨 뒤는 최댓값+1·최솟값−1, 넘침은 거절. 응답의 `changed`로 무변경을 알린다.
- 이동과 글 앞뒤 배치는 원본에 이미 있는 `set_picture_properties_native`의 `horzOffset`·`vertOffset`·`textWrap`을 쓴다(패치 없음).
- 래퍼 `engine/rhwp-wrap/src/rhwp/floating_picture.rs`(`pictures.rs`에 모듈 2줄): `floating_png_placement`, `move_floating_png`, `reorder_floating_png(ObjectOrder)`, `set_floating_png_over_text`. 글자처럼 놓인 그림과 잠긴 그림은 거절한다. 순서는 엔진과 같은 규칙으로 예상 모델을 만들어 다이제스트로 비교한다. 이동·배치는 예상 모델에 바꾼 필드를 넣고, 엔진이 다시 채우는 알려진 속성 비트 밖에서 바뀐 것이 없는지 본 뒤 비교한다(그림 둘레로 다시 접힌 줄 정보는 실제 값을 쓴다). 다른 구역과 자원 상태도 확인하고, 다르면 되돌린다. 공개 타입 `ObjectOrder`, `FloatingPicturePlacement`(래퍼 `lib.rs`).
- 앱: 새 파일 `apps/editor-native/src/floating_picture_editing.rs`(`FloatingPictureEdit`, `FloatingPicturePlacement`; 앱 `lib.rs`에 모듈 1줄), 파사드 2메서드(`floating_png_placement`, `edit_floating_png`)를 층마다, `preview/hangul_editing.rs`(`can_edit_selected_floating_picture`, `edit_selected_floating_picture`, `floating_png_placement`), `window_hangul_shortcuts.rs`(`HangulAlias::FloatingObject`, 라우팅·처리). 대응표 B176·B177을 없음에서 키 전용으로 바꾸고 B178 설명을 고쳤다. 매트릭스는 화살표·Shift+Home/End·Ctrl+Shift+Home/End 행의 개체 영역과 설명을 고치고 `Shift+PageUp / Shift+PageDown` 행을 더했다.

대응표 수: 대응 55 · 부분 56 · 키 전용 6 · 없음 65.

작성한 시험:

- 래퍼 `rhwp::pictures::floating::tests::n021_inline_png_is_not_a_floating_object`.
- 래퍼 `…::n021_floating_png_moves_reorders_and_changes_text_side_in_both_formats`(HWP·HWPX): 이동·무이동·넘침 거절, 글 뒤로와 반복 무변경, 맨 앞·맨 뒤 끝에서 무변경, 앞으로·뒤로·맨 뒤로의 순서 뒤바뀜, 다른 그림의 배치 유지, 재열기 후 같은 값, 되돌리기 후 바이트 동일.
- 앱 `window_hangul_shortcuts::key_tests`: 새 키 8개, 그리고 수식키 없는 Home·PageUp과 Alt+화살표는 대상이 아님.
- 격리 Win32 `window_hangul_shortcuts::tests::n021_third_round_object_keys_move_reorder_and_place_the_selected_floating_png_in_both_formats`(`tests/fixtures/floating-behind-text-png.hwpx`): 고르기 전 화살표 무변경, 고른 뒤 →·↑ 두 번의 편집, Shift+Home 뒤 Shift+PageUp 무변경, Ctrl+Shift+Home 한 번, 선택 유지, 저장·재열기 값, Ctrl+Shift+End와 되돌리기 한 단계.

못 끝낸 것:

- 사각형·글상자·수식·묶은 개체와 표는 이 키를 받지 않는다. 엔진의 순서 함수는 도형도 함께 정렬하지만, 앱 선택 경로는 PNG만 연결했다.
- Alt+화살표의 미세 이동, 마우스 끌기 이동, 다른 쪽으로 넘기기는 없다.
- 렌더러가 그림과 도형을 같은 z_order 축으로 겹쳐 그리는지는 합본 화면 검수가 첫 확인이다.
- 한글 2024 대조는 **외부 환경 필요**.

### 3. 단 나누기 HWP 나누기 비트 확인

엔진 원본에서 확인했다. 파서 `src/parser/body_text.rs`는 규격 표 61대로 "0x01 구역 나누기, 0x02 다단 나누기, 0x04 쪽 나누기, 0x08 단 나누기"로 읽는다. 저장기 `src/serializer/body_text.rs`는 `ColumnBreakType::Column => 0x08`, `MultiColumn => 0x02`로 쓴다. 원본의 `insert_column_break_native`(`commands/text_editing.rs`)도 `raw_break_type = 0x08`이다. 래퍼 `column_break.rs`의 `COLUMN_BREAK = 0x08`과 같아 고칠 것이 없다. 1번 패치의 다단 나누기는 `0x02`다.

### 3차 공유 파일

- 앱: `contracts.rs`·`adapters/rhwp_wrap.rs`·`domain/services/editing.rs`·`host.rs`·`jueony.rs`(메서드 5개 추가), `lib.rs`(모듈 1줄), `preview/hangul_editing.rs`, `document_menu.rs`(enum·편집 메뉴 각 1줄), `window_menu_dispatch.rs`(갈래 1줄), `window_quick_menu.rs`, `window_hangul_shortcuts.rs`, `.dosa/document_menu.md`(ID 범위 숫자).
- 래퍼: `lib.rs`(공개 타입 2개·메서드 7개), `rhwp.rs`(모듈 1줄), `rhwp/pictures.rs`(모듈 2줄).
- 엔진 패치 2개는 원본의 `commands/mod.rs`·`commands/object_ops/mod.rs`에 모듈을 한 줄씩 더한다. 같은 줄 근처를 고치는 다른 패치와 적용 순서상 겹칠 수 있다.
- ID 2185.
- **키 동작 변경**: 떠 있는 PNG를 고른 동안 화살표·Shift+Home/End·Ctrl+Shift+Home/End·Shift+PageUp/PageDown이 그림 편집이 된다. 그림을 고르지 않았으면 이전과 같다.

### 3차 래퍼 시험 실패 고침 (통합 `97759b045` 실행 결과)

통합 담당이 실제로 돌린 래퍼 시험 3건이 실패했다. 이 세션은 여전히 빌드·시험을 돌리지 않았고, 아래는 엔진 원본(pinned-rhwp)을 읽고 찾은 원인이다.

- `n021_multi_column_break_starts_a_new_column_region_and_reopens`: **시험 잘못.** 거절을 기대한 자리 `"한".len() + 1`(바이트 4)은 `"한 "` 바로 뒤라 글자 경계였다. 그래서 엔진이 실제로 나눴고 `Ok`가 나왔다(엔진 패치와 검증이 HWP에서 통과한다는 뜻이기도 하다). 세 바이트 글자 한가운데인 바이트 1로 바꿨다. `da7ef1c35`.
- `n021_inline_png_is_not_a_floating_object`: **시험 잘못.** 엔진 `insert_picture_native`는 본문 그림을 떠 있는 개체(글자처럼 취급 끔, 쪽 기준, 어울림)로 넣는다(엔진 주석: 한글 기본값). 시험 원본이 `treatAsChar`를 켜지 않아 인라인 그림이 아니었다. 인라인 원본은 이제 `{"treatAsChar":true}`를 주고, 시험 머리에서 인라인인지 먼저 확인한다. `b7fd8e951`.
- `n021_floating_png_moves_reorders_and_changes_text_side_in_both_formats`: **래퍼 결함.** 엔진 `apply_picture_props_inner`는 변환 지문(`shape_transform_fingerprint`: 너비·높이·**가로·세로 위치**·현재 크기·회전·대칭)이 바뀌면 `shape_attr.raw_rendering`을 비우고 렌더링 행렬을 `offset_x/offset_y` 평행 이동으로 되돌린다. 예상 모델이 이를 몰라 다이제스트가 어긋났고 `UpdateFailed`가 났다. 예상 클로저가 그림 전체(`&mut Picture`)를 받게 하고 이동 때 같은 초기화를 더했다(`reset_render_matrix`). 글 앞뒤 배치(`textWrap`)는 지문에 없어 그대로다. `21eb6b3fe`.
- 위 결함으로 이동 뒤 단계(글 앞뒤·순서)는 아직 실제로 실행된 적이 없다. 다시 돌렸을 때 그 단계에서 실패하면 그것이 다음 원인이다.

### 편집 메뉴 위치 고침 (통합 `08d01b63b` Win32 시험)

`window_section_merge_test`는 편집 메뉴에서 쪽 나누기·구역 나누기·이전 구역과 합치기가 이 순서로 붙어 있기를 기대한다. 2·3차에서 단 나누기·다단 설정 나누기를 쪽 나누기 바로 뒤에 넣어 이 순서가 끊겼다. 기존 순서를 지키도록 두 항목을 이전 구역과 합치기 바로 뒤(현재 빈 구역 삭제 앞)로 옮겼다. 다른 시험 중 편집 메뉴에서 이 근처 항목의 이웃을 확인하는 것은 없다(`window_section_columns_test`는 파일 메뉴, `window_remove_empty_section`은 존재만 본다).

## 4차 — N019·N020·N021·N023 남은 항목 중 외부 환경 없이 할 수 있는 것

통합 `ae83b3e6a`를 합친 뒤 `docs/native-rust-migration.csv`의 네 행(native_acceptance: N019 "동일 문서 상태의 명령 유효성 및 키보드 접근 검증", N020·N021·N023 "실제 Windows 키보드·고DPI·스크린리더와 한글 동작 비교")을 읽고, 한글 2024 대조(보류)와 실제 실행 환경이 필요하지 않은 빈자리를 골랐다. 빌드·시험은 돌리지 않았다. 새 시험은 모두 `native-isolated-desktop-tests` 기능의 격리 Win32 시험(`--ignored`)이다.

### ID별로 이번에 덮은 것

- **N021** (`f5b4a91ac`): 표 셀 캐럿의 Ctrl+Shift+L·Ctrl+Shift+C와 편집 › 문단 정렬이 이제 거절 대신 그 셀의 첫 문단을 정렬한다(래퍼 `set_cell_alignment`, 셀 여백 키와 같은 입력·문서 확인). 래퍼가 셀에서 받지 않는 배분(Ctrl+Shift+T)·양쪽·나눔은 알림만 낸다. 매트릭스 행의 표 셀 칸을 거절→실행으로 바꿨다. 시험 `n021_alignment_keys_align_the_focused_cell_paragraph_in_both_formats`: 가운데·같은 값 반복 무변경·왼쪽·배분 거절·이웃 셀 유지·저장 재열기·되돌리기 한 단계.
- **N020** (`39443d6a0`): Ctrl+Alt+Enter 입력 창이 다른 입력 창처럼 열기 전에 남은 한글 입력을 반영하고, 열린 동안 입력 창 표시(`file_prompt`)를 켜 두며, 이미 켜져 있으면 두 번째 창을 띄우지 않는다. 시험 `n020_multi_column_prompt_is_owned_modal_and_returns_focus_in_both_formats`: 모달이 떠 있는 동안 소유자=편집 창, 편집 창 꺼짐, 포커스가 입력 창 안, 입력 창 표시 켜짐을 타이머로 확인하고, 취소 무변경·중첩 거절·확인 한 번 적용·포커스 복귀·재열기 단 수를 본다.
- **N023** (`cd28293a0`): 시험 빌드에서 키보드 빠른 메뉴(Shift+F10·메뉴 키)의 기준점을 남기게 하고, 96·144·192 DPI와 좁은 창(1100·690·600px)에서 그 점이 TSF 캐럿 사각형의 왼쪽 아래와 ±1~2px 안에서 같고 문서 보기 영역 안에 있는지 본다(`n023_keyboard_quick_menu_anchors_at_the_caret_with_one_device_scale_in_a_narrow_hwnd`). 배율을 두 번 곱하면 좁은 창에서 크게 어긋난다.
- **N019** (`11763a1ba`): 같은 문서 상태의 명령 유효성. 활성화 판정에 `셀 캐럿` 사실과 `BodyTextOrCellCaret`를 더하고 B107 문단 정렬에 썼다. 셀 캐럿에서는 빠른 메뉴·도구 상자가 셀에서 되는 왼쪽·가운데·오른쪽만 켜고 양쪽·배분·나눔은 끈다. 표 셀 빠른 메뉴에 세 정렬 항목을 더했다. 위 N021 시험이 같은 셀 상태에서 빠른 메뉴 항목·도구 상자 버튼 상태를 확인하고, 빠른 메뉴로 고른 오른쪽 정렬이 한 번 적용되는지 본다. 단위 시험 `n019_activation_follows_the_same_document_state`에 새 판정을 더했다.
- 함께 고친 것: 창의 정렬 명령은 셀 보기가 켜져 있어도 글자를 받는 셀 캐럿이면 셀 정렬로 간다(셀 캐럿 확인을 셀 보기 확인보다 먼저).

### 외부 환경으로 남는 것

- 네 ID 모두: 한글 2024와의 메뉴·단축키·대화상자 동작 대조(12-01 결정으로 보류), 화면 낭독기(내레이터·NVDA)로 읽는 이름·역할 확인, 물리 다중 모니터·실제 OS 배율 전환. **외부 환경 필요**.
- 이번 격리 시험 네 건과 이전 차수 시험의 실제 실행: 합본 빌드와 격리 데스크톱 권한이 필요하다(이 PC에서는 빌드·시험 금지).
- N020: 실제 한글 대화상자의 활성화 오류 재현(host/Computer Use 경로)은 한글 설치가 필요하다.
- N021: 셀 블록(F5)·셀 보기에서의 정렬, 셀 둘째 문단 이하 정렬, 표 셀의 글자 크기·첨자 키는 래퍼가 셀 일부 범위 서식을 받지 않아 남았다(엔진·래퍼 작업). 사각형·글상자·수식의 개체 키도 그대로다.
- N023: 빠른 메뉴 외의 새 창(단축키 일람·대응표 보기 창, 다단 설정 입력 창)의 고DPI 배치는 기존 `story_dialog` 배치를 그대로 쓰며 이번에 따로 재지 않았다.

## 교차 검토 — nr16-shell의 NR-13 시험 (2026-12-02)

통합 `0d1c87e2d`를 합친 뒤 `claude/nr16-shell-2224b3`가 더한 시험을 현재 제품 코드·고정 문서와 대조해 읽었다. 빌드·시험은 돌리지 않았다. 고친 시험 0개, 의심되는 제품 결함 0개.

읽은 시험(23개):

- 항목 시험 11개: `g053_reopened_files_draw_the_same_border_lines_for_each_scope_in_both_formats`(래퍼), `g053_page_border_policy_survives_…`, `g054_two_color_background_survives_…`, `g056_selected_section_paper_survives_…`, `g057_master_text_and_position_survive_…`, `g060_…`·`g061_…`·`g062_…`·`g063_…`(`native_body_page_text_copy.rs`), `g064_removed_middle_section_…`·`g064_removed_final_section_…`.
- Agent 창 시험 4개(`window_agent_section_layout_winhttp_test.rs`): `g053/g054/g056/g057_agent_window_…`.
- 범위 밖이지만 같이 읽은 Agent 실행 경로 4개(`agent_section_layout.rs`)와 계약 시험 4개(`tests/nr13_section_layout_agent.rs`).

확인한 것:

- 부르는 메서드와 서명이 모두 있다. 예: `preview_body_page_text_copy`·`page()`·`text()`, `preview_body_page_paper_paste`·`restores_target_paper`, `preview_png_body_page_transfer`, `inline_png_size`, `body_character_format_at`, `text_cut_bold_runs`, `over_strict_port`, `is_cancelled`, `apply_landscape_in_test`(`#[cfg(test)]`, `pub(crate)`). `StrictToolPort`의 다른 메서드는 기본 구현이 있다.
- 오류 변형이 제품과 맞다. 단 0·간격 초과는 `InvalidPageGeometry`, 정책 판정에서 같은 값으로의 변경은 `InvalidRange`, 위조 슬롯은 `deny_unknown_fields`로 `InvalidResponse`, 다른 문구는 `InvalidPrompt`, 다른 모델은 `InvalidModel`이다.
- 고정 문서가 주장한 배치를 담는다. 구역 나누기마다 새 쪽이 된다. 바이트 1은 글자 경계가 아니다. 탭 문단(`section-default-tabs.hwpx`)에도 글자는 붙일 수 있다(`supports_body_text_edit`는 제어 문자를 보지 않음). `paragraph()`는 그림 컨트롤을 뺀 글자를 돌려준다. 쪽 테두리 정책은 그림이 든 구역을 거절하므로 PNG는 모두 이웃 구역에 넣었다.
- 서로 다른 편집기 사이의 비교는 `PageLayout`·`SectionPageBorderPolicy`·문자열뿐이다. 둘 다 문서 ID나 버전을 담지 않아 문제가 없다. `DocumentVersion` 비교는 한 편집기 안에서만 한다.
- 창 시험의 데스크톱 닫힘은 값을 잡지 않는다. `Case`의 `read`·`check` 닫힘도 잡는 값이 없어 함수 포인터가 된다. 창마다 `ModalWatchdog`가 있고, 기능 묶음은 `native-isolated-desktop-tests`·`model-loopback-tests`다.
- 창 시험이 기다리는 값이 제품과 같다.
  - 대화상자 제목: "AI 1구역 …", "AI 1–2 구역 용지 설정". 두 곳 다 U+2013 대시를 쓴다.
  - 입력 형식: `parse_policy`, `parse_gradient`, `parse_range`.
  - "200" mm는 `parse_mm`에서 정확히 56693이 되고, 짧은 변은 `paper_width`다.
  - 검토 글: "첫 쪽만", "#12AB34", "가로", "2600 HWPUNIT".
  - 응답의 `call_id`: 영숫자다.
  - 고정 문구·도구 설명·`max_output_tokens`(2048)에는 "로컬" 문자열이 들어 있지 않다.
- 다시 연 파일을 인코딩하면 같은 바이트가 나온다는 단언(G053·G054)은 기존 `page_border_policy_round_trips…`가 이미 기대는 성질이다(바이트에서 연 문서를 되돌린 뒤 같은 바이트).

읽기만으로 정할 수 없어 첫 실행에서 볼 것(시험 오류는 아님):

- HWP에서 두 색 배경(G054)이나 서식 있는 바탕쪽(G057)이 있는 문서에 PNG를 넣을 때 `doc_info_can_rebuild`가 받는지. nr16-shell 노트에도 적혀 있다.
- `section-default-tabs.hwpx`에 두 색 그러데이션을 적용하는 것(G054 창·실행 경로)은 이번이 처음이다.

## 쪽 번호 연속키 창 시험 멈춤 (21차, 통합 `3093763fc`)

`window::window_page_number_position::prefix_tests::n021_page_number_prefix_native_dispatch_rejects_stale_and_cancelled_owners`가 13분 동안 멈췄다.

- 원인: 시험은 연속키를 건 뒤 `WM_SYSKEYDOWN` Alt+P를 반복 표시 없이 보낸다. 쪽 번호 연속키는 시스템 키를 받으면 자기를 취소하고 키를 넘긴다. 그 키가 `route_canvas_file_shortcut`에 닿는다. 이 경로는 11-29 `64b6563e7`("Route Alt+P from the active canvas to native printing")부터 Alt+P로 `MenuCommand::Print`를 실행한다. 그래서 인쇄 대화상자가 떴는데, 시험은 "쪽 번호 위치" 창만 닫아서 아무도 답하지 않았다.
- 무관함을 확인한 것: 내 `39443d6a0`의 입력 창 표시는 다단 설정 나누기에만 있다. 한글 키 라우터는 Esc, Shift+P, Alt+P, Ctrl+P 반복, →를 메뉴 명령으로 바꾸지 않는다.
- 고침 `c7c12ca0a`: 같은 파일의 Ctrl+P처럼 Alt+P도 반복으로 보낸다. 연속키 취소는 그대로 확인하고, 파일 단축키 경로는 반복을 받아 넘기지 않는다.
- `9dd1f9c7b`: 이 파일의 시험 4개(제외 표시된 1개 포함)에 공용 `ModalWatchdog`를 넣었다. 답 없는 창은 20초 뒤 닫히고 시험이 실패한다.
- 빌드·시험은 돌리지 않았다.

## 교차 검토 2 — nr18-state의 12-02 0시 이후 커밋 (통합 `8d35ffcbf`)

통합 `8d35ffcbf`를 빨리 감기로 합친 뒤 읽기만 했다. nr18-state(`claude/nr18-state-c7e606`)의 0시 이후 자기 커밋은 코드 4개다. 여기에 요청받은 G035 창 시험 2개(`116687b6b`, 12-01 23:36)를 더해 6건을 봤다. 기록 커밋(`c16d91784`·`af25fa77e`·`d5925329a`)은 제외했다.

결과: 6건 검토, 시험 수정 0건, 제품 결함 의심 0건. 빌드·시험은 돌리지 않았다.

| 커밋 | 대상 | 판정 |
| --- | --- | --- |
| `45be125b6` | A021 상속 머리말 거절 확인 | 컴파일·통과 예상. 공급자 갈래가 `menu(owner, ModelCreateHeader/Footer)`(1865·1866)로 바뀌었다. 로컬 확인(`window_model_requests.rs`)이 `confirm_model_request`보다 먼저 돈다. 그래서 상속 이야기는 대화상자 없이 거절된다. |
| `40ec9b2bf` | `a021_agent_window_menu_declines_then_approves_and_undoes_one_creation_both_formats` | 컴파일·통과 예상. 데스크톱 닫힘은 값을 잡지 않고, `ModalWatchdog`가 있다. 검토는 `await_story_provider`로 끝을 기다린다. 끝에 `fail_on_modal_hook_failure`가 있다. |
| `edc096f22` | R14 `r14_legacy_model_keys_menu_previews_cancels_and_imports_without_replacing`의 구동기 | 컴파일·통과 예상. 상자가 생기면 보이는지와 상관없이 답한다. 시간 제한은 공용 감시기 20초가 맡는다. 지운 `Duration`·`Instant`·`IsWindowVisible`는 다른 곳에서 쓰지 않는다. `IDOK`·`IDCANCEL` 선택도 그대로다. |
| `f1d8505fe` | `g068_agent_render_failure_keeps_the_shown_page_and_both_history_stacks_in_both_formats` | 맞는 고침이다. `restore_history`는 성공할 때마다 `DocumentVersion::next`로 새 수정 번호를 만든다. 그래서 적용 결과는 제안 직전 번호 + 1이다. 예전 비교값 `version.revision + 1`은 되돌리기·다시 실행 네 번 전의 번호였다. |
| `116687b6b` | `g035_agent_pending_apply_is_refused_after_a_restored_draft_replaces_the_tab` | 컴파일·통과 예상. 아래 참고. |
| `116687b6b` | `g035_agent_applied_edit_returns_from_its_draft_unsaved_and_without_history` | 컴파일·통과 예상. 아래 참고. |

G035에서 확인한 것:

- 이름과 서명이 모두 있다.
  - 래퍼: `rhwp_wrap::new_document`, `DocumentEdit::ReplaceText`, `insert_section_break`, `encode`.
  - 공개 API: `DraftSnapshot::capture(&Jueony, DocumentVersion, DocumentFormat)`, `with_metadata`, `metadata() -> Option<&_>`, `DraftRecoveryMetadata`의 네 필드(`lib.rs`에서 공개).
  - 파사드: `paragraph -> Result<&str>`, `direct_page_header_footer(_, u32, _) -> Result<Option<_>>`, `header_footer_text -> Result<&str>`(`Ok("")` 비교가 맞다), `HeaderFooterAddress.anchor.section`.
  - 미리보기: `restore_untitled`, `header_footer_for_edit -> Result<Option<(_, _, String)>>`, `recovery_snapshot`, `has_unsaved_changes`, `return_from_story(TextPosition)`.
  - 창: `navigate_document_page`·`open_document_path`·`sync_active_tsf`가 `pub(super)`라 `window` 아래 시험에서 닿는다.
- 가져오기도 모두 닿는다. `SetTimer`·`KillTimer`·`MSG`·`DispatchMessageW`·`ShowWindow`·`SW_SHOW`·`SetActiveWindow`·`SetFocus`·`PageDirection`은 `window.rs`에서 온다. `PeekMessageW`·`PM_REMOVE`·`Instant`·`Duration`·`ReplaceText`·`TextRange`·`DocumentFormat`은 `window_model_agent_test.rs`에서 온다. `REVIEW_ACTION`·`drive_tool_review`·`menu`는 모델 루프백 기능 없이도 있다. 그래서 `g035_restore` 모듈에 기능 조건이 없어도 된다.
- Win32 안전성:
  - 데스크톱 닫힘은 아무것도 잡지 않는다(`FORMATS`·`AT`는 상수).
  - 창마다 `ModalWatchdog`가 있다.
  - 메뉴 1669(`AgentCreateHeader`)는 검토 창을 타이머 127로 답한다. A021 로컬 경로와 같다.
  - `Undo`는 `run_edit_key` → `restore_history(false)`로 간다. 이력이 없으면 미리보기 알림만 남기고 모달을 띄우지 않는다.
  - 대기 중인 적용(`apply_queued_agent_review`)이 낡았을 때는 A021의 "stale" 경우와 같은 알림 경로로 끝난다.
  - 메뉴를 부를 때 미리보기 빌림을 쥐고 있지 않다.
- 버전: 복원(`DraftSnapshot::restore`)은 바이트를 새 문서로 연다. 문서 ID가 달라지므로 승인해 둔 적용은 낡은 것으로 거절된다. 이력이 없는 되돌리기는 버전을 바꾸지 않으므로 `is_current_version(version)`이 맞다.
- 창을 닫을 때: 두 시험 모두 닫기 전에 `save_new_file`로 사본을 저장해 깨끗한 상태로 만든다. 그래서 저장 여부를 묻지 않는다.
- 메뉴 ID: 1865·1866·1669는 열거형 안에서 겹치지 않는다(열거형 전체에 같은 값 없음).

읽기만으로 정할 수 없어 첫 실행에서 볼 것(시험 오류는 아님):

- G035 첫 시험의 두 번째 형식에서, 활성 탭의 미리보기는 탭 계층을 거치지 않고 `restore_untitled`로 바뀌어 있다. 이 상태로 `open_document_path`를 부른다. 시험은 그 전에 `restored.hwp`로 저장해 둔다. 그래도 탭 계층이 자기 경로 기록(`pending.hwp`)과 견준다면 확인 창이 뜰 수 있다. 그때는 감시기가 20초 뒤 닫고 실패로 끝난다(멈추지 않음).
- G035 두 번째 시험의 `header_footer_for_edit`는 화면에 보이는 쪽을 읽는다. 적용 뒤에도 2쪽(인덱스 1)이 보인다는 전제다.
- G035 초안은 HWP 0구역 0문단의 바이트 0에 "복구 "를 넣는다. 이 문단에는 구역 정의 제어가 있다. 저장한 본문이 "복구 "로 시작한다는 단언은 `paragraph()`가 제어 문자를 뺀다는 성질에 기댄다.
- G068: 되돌린 뒤 `page() == Some(&page)`는 쪽 내용끼리 비교한다(`DocumentPage`에는 버전이 없음). 다시 그린 쪽이 처음과 같다는 전제다.

## A027 빈 구역 삭제 — 다른 구역의 그림 허용 (통합 `9df6b541c`)

nr12-table-ops의 교차 검토(`7d455a52b`)가 찾은 제한을 고쳤다. 엔진의 빈 구역 삭제 계획(`get_empty_section_removal_plan_native`, `engine/patches/zzzzzzzz-empty-section-remove.patch`)은 문서의 모든 구역에서 구역·단 정의가 아닌 조판 부호를 보면 `supported: false`를 낸다. 그래서 앞 구역에 PNG만 있어도 빈 구역을 지우지 못했다. 엔진 패치와 pinned-rhwp는 건드리지 않았다.

- `42860f9dc` 래퍼 `rhwp/section_remove.rs`
  - 엔진 계획이 받으면 예전처럼 엔진 경로(토큰 → `remove_empty_section_native`)를 쓴다.
  - 엔진 계획이 `supported: false`를 내면 래퍼가 계획의 다른 조건을 그대로 다시 본다(`only_other_section_pictures_block_the_plan`). HWP3 계보가 아니고, 5,000문단·10만 자 이내이며, 모든 구역이 가로쓰기 한 단이다. 바탕쪽·줄 번호·메모·홀짝 시작·원시 확장도 없어야 한다. 문단에는 필드·범위 태그·제목 표시가 없어야 한다. 구역·단 정의 말고 허용하는 조판 부호는 **지울 구역 밖의 그림**뿐이고, 그런 그림이 하나 이상 있어야 한다.
  - 지울 구역이 한 쪽인지도 본다(`removed_section_is_one_page`). 다음 구역이 바로 다음 쪽에서 시작하거나, 마지막 구역이면 마지막 쪽이어야 한다.
  - 이 조건을 모두 만족하면 모델 사본에서 엔진과 같은 변경을 한다. 구역을 빼고, 구역 수를 고치고, `raw_data`를 지우고, `raw_stream_dirty`를 켜고, 도착 캐럿을 찍은 뒤 `set_document`로 넣는다.
  - 결과 확인은 엔진 경로와 같은 검사를 쓴다. 남은 구역의 모델·원시 스트림·봉인이 같아야 하고, 쪽 수는 정확히 1 줄어야 하며, 자원 상태가 같아야 한다. 실패하면 `atomic_edit`이 되돌린다.
  - 지울 구역 자체는 예전과 같이 `supports_plain_body_edit`로 구역·단 정의 말고는 아무 조판 부호도 받지 않는다.
- `21d3544f5` 래퍼 시험(`section_remove.rs`의 `tests`), 두 형식:
  - `a027_empty_section_between_png_sections_is_removed_and_reopens_with_the_same_pictures_and_layout`: 앞·뒤 구역에 PNG가 있을 때 빈 구역을 지운다. 지운 문서와 저장·재열기한 문서 모두 앞 쪽이 그대로이고, 뒤 쪽은 쪽 번호와 그림 주소의 구역만 하나 당겨진 채 같다. 남은 두 구역의 글자·용지·PNG 바이트도 같다.
  - `a027_empty_section_holding_a_picture_or_beside_a_table_is_refused_in_both_formats`: 지울 구역 안의 그림, 다른 구역의 표는 여전히 거절되고 바이트가 그대로다.
- `0e3b56b03` 편집기 `tests/nr13_acceptance.rs`의 A027: `12c16ffb0` 전의 기대(앞 구역 PNG는 삭제를 막지 않고, 재열기 뒤에도 남는다)로 되돌렸다. 앞 쪽 그림 위치 비교를 더했다. 앞 구역 그림 거절 시험은 **지울 구역 안의 PNG** 거절 시험으로 바꿨다.

함수 서명 변경은 없다(`empty_section_token`은 비공개이고, 돌려주는 값에 `Removal`을 담는다). let chain은 쓰지 않았다. 빌드·시험은 돌리지 않았다.

첫 실행에서 볼 것:

- `set_document`는 `canvas_metrics`·`nested_tac_spacing`을 비우고 그림 캐시 세대를 올린다. 다른 래퍼 편집(머리말 정렬, 글자 모양 연결 등)도 같은 방식을 쓰지만, 이 경로에서 편집 직후 배치가 엔진 경로와 같은지는 래퍼 시험의 "edited" 비교로 처음 확인된다.
- 남은 구역의 `section_model_digest` 비교는 재조판으로 바뀌지 않는다는 엔진 경로의 성질에 기댄다. 그림 문단에서도 같은지 확인이 필요하다.
- HWP에서 PNG가 든 문서를 저장·재열기한 뒤 `doc_info_can_rebuild`가 받는지. 받지 않으면 래퍼 검사 앞단에서 거절된다.
- 편집기 A027의 거절 문서는 빈 문단(바이트 0)에 `insert_inline_png`로 PNG를 넣는다. 빈 문단은 `character_shapes` 조건(글자 0개 = 오프셋 0개)을 만족하므로 받을 것으로 본다.

### 22차 래퍼 시험 실패 고침 (통합 `9c0784a0a`)

`a027_empty_section_between_png_sections_is_removed_and_reopens_with_the_same_pictures_and_layout`가 "Hwp: pictures in other sections do not block removal"에서 실패했다.

- 원인은 HWP가 아니라 `42860f9dc`의 쪽 확인이었다. `removed_section_is_one_page`는 다음 구역 첫 문단에 `caret_rect`를 물었다. 그런데 `caret_rect`는 그림이 든 문단을 받지 않는다(`notes::supports_body_caret`). 시험의 뒤 구역은 "뒤"+PNG로 시작하므로 늘 거절됐다. 형식 순서가 HWP, HWPX라서 HWP에서 먼저 멈췄을 뿐이고, HWPX도 같은 자리에서 거절됐을 것이다.
- 고침 `05953c65b`: 쪽마다 `get_page_info_native`의 `sectionIndex`(머리말·쪽 배경 PNG 코드가 이미 쓰는 값)를 읽어, 지울 구역의 쪽이 정확히 하나인지 센다. 문단 내용과 상관이 없다.
- 고정 문서는 맞았다. 그림은 지울 구역이 아니라 앞·뒤 구역에 있다. 지울 구역 안의 그림 거절은 그대로다(지울 문단 검사에서 먼저 거절).
- 빌드·시험은 돌리지 않았다.
