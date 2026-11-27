# NR-12 N010 선택한 표의 주간 날짜 채우기

기준 `14b84c520`. 기능표의 N010에는 레거시 본문·중첩 표, 병합 주 셀, 직사각형의 자동 채우기 근거가 있다. 이 변경에서 다루는 Rust Agent 날짜·수식 포트는 검증된 한 쪽 일반 표의 직선 범위를 사용한다. 중첩·병합·직사각형의 레거시 근거를 이 포트의 지원으로 해석하지 않는다.

업무 일정표에 쓸 수 있는 한 주 간격을 기존 Agent 날짜 간격 선택에 추가한다. 기존 1=하루, 2=1년을 유지하며 3=한 주는 이미 있던 `TableDateStep::Days(7)`로 연결한다. 월 단축 메뉴와 수동 날짜·수식, 원본 형식, 선택·보호·업무·TSF 검증 및 단일 슬롯 계약에는 변경이 없다. 날짜와 간격은 로컬 비교에만 쓰인다.

기존 양형식 Win32 exact에 한국어 요일이 붙은 2월 22일 목요일의 역방향 선택, 윤일과 3월 7일, 보호된 마지막 셀과 9999년 범위 초과의 전송 전 거절을 추가했다. 정상 경로는 같은 형식 저장·재열기, 이웃 및 원본 보존, 단일 Undo/Redo를 기존 단언으로 확인한다. 래퍼의 날짜 통합 시험에도 주간 양형식 예제를 추가했다.

.NET DateTime으로 날짜 네 개의 목요일과 9999년 초과를 독립 대조했다. 변경 파일의 Rust 구문 검사와 `git diff --check`를 통과했다. Cargo·링크·HWND 실행은 하지 않았다.

- 래퍼 통합 시험 `table_dates`의 `date_series_cross_leap_day_month_end_and_year_boundaries`
- 격리 Win32 `native_openai_n010_date_interval_fill_uses_a_local_plan` (`--ignored --test-threads=1 --nocapture`)
