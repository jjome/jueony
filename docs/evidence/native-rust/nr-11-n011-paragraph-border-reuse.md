# N011 동일 문단 테두리의 대상 ID 재사용

문단 스타일을 가져올 때 테두리 ID는 해당 문서의 리소스 번호다. 원본과 대상의 같은 번호가 일치하지 않으면, 같은 형식의 지원되는 기본 실선 문단 테두리가 대상에 정확히 하나 있는 경우에만 그 ID를 사용한다. 원본과 대상의 문단 모양을 다시 쓸 수 있어야 하며, 테두리의 원시 데이터와 모델 값을 함께 확인한다. 일치하는 대상을 재사용하므로 리소스를 새로 만들지 않는다. 불일치와 여러 동등 후보는 거절한다.

정규 260 `ed7cf5317d29dd09`의 Windows GNU 래퍼에서 지정 3건이 각각 실제 1건, 종료 0이었다.

| 표적 | 확인 결과 |
| --- | --- |
| `n011_hwp_style_reuses_paragraph_border_at_a_different_id` | 합성 HWP에서 기존 ID의 다른 테두리를 지나 정확한 대상 번호에 연결했다. 같은 형식 재열기로 스타일·문단 모양·테두리 리소스와 다른 구역을 확인했다. |
| `n011_hwpx_style_reuses_paragraph_border_at_a_different_id` | 별도 합성 HWPX에서 같은 동작을 검증했다. |
| `imported_style_remaps_colliding_font_tab_and_shape_ids` | 기존 글꼴·탭·글자 모양 충돌의 재할당을 대조했다. |

두 새 표적은 다른 테두리와 중복 별칭을 거절하고 이전 입력·이력·대상 리소스를 보존하는 경우도 확인했다. 같은 EXE의 문단 정렬·스타일 스위트는 40건 통과했고 별도 시료 생성기 3건이 제외됐다. 이 검증은 제한된 문단 테두리 재사용과 기존 스타일 래퍼의 회귀 범위다.

기준 `d6ac06f53efcc80228876d3df6e5c1bcf3772902`, 후보 SHA-256 `f83deacdbdce5d889c32d60728bcabbbc8d1964a34c2e9551af693e445fc8598`. 봉인 EXE SHA-256 `65f1fa611e5344c615c0fba4ce1f77f08e4b474b3895beeec7cfab60dbb22a267`, `actual/results.json` SHA-256 `0ccd8a2c286ea50b9cea675d37de5705f4350f230dd1557256bf64f972d56aae`, 전체 스위트 로그 SHA-256 `53c986400cc995496fa3313b8eff3d7a1917dde0edeafb79dd6b924563161cdc`. 실행 소스와 통합 파일을 대조했다. 원시는 격리 `build/nr26/batch128-runtime/combined`와 `build/nr26/n011-paragraph-border-reuse-5247ed293`에 있다.
