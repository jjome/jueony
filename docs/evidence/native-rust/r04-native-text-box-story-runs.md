# R04 글상자 스토리 런 타입

기준 `a1209a6055287da31cd3af07c29464a1787deb1e`. 공개 `PageTextBox.story_runs`는 앱 도메인의 `TextBoxStoryRuns`를 사용한다. `first`, `count`, `utf16_len`의 타입과 의미를 유지한다. rhwp 어댑터는 세 스칼라만 복사한다. 실제 페이지 텍스트 런, 렌더 소유 확인, 캐럿 히트, 픽셀과 저장 로직은 기존 경로를 사용한다.

80차 대조는 `window::window_tabs_test::window_table_caption_test::` 접두의 `g091_drawn_rectangle_story_run_utf16_caret_roundtrip`, `g091_drawn_rectangle_committed_hangul_wm_char_roundtrip`, `g091_rectangle_typed_utf16_commit_scope_roundtrip`이다. 기존 HWP/HWPX 시험의 그려진 UTF-16 경계, owner·탭·개정, F2 및 저장 재열기를 유지한다. [기존 소유와 조판 검증 근거](nr-17-g091-inline-rectangle-provenance.md)

정적 참조 조사 및 `git diff --cached --check`만 실행했다. 78·79차 및 Cargo·링크·HWND 실행과 분리했다.
