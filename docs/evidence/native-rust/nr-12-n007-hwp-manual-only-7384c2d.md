# NR-12 N007 HWP 열 편집의 수동 메뉴 분리

기준 `7384c2d9726e130f3ec7f6c8abb50b665b6bb82b`. 검수 소스 `8e3bc564644bf500f40a4ae682edd514be572a1e`에서 공식 래퍼의 공개 HWP 삽입·역삭제 및 `native_n007_hwp_disjoint_column_manual_menu`가 통과했다. 수동 stdout SHA-256은 `d5877af329baa3d78e9f75d7f66d38cc0ac84f9817b4625ae2b177b3539c212d`다.

`table_columns.rs`의 제품 접두부와 전체 `table_rows.rs`, `preview.rs::insert_table_column`, 전체 `preview_table_cell_size.rs`를 검수 소스와 대조했다. 래퍼 시험은 짧은·명시적 헤더와 공개 왕복 및 기존 G114 문단 참조 대조를 보존한다. 이전 실패를 의도적으로 재현하는 래퍼 진단은 독립 ref에 남겼다. Win32 시험은 통과한 수동 분기와 모든 기존 단언을 같은 이름으로 유지하며, 합성 Agent 분기와 그 등록을 분리했다.

공개 래퍼가 넓어져도 A036/A038에는 기존 일반 셀 범위를 유지한다. 승인 준비에서 캡처한 쪽과 정확한 셀의 표시 소유를 확인하고, 대상 표에 병합이 있으면 사본 편집 전에 거절한다. 기존 파일·개정·저장 사본 확인은 유지한다. 61차 Agent HWND는 병합 셀의 선택 해석에서 아직 실패했다. 독립 앱 승인도 HWP의 저장본 재열기 전체 페이지 비교에서 실패했다. `표 뒤😀`의 y와 기준선의 최하위 f64 자릿수만 달랐으며, 이를 완화하는 변경은 이 수동 ref 범위 밖이다.

현재 후보는 Rust 구문 검사, 제품 소스 대조와 `git diff --check`를 통과했다. 이 분리 커밋의 타입·Cargo·신규 링크·Win32 실행은 하지 않았다. 재검증의 수동 exact는 `native_n007_hwp_disjoint_column_manual_menu`, 래퍼 exact는 `rhwp::table_columns::tests::n007_disjoint_column_hwp_exact_insert_and_reverse`이다.
