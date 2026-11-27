# 58차 N015 수식 재시작 후속

c4c4d68a를 보존하고 51cdfdc1만 6f905617f로 적용했다. stable patch ID 023f511c7ead58871749c9e557bea2e45ad531b8가 일치한다. 6290d295 제품 및 새 창 시험을 재적용하지 않았다. 변경은 격리 시험 파일에 한정된다.

앱 bin jueony-editor-native에 native-isolated-desktop-tests를 켜고 --exact --test-threads=1 --nocapture로 실행한다.

- window::window_tabs_test::window_table_caption_test::n015_direct_equation_view_survives_forced_restart_in_both_formats. 내장 equation-inspector.hwpx 시료를 사용한다. 부모는 폐기 루트를 만들고 HWP와 HWPX의 자체 writer 자식을 각각 시작한다. 실제 선택과 보기 저장의 ready 이후 자기가 시작한 정확한 writer만 종료하고 별도 probe를 실행한다. 동일 식이 여럿일 때의 복원 제외, 다른 업무 및 변경 원본 거절과 양형식 원본 바이트 보존을 검사한다.
- 자식 exact는 같은 모듈의 n015_equation_view_restart_writer와 n015_equation_view_restart_probe다. 부모가 환경과 폐기 경로를 설정하므로 직접 실행 목록에는 부모만 넣는다.
- 기존 대조 window::window_tabs_test::window_table_caption_test::n015_direct_equation_view_reopens_exact_painted_owner_in_both_formats 및 window::window_tabs_test::n015_inline_picture_pair_restarts_exact_click_order_in_both_formats의 등록을 유지한다.

git diff --check와 등록을 확인했다. Cargo·링크·HWND 실행은 하지 않았다.
