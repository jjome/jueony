# 60차 N007 HWP 제품 정적 준비

c06da9a0 보존. 72463de09 → 70abde17a, 3e8d30204 → 859572db9, 252d83b2f → 0eee75dbe, 4290f1938 → 90d3ac362, 22c35138 → d4cded000 순이다. 4290은 66b070fe의 기존 적용본이다. 4aacfc34 HWPX 참조 시험은 기준의 62d85d3f0에 있어 재적용하지 않았다. 다섯 stable patch ID가 일치했다.

제품은 열린 HWP의 한 쪽 왼쪽 세로 병합 2×2에서 독립 오른쪽 열 앞 삽입과 정확히 복제된 빈 열 역삭제에만 연결된다. 원시 CTRL_HEADER 봉인, 폭 이외 공통 속성과 생존 셀, 조판, 재열기를 대조한다. 양형식 보호와 기존 원본 검증을 유지하며 HWPX의 동일 병합 구조는 거절한다.

각 표적을 --exact --nocapture --test-threads=1로 실행한다.

- 래퍼 --lib --ignored rhwp::table_columns::tests::n007_disjoint_column_hwp_exact_insert_and_reverse. 제품 공개 왕복, 짧은·명시형 원시 헤더.
- 기본 앱 bin agent_review::agent_simple_column::n007_approved_hwp_disjoint_column_round_trip. 고객 메뉴와 별도로 기존 승인 경로·HWPX 거절·원본·Undo/Redo 검증.
- 기존 HWND 대조, native-isolated-desktop-tests,model-loopback-tests. window::window_model_agent_test::window_agent_bookmark_test::subdivision_test::column_wire::native_openai_a036_simple_column_menu 및 window::window_model_agent_test::window_agent_bookmark_test::subdivision_test::column_delete_wire::native_openai_a038_empty_column_delete_menu.
- 독립 기존 실패 진단은 래퍼 --ignored rhwp::table_columns::tests::n007_disjoint_column_in_a_vertical_merge_hwp 및 rhwp::table_columns::tests::n007_disjoint_column_in_a_vertical_merge_hwpx. 짧은/명시 헤더 진단 rhwp::table_columns::tests::n007_disjoint_column_hwp_preserves_short_and_explicit_ctrl_headers도 별도 --ignored. 기존 HWPX 참조 제한 rhwp::table_columns::tests::g114_n007_hwpx_disjoint_column_retargets_a_preserved_explicit_reference는 일반 등록.

신규 병합 HWP의 실제 HWND 표적은 #03 후속 대기다. 기존 HWND 대조를 새 시나리오의 실행 증거로 집계하지 않는다. git diff --check와 지문·등록 확인만 했다. Cargo·링크·실행은 하지 않았다.
