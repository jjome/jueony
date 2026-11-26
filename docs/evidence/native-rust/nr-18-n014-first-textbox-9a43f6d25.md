# NR-18 N014 세 문단 글상자의 첫 문단 선택

기준 `9a43f6d253f793d3204b8a73559244b86a5459cf`. 기존 계획과 검수의 세 문단 범위는 가운데 문단의 읽기 전용 선택이었다. 같은 평문 세 문단 소유자에서 첫 문단을 추가했다. 두 끝점이 첫째 또는 가운데의 동일 문단 안에 있어야 하며, 범위 교차·CRLF 내부·UTF-8 보조 평면 문자 중간·셋째 문단은 거절한다. 기존 두 문단의 문단 간 범위와 마지막 문단 편집 경로를 유지한다. 문서 지문과 정확한 개체 주소 및 기존 현재 쪽·활성 탭 재검증을 재사용한다.

같은 범위 검사를 모달의 시작 및 확인 시점과 `TextBoxView` 캡처·재복원에서 사용한다. schema 1 저장 모양과 파일 키는 유지한다. 라이브러리 회귀는 기존 두 문단 레코드를 직접 기록해 재조회하고 세 문단 맥락과 구분한다. 소유 주소·문서 지문 변경 및 범위 교차를 거절하고 신규 저장도 schema 1인지 확인한다. 양형식 GUI 회귀는 합성 쌍둥이 글상자, 취소·교차 거절, 닫기·재열기, 쪽·문서 버전·원본 바이트와 두 개체의 내용 보존을 검사한다.

Windows GNU Rust 1.93.1 구문 검사 3개와 `git diff --check` 종료 0. 소스에서 순수 범위 검사 함수를 그대로 추출한 작은 독립 표적 `first_middle_preserved_and_other_ranges_rejected` 종료 0, 1 통과. 원시 로그 `build/n014-first/ranges.log`. 첫 링크의 GNU CRT 검색 실패는 `LIBRARY_PATH`를 준비 도구의 `self-contained`에 맞춰 해결했다. #17 진행 중 정규 앱 타입 검사, 저장소 라이브러리 표적, 양형식 HWND는 실행하지 않았다.

- GUI `window::window_tabs_test::window_table_caption_test::n014_first_text_box_selection_reopens_only_for_its_owner`
- 기존 가운데 GUI `window::window_tabs_test::window_table_caption_test::n014_middle_text_box_selection_reopens_only_for_its_owner`
- 라이브러리 `view_preferences::text_box_view::tests::textbox_paragraph_view_preserves_schema_one_and_rejects_mixed_contexts`
