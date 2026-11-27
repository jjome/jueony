# 58차 단계4 N010 정적 준비

b80e315e를 보존하고 e6b1973d만 a039b3ce3으로 적용했다. stable patch ID f534359f9cb8de3edf1166d31fe752b1e1f9b937가 원본과 일치한다.

요일 표시는 엄격한 한국어 날짜 표기에만 허용하며 입력 요일을 그레고리력 날짜와 대조한다. 기존 하이픈·점·요일 없는 한국어 형식을 유지한다. 수동 메뉴와 Agent가 기존 래퍼 계획·편집 경로를 공유하며, 범위 및 끝 셀 보호 검사가 편집 전에 끝난다. 공개 TableDateStep, 오류 타입, preview_table_dates 및 fill_table_dates 시그니처는 그대로다. 날짜 표기는 래퍼 내부 상태이며, 기존 단일 축과 문서 소유·쓰기 조건을 유지한다.

기본 실행은 각각 --exact --test-threads=1 --nocapture를 사용한다.

- 래퍼 --test table_dates · date_series_cross_leap_day_month_end_and_year_boundaries 및 invalid_date_and_out_of_range_series_are_rejected.
- 래퍼 --lib · rhwp::table_dates::korean_date_fill_rejects_a_protected_last_cell_in_both_formats.
- 앱 --lib · editing::n010_date_fill_retains_seed_separator_in_both_formats.

격리 앱 --bin jueony-editor-native는 native-isolated-desktop-tests,model-loopback-tests를 켜고 아래를 --ignored --exact --test-threads=1 --nocapture로 각기 실행한다. 합성 WinHTTP만 사용한다.

- window::window_model_agent_test::window_agent_bookmark_test::month_fill_winhttp_test::native_openai_n010_month_fill_menu_uses_a_local_plan.
- window::window_model_agent_test::window_agent_bookmark_test::month_fill_winhttp_test::native_openai_n010_date_interval_fill_uses_a_local_plan.

57차 후보 44abbbb47과 이번 단계의 공유 파일은 window.rs와 래퍼 lib.rs다. 57차 승인 후 N019 메뉴와 N016 typed 내보내기를 보존하면서 N010 안내 문구와 래퍼 날짜 문서 주석이 유지되는지 확인한다. 고정 257 래퍼로 타입을 다시 확인할 때 새 날짜 공개 타입의 추가가 필요하지 않다. git diff --check와 등록을 정적으로 확인했다. Cargo·링크·실행은 검수 대기다.
