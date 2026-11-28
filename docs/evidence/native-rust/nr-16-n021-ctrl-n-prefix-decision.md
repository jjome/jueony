# N021 Ctrl+N,P의 Windows 입력 결정

기준 `022aecbb5c0c82d106b44a9619423b34509c9300`, 준비 엔진 `46a31f2fc5ba96d3`(261패치). Chrome 검수는 Ctrl을 놓은 다음 일반 P 키를 누른다. `apps/editor/scripts/integration/page-number-position-n021-patches.mjs`는 생성된 Studio의 `Ctrl+N,P` 키맵을 등록하며, Win32에는 적용되지 않는다. 실제 한글의 키 타이밍은 이번 근거에 포함하지 않는다.

`window.rs::file_shortcut`은 첫 Ctrl+N 키 누름을 `FileCommand::New`로 결정한다. `route_tsf_key`는 해당 키를 TSF의 문자 처리로 넘기지 않고, `WindowState::key`는 반복이 아닌 첫 키에서 즉시 파일 명령을 실행한다. 저장 확인을 거치거나 활성 문서를 새 문서로 바꾸는 동작은 P를 관측하기 전에 시작된다. Ctrl을 놓고 누른 P는 다음 편집 문맥에서 일반 키/문자 처리로 전달된다. 메뉴 1822는 독립적으로 `change_page_number_placement`를 호출한다.

**결정이 필요한 지점.** 같은 Ctrl+N, Ctrl 해제, P 이벤트는 ‘새 문서에 p를 입력’과 ‘이전 문서에서 쪽 번호 대화상자 열기’ 양쪽 의도를 표현한다. 검사 가능한 이벤트 중 둘을 구별하는 값이 없다. 첫 명령을 실행한 뒤 되돌리는 방식은 이미 열린 저장 확인이나 문서 전환을 복구할 수 없다. 즉시 새 문서와 일반 P를 그대로 보존하려면 1822 메뉴를 유지하거나 별도로 승인된 구별 가능한 입력이 필요하다. Ctrl을 계속 누른 Ctrl+P도 기존 인쇄이므로 그대로 둔다.

## 정확한 연속 입력을 채택할 때의 최소 변경

- 지원되는 활성 본문에서만 Ctrl+N을 한 번 보류하고, 짧은 대기 기한까지 현재 HWND·포커스·탭·문서 소유/개정·선택을 저장한다. 메뉴와 동일한 쪽 번호 대상 조건으로 제한한다. 대기 시간은 UX 결정에 포함되며, 현재 코드와 Chrome 증거에서 특정 밀리초를 요구하지 않는다.
- 같은 대상에서 Ctrl이 풀린 뒤 최초의 무수식 P를 받으면 보류를 단회 소비하고 1822와 같은 `change_page_number_placement`를 호출한다. P는 **TranslateMessage와 TSF 이전**에 소비해야 문자 입력이 중복되지 않는다. 반복, Ctrl+P, Shift/Alt/AltGr의 P를 연속 키로 처리하지 않는다. 대기하지 않을 때 P는 항상 기존 경로로 흐른다.
- 만료 시 동일한 활성 문맥에서만 기존 새 문서 명령을 실행한다. 다른 키가 먼저 오면 타이머로 그 키를 다시 보내지 않는다. 새 문서 선실행이 동기 저장 확인을 열 수 있으므로, 다른 키의 순서와 취소 정책을 먼저 승인해야 한다. 포커스·탭·리비전·선택·IME 조합이 변하거나 메뉴/모달이 진입하면 보류를 폐기한다. 다른 창에서 늦은 타이머가 새 문서를 만들거나 P를 삼키면 안 된다. 기존 대화상자의 원본과 Undo 검증은 그대로 재사용한다.

## Windows 검수

기존 exact `window::window_tabs_test::n021_ctrl_n_opens_a_new_document_without_arming_page_number_position`은 단독 Ctrl+N 즉시 전환과 이어지는 P 문자, 원본 보존의 대조다. `window::window_page_number_position::tests::n021_menu_revalidates_and_saves_hwp_and_hwpx`는 메뉴의 양형식 승인과 IME·파일·탭 거절 대조다. 지연을 승인한 뒤에는 실제 메시지 펌프를 통과하는 새 exact에서 타이머 만료, Ctrl 해제 후 P, P 반복/일반 문자, Ctrl+P, IME와 탭/모달 취소를 구분한다. 양형식에서 1822와 같은 대화상자와 정확한 대상, 불일치 시 원본과 Undo 무변경을 확인한다. 지연 경계 검사는 합성 시간을 사용해 실제 대기 시간 변동의 영향을 피한다.

이번에는 코드와 기존 검수 근거만 대조했다. 키 매핑, 기본 동작, 엔진과 공유 체크리스트는 변경하지 않았다. Cargo·HWND·실제 IME는 실행하지 않았다.
