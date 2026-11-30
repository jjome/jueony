# 스타일 가져오기와 글자 테두리 참조

2026-12-01 Windows x86-64 GNU 래퍼 검사 3개 통과. HWP에서 HWP로, HWPX에서 HWPX로 문단 및 글자 스타일을 가져왔다. 대상의 다른 번호에 동일한 테두리가 정확히 하나 있으면 그 참조와 글자 모양을 재사용했다. 이모지에 적용해 저장·재열기했고, 누락되거나 후보가 겹치면 편집 전 상태가 유지됐다.

- `n011_styles_reuse_a_uniquely_matching_character_border_in_both_formats`
- `n011_hwp_style_reuses_paragraph_border_at_a_different_id`
- `n011_hwpx_style_reuses_paragraph_border_at_a_different_id`

래퍼 SHA-256 `9125A15F486B2FCD9A5B7D04880B923C3FE516097FEAE89C4973153FDD7FFB03`. 소스 영수증 `CC4F4EB2316BED7FBDF618CA2F3B5886A5812CB60246447445A5E857F3A09320`. 고정 엔진 `d92435920afca0e9`. 교차 형식 테두리 재배정과 한글 설치본 출력 비교는 후속 범위다.
