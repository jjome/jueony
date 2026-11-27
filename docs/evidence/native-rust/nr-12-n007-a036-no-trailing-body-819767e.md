# NR-12 N007 / A036 — 뒤쪽 본문 없는 HWP 승인 시험

기준은 `819767e01dace7a2e0bf4ec4fcf882481ec07320`이다. 64차 snapshot 대조로는 뒤쪽 본문 런의 1 ULP 차이가 해소되지 않았다. 이번 후보는 62차 수동 메뉴에서 통과한 시료와 같은 생성 명령으로 작성한 한 쪽 HWP 2×2 표를 사용한다. 좌측 두 셀을 세로 병합하고 우측 두 셀의 텍스트를 보존한다. 표 뒤에 본문 텍스트를 삽입하지 않는다.

앱 바이너리 시험 필터는 `agent_review::agent_simple_column::n007_a036_hwp_no_trailing_body_strict_preflight`이며 `--ignored --exact --nocapture --test-threads=1`로 단독 실행한다. 기존 preflight의 source→shadow, edited shadow→저장·재열기 두 단계에서 전체 PageLayout을 정확 비교한다. 실패하면 비교 호출 횟수를 출력한다. 성공 시 실제 승인 적용 메서드에 시험 전용 토큰을 전달하고 선택·쪽 변경 거절, 새 빈 열, 생존 병합과 셀, 저장 사본, 단일 Undo/Redo 및 원본 바이트를 대조한다.

제품의 flat-only 가드와 strict 비교는 유지한다. `selected_merged_cell`의 실제 HWND 선택은 기존 `native_n007_a036_merged_owner_evidence_rejects_changed_selection`이 별도로 다룬다. 두 시험을 연결한 제품 승인 진입은 이 시험의 실제 결과가 확인된 뒤 판단한다. Cargo·링크·HWND는 이 후보에서 실행하지 않았다.

원시 복구 단언은 Undo 및 Redo 후 HWP 인코딩 전체 바이트를 각각 편집 전후 인코딩과 대조한다. 입력 파일 자체도 처음 저장한 바이트와 비교한다. 원시 표 헤더와 다른 리소스의 세부 증인은 기존 래퍼 필터 `rhwp::table_columns::tests::n007_disjoint_column_hwp_exact_insert_and_reverse`가 담당한다.
