# NR-12 N010 2×2 블록 날짜의 수동 메뉴 연결

래퍼 기준 `2ce83041f41b28dc03dce5f141ba309f1938f575`. 기존 일·월·년 날짜 메뉴에서만 추가 범위를 선택한다. 선택기의 루트 표, 같은 쪽, 선택한 네 블록과 표시된 네 일반 셀을 모두 검증한다. 원래 선택의 시작·끝을 승인에 결속하고, 계산에는 좌상단과 둘째 행의 왼쪽 시작값을 쓴다. 병합·중첩·다른 사각형은 기존 포트에서 거절한다. Agent 경로는 기존 직선 계획에만 남는다.

기존 날짜 미리보기에 두 결과를 표시한다. 확인 시 동일 탭·편집기·문서 개정·쪽·표 선택과 보호 상태 및 기존 파일 바인딩을 재검증한다. 앞뒤에서 읽기 전용 파일을 차단하며, 같은 바이트로 외부 교체한 경우도 기존 파일 신원으로 감지한다. 기존 편집 이력 서비스가 두 변경을 한 Undo/Redo로 기록한다.

새 Win32 표적은 격리 문서의 HWP·HWPX에서 오른쪽 아래부터 역방향 2×2를 선택해 기존 월 메뉴를 호출한다. 별도 동형식 파일의 두 시작값·윤년 및 평년 월말·이웃, 한 번의 Undo/Redo와 원본 바이트를 확인한다. 읽기 전용은 확인창 전, 동일 바이트 외부 교체는 확인창 뒤에 거절되는지도 확인한다. 마지막 셀 보호와 원자 원복은 선행 래퍼 표적에 있다.

Rust 구문 검사와 `git diff --check` 통과. Cargo·링크·HWND 및 이 후보의 재열기 실행은 하지 않았다. 새 표적은 `native_n010_two_row_date_menu_round_trips_both_formats`, 기존 회귀는 `native_date_fill_rejections_preserve_files_and_table_history_in_both_formats`, 래퍼는 `rhwp::table_dates::n010_two_date_rows_use_independent_seeds_and_one_atomic_edit`이다.

### 168차 수동 및 Agent 메뉴 검증

기존 엔진 264 통합 실행 파일로 수동 메뉴와 모의 모델의 월 채우기를 한 번에 검증했다. HWP·HWPX 두 형식에서 각 행의 시작 날짜를 독립적으로 사용하고, 윤년·평년 월말과 이웃 셀, 저장·재열기 및 한 단계 Undo·Redo를 확인했다. 수동 메뉴는 읽기 전용과 승인 중 외부 교체를 차단했다. Agent는 승인 취소와 일관된 로컬 채우기 계획을 검증했다. 두 표적이 모두 종료 0이었다. `build/nr26/native-integration/b168-dates/actual/results.json` SHA-256 `1793a79a8648c58ec427141cabeca4c99bf03807f9b2cbce5b53ca7431131f9e`.
