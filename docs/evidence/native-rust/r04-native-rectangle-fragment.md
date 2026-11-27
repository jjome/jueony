# R04 직속 사각형 클립보드 조각의 앱 타입

기준 `a1209a6055287da31cd3af07c29464a1787deb1e`. 네이티브 공개 `PlainRectangleFragment`는 어댑터가 보관하는 내부 값으로 구성된다. `Jueony`의 추출·붙여넣기·잘라내기 준비·삭제와 `TextClipboard`, 호스트, 편집 계약은 앱 타입을 사용한다. 내부 래퍼 타입은 어댑터에서만 참조한다.

기존 코덱, 최대 바이트 길이, 사각형 조판 및 원시 봉인 검사를 그대로 호출한다. 클립보드 포맷과 바이트 비교는 유지했다. HWP의 검증된 잘라내기/붙여넣기와 HWPX 거절 범위는 그대로다. 표 조각은 이번 변경 범위 밖이다.

회귀 exact는 `window::window_tabs_test::window_table_caption_test::` 아래의 `native_g114_plain_rectangle_copies_and_pastes_only_into_hwp`, `native_g114_plain_rectangle_cut_checks_publication_and_reopens`, `native_g114_pure_rectangle_cut_preserves_the_object_and_history`다. 기존 실제 근거는 [복사·붙여넣기](nr-04-g114-rectangle-clipboard-343e02df.md)와 [잘라내기](nr-04-g114-rectangle-cut-94053846.md)에 있다. 새 후보에서는 정적 참조 대조와 `git diff --cached --check`만 수행했다.
