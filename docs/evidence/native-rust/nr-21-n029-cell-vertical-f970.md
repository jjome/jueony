# N029 저장된 표 셀 세로 정렬 비교

기준 `f970732cf`. 기존 비교 근거의 병합 셀, 행 높이, 열 너비, 셀 문단 정렬, 쪽 숨김, 바탕쪽, 인라인 PNG 크기를 대조했다. 평면 표 비교에는 가로 문단 정렬이 있지만 셀 자체의 세로 정렬은 없었다. 기존 양형식 읽기 포트 `Jueony::cell_vertical_alignment`의 위쪽·가운데·아래쪽 값을 사용한다.

일반 비교와 명명 이력 요약은 같은 보고서에서 세로 정렬 전후를 표시한다. 같은 위치·형태의 병합 없는 2×2 표 하나와 양쪽 셀 텍스트의 일치를 요구하고, 기존 포트가 양쪽에서 읽을 수 있는 셀만 비교한다. 파일 이름으로 연결하지 않는다. 두 파일의 주소·형태·텍스트가 모두 같으면 별도의 영속 표 ID까지 판별하는 계약은 없다. 정렬만 달라진 경우 본문·셀 텍스트 이동 대상을 만들지 않는다.

격리 앱의 정확 표적은 `window::window_history_summary::tests::saved_cell_vertical_alignment_is_shared_by_comparison_and_named_history`다. 기존 A033 시료와 같은 2×2 높이 조건으로 HWP·HWPX 각각을 저장하고 재열어 정렬 전후와 역방향, 동명이나 내용이 다른 표, 동일 데이터, 보존된 두 파일과 다른 표 파일을 검사한다. 표의 치수·텍스트·가로 정렬이 바뀌지 않는지도 확인한다.

대조 필터는 `rhwp::cell_vertical_alignment::tests::a033_cell_vertical_alignment_same_format_and_position` 및 `window::window_history_summary::tests::saved_cell_alignment_is_reported_only_for_a_matching_flat_table`다. 소스 등록과 diff만 확인했다. 빌드, 링크 및 실행은 통합 슬롯에 남아 있다.
