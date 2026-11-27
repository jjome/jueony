# G091 F2 직속 Rectangle의 TSF 소유 경계

기준 `8ffb019a2ff98758034efda1f6038fed2a8eec55`. 56차에서 확인한 F2 완성형 한글 한 글자 경로는 합성 `WM_CHAR`와 기존 Rectangle 편집 포트를 사용한다. 실제 한글 IME의 TSF 조합과 확정 전달은 별도 `NOT_RUN`이다.

## 현재 연결

- [창 키 라우팅](../../../apps/editor-native/src/window.rs)의 `route_tsf_key`는 F2 전환과 Rectangle 모드의 키를 TSF에 넘기지 않는다. F2 진입의 `clear_tsf_viewport`는 geometry만 지운다. [TSF 세션](../../../apps/editor-native/src/tsf.rs)의 HWND 문서 매니저와 `ITextStoreACP` 연결은 유지된다. 이 차이 때문에 키 우회만 풀면 이전 본문·셀 스냅샷의 편집을 받을 수 있다.
- [Preview](../../../apps/editor-native/src/preview.rs)의 `tsf_text_snapshot`과 `apply_tsf_edit`는 본문 또는 직접 셀만 다룬다. [도메인 위치](../../../apps/editor-native/src/domain/model.rs)의 `DocumentSourceLocation` 및 [텍스트 스토어](../../../apps/editor-native/src/text_store.rs)의 `TextSnapshot`, `LocatedPendingEdit`, `LocatedPreedit`에 Rectangle 소유자나 창 탭이 없다. `take_pending_edit_at`의 버전·위치 확인만으로 Rectangle과 호스트 본문을 구별할 수 없다.
- G091의 `SelectedTextBoxFrame`과 `story_runs`는 개체·탭·버전 및 실제 그린 UTF-16 구간을 식별한다. 현재 TSF preedit·캐럿 geometry는 `tsf_text_snapshot`과 본문·셀 좌표를 쓰며 G091 증표가 그 경로에 전달되지 않는다. 기존 `insert_at_selected_text_box_start`는 허가된 개체에 대한 문서 편집과 작업공간 쓰기 검사를 제공하므로 다음 단계에서도 재사용할 수 있다.

## 최소 연결에 필요한 계약

1. TSF 내부 편집 대상을 본문·셀과 별도로 직속 Rectangle 문단 0까지 식별한다. F2 진입 때 이전 스토어의 잠금·조합·대기 편집이 끝났음을 확인하고, 현재 탭·개체·버전과 새 그리기 증표를 확보한 후 Rectangle 텍스트와 ACP 0을 게시한다. 모드 종료나 탭 변경에서는 늦게 도착한 Rectangle 편집을 폐기한 다음 본문·셀을 다시 게시한다.
2. Rectangle preedit와 `GetTextExt`에 소유 렌더 런에서 계산한 위치만 사용한다. 조합 동안 문서는 그대로 두고, 하나의 확정에서 반환된 편집 대상과 새 그리기·보호를 다시 확인한다. 스토어의 공통 문자열 차분은 동일 글자가 반복될 때 실제 입력 시작점을 단독으로 증명하지 못한다. 첫 범위에서는 확정 결과가 원문 앞의 완성형 한글 한 음절 추가와만 일치해야 한다.
3. 실제 키를 TSF가 소비한 조합과 합성 `WM_CHAR` 경로를 단회 적용 기준으로 연결한다. 확정과 뒤따르는 문자 메시지가 겹쳐도 한 이력만 남아야 한다. Windows 합성 시험은 동일 대상을 게시한 TSF 시작→preedit→종료를 구동하고, 양형식 사본 재열기·한 Undo·본문과 셀 불변·늦은 잠금/탭/리비전/그리기 거절을 검사한다. 실제 한글 IME의 키 소비, 조합 후보 창, 확정 메시지 순서는 별도로 확인한다.

이번 차수에는 위 소유 계약이 없는 상태에서 키 라우팅을 바꾸지 않았다. 소스와 정적 diff만 검사했다. 기존 `g091_drawn_rectangle_committed_hangul_wm_char_roundtrip`은 WM_CHAR 대조군으로 유지한다.

## 문단 0 읽기 증표

기준 `948872aed91979acb6fa3598857facfb7e7dd2a2`. 기존 합성 F2 증표에 직속 Rectangle 문단 0과 단일 조판 소유자를 요구하고, 그려진 스토리 런의 전체 UTF-16을 모델 원문 및 런 길이와 대조한다. 현재 owner·탭·개정 및 실제 paint를 확인한 뒤 ACP 0을 읽는다. 같은 시점에 실 TSF 세션의 읽기 전용 투영은 본문 주소와 본문 UTF-16을 유지하며 viewport·캐럿 geometry가 비어 있음을 확인한다. 테스트용 조회만 추가했다.

Windows exact는 `window::window_tabs_test::window_table_caption_test::g091_rectangle_typed_utf16_commit_scope_roundtrip`이다. 합성 HWP·HWPX의 기존 조합 없는 대조에서 실행한다. `git diff --cached --check`와 정적 대조를 수행했고 Windows 실행은 통합 검수 대기다. 실제 IME 조합·쓰기 라우팅·후보 창·중복 전달은 이 증표로 확인할 수 없다.

## F2 활성 동안의 스토어 쓰기 차단

기준 `8aeb238af667770508e45f3e3fd18cffcb2103f9`. 기존 F2 소유 검사와 유휴 TSF 상태를 통과하면 현재 `ITextStoreACP`의 쓰기 요청과 조합 콜백을 차단한다. 읽기 스냅샷은 현재 본문·셀의 값으로 유지한다. 새 쓰기 잠금을 큐에 넣지 않고 이미 열린 합성 쓰기 잠금에서도 실제 쓰기 포트가 거절된다. 늦은 조합 종료는 적용 대기 상태를 만들지 않는다. 기존 모드 종료(일반 클릭, 포커스 상실, Esc, 탭 교환)는 같은 차단 상태를 해제한다.

기존 exact에 합성 COM 시작 거절, 두 번의 쓰기 거절, 늦은 종료, 리비전과 원문 보존, Esc 뒤 정상 본문 조합 시작을 추가했다. 글상자에 대한 실제 조합 확정과 키 라우팅은 그대로다. 같은 COM 스토어에서 모드를 이미 닫은 뒤 전달되는 콜백의 원래 대상을 구별하려면 컨텍스트/세대 변경이 필요하며 이 후보는 그 경계를 다루지 않는다. 실제 한글 입력기나 물리 키 이벤트는 미실행이다.

후속은 창과 COM 스토어가 생성 시 하나의 F2 쓰기 차단 값을 공유하도록 바꾼다. 공통 종료 경로는 세션 borrow 없이 값을 해제한다. 기존 양형식 exact가 세션의 가변 borrow 중 실제 HWND Esc를 보내고, 같은 세션에서 본문 합성 조합을 시작한 뒤 개정이 유지되는지 대조한다. 차단 중 반복 쓰기 거절과 기존 탭·포커스 종료 경로를 유지했다.

78차 고정 `0237bc42cda138d76d1a2e80db0de61576b5a3c7`의 typed 및 WM_CHAR 표적은 모두 `window_table_caption_test.rs:4089`에서 종료 101이었다. 두 원시 stderr는 #17의 `build/nr26/batch78/approved-hwnd/`에 있다. 과거 시험은 F2가 활성일 때 합성 본문 조합이 시작된다고 가정했다. 시험 순서를 본문 조합 시작 → F2 거절 → 조합 종료 → F2 및 실제 다시 그리기 → 합성 콜백과 반복 쓰기 거절로 교정했다. 두 경우 개정·원문 보존을 확인한 뒤 원래 정상 확정 시험을 실행한다. 제품 변경은 없고 이 후속의 실제 실행은 대기다.
