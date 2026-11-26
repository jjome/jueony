# NR-11 N022 인접 본문 두 문단의 양쪽 여백

기준 `e094c55d57ad6643d74cd9aef25e6e8ef1c220c4`. 기존 Ctrl+F7/F8 양쪽 델타만 같은 구역의 인접 일반 본문 두 문단에 적용한다. 기존 본문 span 읽기로 텍스트 경계와 소유를 검증하고, 마지막 문단의 선택 끝이 0이면 거절한다. 각 문단의 원래 여백에 별도로 델타를 계산하며, 범위 밖 거리 및 래퍼가 거절하는 문단은 수정하지 않는다. 첫 줄·한쪽 여백, 세 문단 이상, 교차 구역, 셀·개체·IME 가드는 기존 범위를 유지한다.

두 변경의 실행은 기존 체크포인트 기반 `publish_recorded_edit` 한 건이다. 두 번째 단계가 실패하면 전체 체크포인트를 복원하며 성공하면 하나의 리비전과 Undo만 기록한다. 반영 시 본문 선택 방향은 그대로 유지된다.

기존 `g021_paragraph_measure_keys_roundtrip_and_preserve_input_target` 격리 표적에 HWP/HWPX 역선택, 두 문단의 +200, 원문 유지, 같은 형식 재열기 및 한 번의 Undo 검사를 추가했다. 기존 span 거절은 단일 문단 전용 첫 줄 키로 유지했다. 현 개정에서 `rustc --edition 2024 -Z parse-crate-root-only`로 변경된 Rust 파일 5개 구문 검증과 `git diff --check`를 통과했다. 타입 검증과 HWND 실행, 실제 한글 비교는 미실행이다. 큰 GUI 링크는 #17 통합과 경쟁하지 않도록 보류했다.

구문 검사 로그는 `build/n022-two-paragraph/parse.log`에 있다. 후속 실행 필터는 `g021_paragraph_measure_keys_roundtrip_and_preserve_input_target`와 `n022_margin_chords_preserve_table_cell_and_body`다.

후속 검증은 제품 후보 `abb1e1962335777e591ac8a342ac4dcde53e68a2`의 래퍼 및 앱 라이브러리를 당시 #17 검수 스크립트에 기록된 256패치 준비 엔진과 오프라인 캐시로 컴파일했다. 일반 바이너리와 격리 시험 바이너리는 `rustc --emit metadata`로 각각 종료 0이었다. 실제로 링크한 것은 별첨 도메인 실행기 한 개다. HWP·HWPX 각각 저장 후 재열기의 두 새 여백과 한 번의 Undo를 확인했다. 문단 한 개만 있는 저장본에서 두 번째 문단 쓰기를 실패시켰고 첫 번째 문단 모양과 빈 이력이 유지되었다. `build/n022-two-paragraph/`의 `bin-type-exit.log`, `test-type-exit.log`, `domain-link-exit.log`, `domain-run.log`가 원시 근거다. 전체 앱 링크와 HWND·한글 비교는 미실행이다.
리뷰 후속은 성공한 여백 변경의 새 리비전에서 기존 caret·anchor로 본문 선택을 다시 계산한다. 좌표를 구하지 못하거나 강조 조각이 비어 있으면 선택과 캐시를 지우고 안내하므로 이전 좌표나 보이지 않는 삭제 대상이 남지 않는다. 기존 격리 표적은 적용 전후의 실제 조각 수, UTF-16 범위, 쪽과 좌표 이동 및 역선택의 활성 끝점을 확인하도록 확장했다. 일반·격리 metadata 타입 재검사는 둘 다 종료 0이고 Win32 실행은 미실행이다.
