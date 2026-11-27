# NR-12 G132 — 동일 폭 중첩 분할 메뉴 검증

기준 `4f268659f`의 기존 HWND 표적은 HWP의 후속 본문·별도 이웃 표가 있는 4 DIP 경계를 거절하고 HWPX의 기존 불균등 시료를 검증한다. 동일 폭·아래 독립 행을 가진 두 형식의 양성은 래퍼 시험에 있었다. 새 표적은 이 양성을 기존 수동 분할 메뉴에서 확인한다.

기존 중첩 HWPX 시료에서 후속 두 본문 문단을 제거하고 중첩 표의 네 셀 폭을 9000 HWPUNIT으로 맞춘다. 아래 독립 행과 바깥 이웃 셀을 유지한다. 기존 편집 포트로 위 행을 가로 병합해 같은 입력을 HWP와 HWPX로 만들고 각각 연다. 이웃 셀에서는 분할을 거절하고 설치 메뉴 명령은 정확한 병합 대표를 선택했을 때 한 번 적용되어야 한다. 분할 후 네 셀의 폭, 부모와 문단 소유, 동일 형식 저장·재열기 전체 페이지, 이웃 위치와 텍스트, 단일 Undo/Redo 및 원본 바이트를 대조한다.

격리 앱의 정확 필터는 `window::window_split_table_test::g132_witnessed_equal_width_nested_split_menu_reopens_both_formats`이며 `--ignored --exact --nocapture --test-threads=1`로 실행한다. 기존 `window::window_split_table_test::nested_horizontal_span_menus_round_trip_both_formats`를 HWP 4 DIP 거절 대조로 유지한다. 85·86차 격리 Windows 빌드와 두 exact가 모두 통과했다. [검수 결과](nr-26-batch85-86-retry-windows.md)
