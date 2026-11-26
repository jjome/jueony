# NR-23/R11 업무 관리 목록의 행 종류 구분

기준 `0bb5494fa`. 기존 관리 목록은 일반 정의를 먼저 추가하고 두 줄 기록을 뒤에 추가한다. 선택한 행 인덱스로 종류를 정하고 상세 이름과 정확한 원문·레시피를 다시 확인한 뒤 종류별 액션을 생성한다. 같은 원래 이름이면 두 줄 행의 머리말로 구별되지만, v1 정의 이름 자체가 `[두 줄] `로 시작하면 두 행이 완전히 같은 글자로 보였다.

목록에서 예약 머리말로 시작하는 정의 이름에만 `[정의] `를 덧붙인다. `[정의] `로 원래 시작하는 이름도 같은 규칙을 적용해 기존 이름과 중복되지 않는다. 일반 이름, 상세란의 실제 이름, 선택 인덱스, 레시피, 액션, 저장 키와 기존 v1 파일은 그대로다. 별도 보기 단계나 기록 연결 이름 변경을 추가하지 않았다.

실제 목록 초기화가 사용하는 라벨 함수와 단언을 독립 Rust 표적으로 컴파일했다. `row-label-probe.exe --exact definition_rows_cannot_look_like_two_line_recording_rows --nocapture`는 종료 0, 1건 통과였다. 같은 원래 이름, 두 줄 머리말을 포함한 이름과 중첩된 정의 머리말을 확인했다. 로그는 `build/r11-rename-exchange/row-label-probe.log`다. Cargo 빌드·전체 앱 링크·HWND 실행은 하지 않았다.

## 40차 후속 HWND 표적

기존 Native 매크로 팝업 타이머 드라이버를 재사용했다. 동일 원래 이름을 가진 정의와 유효한 두 줄 기록을 합성 저장소에 두고, 실제 팝업에서 각각 선택한다. 각 행에서 표시한 이름·원문·결과, 반환한 정의 실행 또는 두 줄 실행 액션, 액션 인덱스가 가리키는 정확한 두 줄 레시피를 대조한다. 제품 코드는 이 후속에서 변경하지 않았다.

필터는 `--exact window::window_form_copy_test::native_macro_catalog_same_name_preserves_action_and_recipe --include-ignored --test-threads=1 --nocapture`다. `git diff --check`는 통과했다. #17 빌드 동안 새 Cargo, rustc, HWND 검사는 시작하지 않았다.
