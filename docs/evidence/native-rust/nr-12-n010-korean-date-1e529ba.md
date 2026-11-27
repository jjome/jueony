# NR-12 N010 한국어 날짜 자동 채우기

기준 `1e529ba12bd381f0322d1accbd5aac018b185f8f`. 날짜 값의 형식은 시작 셀에서 정한다. `YYYY년 MM월 DD일`은 ASCII 숫자 4/2/2자리, 각 조사 뒤의 공백 한 칸, 문자열 끝의 ‘일’을 모두 요구한다. 기존 하이픈·점 형식 및 달력 계산을 그대로 쓴다. 날짜는 원래 시작 날짜에 각 대상의 누적 간격을 더하므로 1월 31일에서 2월 말로 잘려도 다음 3월은 31일이다. 음수 간격과 거꾸로 선택한 좌표도 기존 포트에서 처리한다.

수동 메뉴는 `Preview::preview_table_fill`과 `apply_table_fill`에서 날짜 계획을 사용한다. Agent 1824와 1841도 기존 날짜 계획과 승인·동형식 사본 검수를 사용한다. 변경된 사용자 안내에는 한국어 형식을 추가했다. 모델 도구 스키마, 전송 값, 작업 파일 신원·보호 검사에는 변경이 없다.

시험에는 한국어 윤일의 일·월·연 간격, 형식·윤일·연도 초과 거절, 마지막 대상 셀 보호 시 전부 원복, HWP/HWPX 재열기, 이웃 셀 보존, 단일 Undo/Redo가 포함된다. 기존 합성 WinHTTP 월 메뉴의 역방향 한국어 월말 적용과 보호 대조도 추가했다.

공식 257패치 `ccf528d99a449241` Windows GNU 캐시의 SHA-256 `51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390`을 확인했다. 래퍼 `rustc --test --emit=metadata`, 변경 앱 파일의 Rust 구문 검사, `git diff --check`가 통과했다. 다른 Cargo 작업과 경합을 피하기 위해 실행용 링크와 두 형식의 실제 실행, Win32 승인은 다음 배치에 남겼다.

| 시험 바이너리 | 필터 |
| --- | --- |
| 래퍼 통합 시험 `table_dates` | `date_series_cross_leap_day_month_end_and_year_boundaries`, `invalid_date_and_out_of_range_series_are_rejected` |
| 래퍼 단위 시험 | `rhwp::table_dates::korean_date_fill_rejects_a_protected_last_cell_in_both_formats` |
| 앱 라이브러리 시험 | `n010_date_fill_retains_seed_separator_in_both_formats` |
| 격리 Win32 앱 시험 | `native_openai_n010_month_fill_menu_uses_a_local_plan`, `native_openai_n010_date_interval_fill_uses_a_local_plan` |
