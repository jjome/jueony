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
