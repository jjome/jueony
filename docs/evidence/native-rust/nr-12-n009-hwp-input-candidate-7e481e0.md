# NR-12 N009 — 저장 바이트에서 후보 생성

기준 7e481e037. 67차 앱 검증은 래퍼의 기존 후보 파일을 받아 실제 파일 바인딩과 새 사본 저장을 시험했다. 이번 공식 래퍼 시험은 같은 폐기 입력 폴더의 저장된 `source.hwp` 바이트에서 후보를 새로 생성한다. 먼저 `rhwp::table_formula_fill::stored_sum_probe::n009_hwp_sum_write_bound_source_proof`로 빈 폐기 폴더를 준비하고, 같은 `JUEONY_N009_BOUND_SUM_PROOF`에서 `rhwp::table_formula_fill::stored_sum_probe::n009_hwp_input_cfbs_generate_and_reopen_verified_candidate --ignored --exact --nocapture --test-threads=1`을 실행한다.

한 쪽 2×3의 지정 셀, 정확한 `SUM(A1:A2)` 캐시 3→9, 종속값 없음, 무편집 전체 HWP 바이트, 두 본문 변경 외 CFB 스트림 및 제어 시작·종료 보존을 대조한다. 전체 페이지에서 해당 셀 결과 런의 텍스트만 예상해서 교체한 투영과 실제 편집 및 재열기를 비교한다. 검증을 마친 후보는 기존 증인 바이트와 일치할 때만 `candidate-from-source.hwp`에 새 파일로 기록한다. 원본 바이트, 출력 재읽기·재열기, 이미 갱신된 후보 및 잘못된 입력의 거절도 확인한다. 기존 원시 시험 단언은 예상 밖 형식이면 시험을 중단한다.

파일 신원 결속의 검증은 기존 67차 앱 시험이 담당한다. 새 후보는 시험 전용이며 일반 HWP 쓰기, 저장 및 메뉴 경로는 유지한다. Cargo·링크·HWND 실행은 #17 검수 대기다.
