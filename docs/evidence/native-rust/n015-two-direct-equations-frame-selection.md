# N015 같은 쪽의 직속 수식 두 개

기준은 `6ab2fd87b67279acc84041e473388c3934278ca2`다. 기존 Ctrl+Shift 클릭과 업무·탭·원본 바인딩을 재사용한다. 현재 쪽의 직속 수식이 정확히 두 개이고 그림이 없을 때, 서로 다른 주소와 비어 있지 않은 서로 다른 수식 문자열을 요구한다. 두 수식이 화면에서 겹치지 않고 같은 성공 프레임에서 각각 완전히 그려져야 한다. 그리기 결과의 주소와 SHA-256을 현재 문서 버전·쪽의 두 객체와 비교한다. SHA-256 입력은 저장된 단일 수식과 동일한 수식 문자열 및 SVG다.

두 번째 클릭을 활성 객체로 두고 기존 순서 강조·초점 해제 및 다시 그리기 검증을 사용한다. 기존 v9 그림쌍, v10 단일 수식, v11 그림·수식 혼합으로 직렬화되는 타입 조합을 유지한다. 수식 두 개는 메모리의 선택 상태에만 기록한다.

Windows exact는 `window::window_tabs_test::window_table_caption_test::n015_two_direct_equations_select_in_click_order_from_one_frame_in_both_formats`다. `native-isolated-desktop-tests`로 실행한다. 기존 합성 equation-inspector에서 직속 두 수식과 중첩 수식 대조가 있는 시료를 HWP·HWPX로 저장해 연다. 두 frame 증표, 폐기된 frame 거절, 두 클릭 순서의 강조, Esc 해제, v11 캡처 거절, 활성 탭·개정 및 원본 바이트 보존을 검사한다.

`git diff --check`와 호출·저장 경계의 소스 대조를 수행했다. #17의 실제 Windows 실행에서 두 형식의 완전한 paint와 클릭을 확인해야 한다. 두 수식 재시작 복원 및 세 개 이상의 개체는 이번 범위 밖이다.
