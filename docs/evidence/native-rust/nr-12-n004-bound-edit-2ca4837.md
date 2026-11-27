# NR-12 N004 — 파일 바인딩 Jueony 교체

기준은 65차 복구가 합류한 2ca4837c다. 별도 제품 변경 없이 Windows 앱 라이브러리에 정확 시험을 등록한다. 2×2 가로 병합 표의 두 번째 문단을 보통 및 굵게 런으로 나눈 합성 HWPX를 HWP 입력 작성에만 사용한다. 공식 래퍼의 원시 글줄 필드 복구 시험과 독립적으로, 파일을 열린 Jueony 세션에서 공개 편집 진입을 호출한다.

필터는 `jueony::n004_merged_paragraph_bound_test::n004_bound_hwp_merged_primary_keeps_mixed_sibling_and_one_revision`이다. Windows 앱 `--lib`에 `--exact --nocapture --test-threads=1`을 전달한다. 처음 열었을 때와 편집 후 바인딩, 잘못된 원문 및 stale 리비전 거절, 정확히 한 번의 편집 리비전과 Undo, Redo, 다른 파일 저장, 새 Jueony 세션에서의 전체 페이지와 보호된 형제 및 이웃을 비교한다. 원본 파일은 마지막에 최초 바이트와 대조한다.

65차 공식 래퍼 결과는 상위 후보의 결과와 별개다. 이 시험의 합성 변환에서 원시 글줄 값이 같은 전이를 보이는지는 계측하지 않는다. 이 ref의 Cargo·링크·HWND 실행은 #17 검수 범위다.

66차 고정 소스 fa69d49d는 재열린 전체 페이지와 주 문단 대조 후, 형제 문단의 일반 `cell_paragraph` 조회에서 `InvalidRange`로 종료했다. 해당 래퍼는 `resolve_cell_paragraph`의 `unmerged_cell`을 호출한다. 후속 시험은 이 거절을 유지하고, 해당 표의 유일한 (0,0) 병합 영역 내부에서 형제의 두 글자 런·굵기·좌표를 재열기 전후에 정확히 비교한다. 원본 및 나머지 단언은 같은 필터로 재검수한다.
