# NR-12 N010 한국어 날짜와 괄호 요일

기준 `8ffb019a2ff98758034efda1f6038fed2a8eec55`. 기존 하이픈·점·한국어 날짜에 `YYYY년 MM월 DD일 (요일 한 글자)`를 추가한다. 예를 들어 `2024년 02월 29일 (목)`은 유효하고 같은 날짜의 `(금)`은 거절한다. 공백 한 칸, ASCII 괄호 및 `월화수목금토일` 한 글자가 필요하다. 기존 형식에 임의로 요일을 붙이거나 별도 locale을 지정할 수 없다.

기존 그레고리력 날짜의 순번으로 시작 요일을 검증하고 새 결과마다 요일을 계산한다. 월·연 간격은 원래 날짜를 기준으로 월말을 조정한다. 2024년 1월 31일 수요일에서 한 달 간격을 채우면 2월 29일 목요일, 3월 31일 일요일이 된다. 입력 검증과 전체 계획이 먼저 끝나야 편집한다. 잘못된 요일·범위나 보호된 끝 셀은 원자적으로 거절한다. 메뉴와 Agent의 기존 로컬 날짜 계획과 승인 경계를 유지한다.

검수는 세 간격, 윤일·월말, 0001년 및 9999년 경계, 잘못된 요일·띄어쓰기·괄호, 보호·대각 범위, 양형식 사본 재열기, 이웃 셀, 단일 Undo/Redo와 월 메뉴의 역방향 선택을 포함한다. PowerShell의 .NET DateTime을 별도 대조군으로 사용해 래퍼 양성 입력·출력 16개 요일이 모두 일치함을 확인했다. 고정 257 캐시의 래퍼 `rustc --test --emit=metadata`, 변경 앱과 래퍼 통합 시험의 구문 검사, `git diff --check`가 통과했다. #17과 경합을 피하기 위해 새 실행 파일 링크, 양형식 런타임 및 HWND 실행은 하지 않았다.

| 실행 파일 | 표적 |
| --- | --- |
| 래퍼 `table_dates` | `date_series_cross_leap_day_month_end_and_year_boundaries`, `invalid_date_and_out_of_range_series_are_rejected` |
| 래퍼 단위 | `rhwp::table_dates::korean_date_fill_rejects_a_protected_last_cell_in_both_formats` |
| 앱 라이브러리 | `n010_date_fill_retains_seed_separator_in_both_formats` |
| 격리 Win32 | `native_openai_n010_month_fill_menu_uses_a_local_plan`, `native_openai_n010_date_interval_fill_uses_a_local_plan` |

## 한 자리 월·일과 요일

표 날짜 채우기에서 `2024년 1월 31일 (수)`처럼 월이나 일이 한 자리인 한국어 날짜를 사용할 수 있다. 각 행은 자기 시작값의 월·일 자릿수와 요일 표기를 이어받는다. 171차 HWP·HWPX의 실제 월 채우기 메뉴에서 한글 시작값은 `2024년 2월 29일 (목)`, 독립된 점 구분 시작값은 `2023.02.28`로 채웠다. 한 단계 Undo·Redo, 동형식 사본 재열기, 원본 파일과 보호 경합을 함께 확인했다. `build/nr26/native-integration/b171/actual/results.json` SHA-256 `cc9d5f150b437841303326880e37aa25214f852e0cd7dad5bf4648ad63e5da00`.
