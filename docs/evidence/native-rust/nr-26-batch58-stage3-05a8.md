# 58차 G091 typed-commit 정적 준비

05a89f93을 보존하고 b5afec13만 e3cfba620으로 적용했다. stable patch ID 4414f76c3b839a9a4bb52c8364056a202208a185가 일치한다. ab4df80a의 TSF 의존성 문서는 단계2에 있으므로 재적용하지 않았다.

앱 bin jueony-editor-native에 native-isolated-desktop-tests를 켜고 아래를 각각 별도 격리 프로세스로 --exact --test-threads=1 --nocapture 실행한다. 세 표적은 ignore 속성이 없다.

- window::window_tabs_test::window_table_caption_test::g091_rectangle_typed_utf16_commit_scope_roundtrip
- 56차 WM_CHAR 한글 대조 window::window_tabs_test::window_table_caption_test::g091_drawn_rectangle_committed_hangul_wm_char_roundtrip
- 기존 ASCII 대조 window::window_tabs_test::window_table_caption_test::g091_drawn_rectangle_story_run_utf16_caret_roundtrip

56차 대조는 실제 HWND에 합성 WM_CHAR를 전달해 제품의 한 글자 경로를 검증한다. 58차 typed 시험은 같은 양형식 HWND 하니스 안에만 있는 스냅샷으로 현재 개체·탭·리비전·업무·그리기 세대·ACP 0·원문 UTF-16을 대조한다. 완성형 한글 한 음절을 원문 앞에 추가한 입력만 기존 편집 포트에 넘긴다. 제품 파일은 바뀌지 않았으며 실행 중인 TSF 스토어는 계속 본문·셀만 게시한다. Rectangle TSF 이벤트 연결과 실제 IME 검증은 후속 범위다. Git diff --check와 등록을 확인했고 Cargo·링크·실행은 하지 않았다.
