# 59차 N007 HWP 전체 왕복 준비

7f933abf를 보존했다. 래퍼 시험 선행 3d53ada1 → 47437bbbc, 3bc8a2fc → 7320ed3f3, bf24d99d → a91e8bd23, 새 66b070fe → a5e249a75 순서다. 첫 패치와 기존 e631cecc의 HWPX 시험이 table_columns.rs의 동일 삽입점에서 겹쳐 기존 시험을 그대로 두고 뒤에 선행 시험을 배치했다. 이후 자동 병합했고 최종 Rust diff는 mod tests에만 추가된다. 공개 제품 가드와 기존 평면 정상 시험을 유지한다.

공식 래퍼 --lib에서 다음 필터를 각각 --exact --nocapture --test-threads=1로 실행한다.

- 기존 실패 재현용 --ignored · rhwp::table_columns::tests::n007_disjoint_column_in_a_vertical_merge_hwp 및 rhwp::table_columns::tests::n007_disjoint_column_in_a_vertical_merge_hwpx.
- 기존 HWP 헤더 대조 --ignored · rhwp::table_columns::tests::n007_disjoint_column_hwp_preserves_short_and_explicit_ctrl_headers. 원 후보 근거의 58차 기록은 1건 통과이며 현재 ref에서 재실행하지 않았다.
- 새 HWP strict 전체 왕복 --ignored · rhwp::table_columns::tests::n007_disjoint_column_hwp_exact_insert_and_reverse. 짧은·명시적 헤더, 생존 셀, 원시·typed 폭 외 값, 역삭제·체크포인트 및 기존 공개 거절을 대조한다.
- 독립 일반 등록 · rhwp::table_columns::tests::g114_n007_hwpx_disjoint_column_retargets_a_preserved_explicit_reference. HWPX 보조 XML이 그대로여도 참조 대상이 달라질 수 있음을 검사한다. 기존 일반 롤백 대조 rhwp::table_columns::tests::widening_past_the_page_rolls_back_after_native_insertion도 유지한다.

git diff --check 및 등록·변경 범위를 확인했다. Cargo·링크·실행은 하지 않았다. 전체 왕복 통과와 제품 지원은 미확정이다.
