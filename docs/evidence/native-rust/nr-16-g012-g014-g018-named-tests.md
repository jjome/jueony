# NR-16 G012·G014·G018 이름 붙은 검증 시험 (2026-12-01)

통합 실행에서 ID별로 확인할 수 있도록 각 ID로 시작하는 시험을 편집기 크레이트에 더했다. 빌드·실행은 하지 않았다. 입력과 기대 문구는 제품의 메뉴 표, 키 함수와 거절 경로에서 그대로 가져왔다. 제품 코드는 바꾸지 않았다.

| ID | 시험 | 확인하는 것 |
| --- | --- | --- |
| G012 | `document_menu::tests::g012_top_level_menus_have_distinct_keyboard_mnemonics_and_named_items` | 최상위 메뉴 다섯 개(파일·편집·보기·업무·AI)가 서로 다른 Alt 접근 글자를 하나씩 갖고, 모든 명령 항목에 이름이 있으며 탭 뒤 단축키 표기가 비어 있지 않다. 같은 단축키 표기는 문맥별로 겹칠 수 있다(F7: 본문 용지 설정, 셀 칸 전체 블록). |
| G012 | `window::window_tabs_test::g012_file_menu_shortcut_labels_reach_the_file_commands_of_their_items` | 실제 메뉴 막대의 파일 메뉴 항목(새 문서·열기·새 탭·탭 닫기·저장·새 이름으로 저장·PDF 내보내기·인쇄)이 표기한 Ctrl 단축키가 `file_shortcut`에서 같은 항목의 `FileCommand`로 이어지고, Ctrl 없이는 이어지지 않는다. 기존 `g012_native_file_menu_and_tab_shortcuts_share_the_document_owner`와 함께 본다. |
| G014 | `workspace_dialog::tests::g014_workspace_split_is_reached_moved_and_saved_from_the_keyboard` | 업무 창에서 채팅 목록 다음 Tab 정지가 구분선이고, 구분선이 방향키를 받으며 키보드 초점을 유지한다. 아래·위·Home만으로 높이가 바뀌고, 닫을 때 Home 결과(비율 0)가 저장되어 다시 연 저장소에서 읽힌다. 업무 리비전은 그대로다. 공용 대화상자 감시(`ModalWatchdog`) 아래에서 실행한다. |
| G018 | `window::window_tabs_test::g018_table_commands_without_a_cell_are_greyed_and_refused_without_a_change` | 표 셀 없이 본문에 캐럿이 있을 때 셀 병합·나누기, 행·열 삭제, 열 너비·행 높이 같게, 다음 표 붙이기가 편집 메뉴에서 비활성이다. 그래도 명령을 보내면 각 대상 검사의 거절 문구가 나오고 문서 버전과 실행 취소 가능 여부가 바뀌지 않는다. 공용 대화상자 감시 아래에서 실행한다. |

G014의 CSV 기능은 "채팅 목록·폴더 트리 사이 가변 높이"이므로 문서 탭이 아니라 업무 창 구분선을 시험했다. 고DPI·스크린리더·물리 키보드와 한글 대조는 각 행의 외부 환경 항목으로 남는다.

Win32 시험은 기능 `native-isolated-desktop-tests`가 필요하다. 표적 이름으로 실행한다.

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native g012_
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native g014_
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native g018_
```
