# NR-11 N022 인접 본문 두 문단의 양쪽 여백

기준 `e094c55d57ad6643d74cd9aef25e6e8ef1c220c4`. 기존 Ctrl+F7/F8 양쪽 델타만 같은 구역의 인접 일반 본문 두 문단에 적용한다. 기존 본문 span 읽기로 텍스트 경계와 소유를 검증하고, 마지막 문단의 선택 끝이 0이면 거절한다. 각 문단의 원래 여백에 별도로 델타를 계산하며, 범위 밖 거리 및 래퍼가 거절하는 문단은 수정하지 않는다. 첫 줄·한쪽 여백, 세 문단 이상, 교차 구역, 셀·개체·IME 가드는 기존 범위를 유지한다.

두 변경의 실행은 기존 체크포인트 기반 `publish_recorded_edit` 한 건이다. 두 번째 단계가 실패하면 전체 체크포인트를 복원하며 성공하면 하나의 리비전과 Undo만 기록한다. 반영 시 본문 선택 방향은 그대로 유지된다.

기존 `g021_paragraph_measure_keys_roundtrip_and_preserve_input_target` 격리 표적에 HWP/HWPX 역선택, 두 문단의 +200, 원문 유지, 같은 형식 재열기 및 한 번의 Undo 검사를 추가했다. 기존 span 거절은 단일 문단 전용 첫 줄 키로 유지했다. 현 개정에서 `rustc --edition 2024 -Z parse-crate-root-only`로 변경된 Rust 파일 5개 구문 검증과 `git diff --check`를 통과했다. 타입 검증과 HWND 실행, 실제 한글 비교는 미실행이다. 큰 GUI 링크는 #17 통합과 경쟁하지 않도록 보류했다.

구문 검사 로그는 `build/n022-two-paragraph/parse.log`에 있다. 후속 실행 필터는 `g021_paragraph_measure_keys_roundtrip_and_preserve_input_target`와 `n022_margin_chords_preserve_table_cell_and_body`다.
