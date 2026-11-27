# 58차 독립 정적 준비

임시 기준 8ffb019a2ff98758034efda1f6038fed2a8eec55. G113 선행 808c3e44 및 7786e8119는 동등한 ba0bd2903이 기준의 조상이므로 제외했다. N007 형식별 진단은 기준에 없어서 독립 ref에서만 선행 시험을 적용했다.

| 순서 | 원본 → 적용 | 공통 stable patch ID |
| --- | --- | --- |
| G113 제품·시험 | 53b27fcf → ca5911fce | cd66435d5fefa726a49bc5edc029c4dfaf092214 |
| N007 선행 시험 | 8cfae55cb → ef5ba536b | 00e6048c4c2733f0c0df553e0235732b780bd0e8 |
| N007 형식별 진단 | 905e6bfd7 → f2debbb92 | 3e74dfa859cb986646ead08b5b5079c99ffda3cc |
| N007 HWP 헤더 대조 | e2e80f1f → 2b9e63c69 | ebd6744b426f45b2281e382092366ef81b3fa9c7 |

## 정확 실행 목록

각각 --exact --test-threads=1 --nocapture. 앱은 --bin jueony-editor-native 및 native-isolated-desktop-tests로 별도 격리 프로세스, 래퍼는 --lib를 사용한다.

- 앱 window::window_body_font::tests::g113_representative_menu_adds_verified_hwp_hangul_run
- 앱 window::window_body_font::tests::g113_representative_menu_adds_verified_hwpx_hangul_slot
- 기존 앱 대조 window::window_body_font::tests::g113_representative_menu_adds_verified_hwp_latin_run 및 window::window_body_font::tests::g113_representative_menu_only_adds_one_verified_hwpx_slot
- 래퍼 rhwp::body_fonts::hwp::g113_hwp_hangul_context_rejects_non_composed_letters
- 래퍼 rhwp::body_fonts::hwp_proof::g113_hwp_single_hangul_run_font_roundtrip_and_checkpoint_undo 및 라틴 대조 rhwp::body_fonts::hwp_proof::g113_hwp_single_latin_run_font_roundtrip_and_checkpoint_undo
- 별도 --ignored 래퍼 진단 rhwp::table_columns::tests::n007_disjoint_column_in_a_vertical_merge_hwp, rhwp::table_columns::tests::n007_disjoint_column_in_a_vertical_merge_hwpx, rhwp::table_columns::tests::n007_disjoint_column_hwp_preserves_short_and_explicit_ctrl_headers

G113은 소유가 검증된 대표 한글 런과 해당 글꼴 슬롯 경계를 사용한다. N007 Rust diff는 mod tests에만 있다. 형식별 기존 보존 실패와 HWP 짧은·명시적 CTRL_HEADER 비교를 독립 등록했다. 시험 안의 봉인 재계산은 제품 변경이 아니며 공개 병합 표 열 편집 거절을 유지한다.

57차 44abbbb47과 임시 기준 대비 변경 파일 교집합은 없다. 승인 뒤 G113의 window.rs 모듈 등록과 57차 N019/N020·N016 HWND 등록, 래퍼 lib.rs의 N016 내보내기와 G113 포트, N004 병합 승인 및 N007 진단-only 범위를 다시 대조한다. 실제 승인 커밋에 동등 변경이 들어오면 중복 적용하지 않는다. 네 적용 지문과 git diff --check를 확인했다. Cargo·링크·제품 실행은 하지 않았다.
