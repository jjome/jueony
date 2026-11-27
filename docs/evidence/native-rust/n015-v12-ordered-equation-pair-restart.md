# N015 두 직속 수식의 재시작 복원

기준 `819767e01dace7a2e0bf4ec4fcf882481ec07320`. v12는 v10과 동일한 개별 수식 증표 두 개를 클릭 순서대로 저장한다. 마지막 주소가 활성 객체다. 각 증표에는 문서·업무 지문, 직접 본문 컨트롤 주소, 쪽, 독립 SHA-256 및 정확한 경계가 있다. v11에서 사용하는 물리 파일 세대도 저장한다. 같은 쪽의 직속 수식 두 개, 서로 다른 주소와 내용, 겹치지 않는 경계가 성립해야 한다.

저장 직전 기존 64차의 같은 성공 프레임 증표와 현재 파일 바인딩을 요구한다. 재시작 후에는 두 증표를 모두 대조하고 기존 혼합 선택의 보류 경로를 사용한다. 첫 성공 paint를 사이에 두고 활성 탭·업무·물리 파일을 다시 검증한 뒤 현재 개정·쪽에 두 수식이 함께 그려졌을 때 선택 전체를 발행한다. v9, v10, v11의 역직렬화와 레코드 구조는 유지했다.

아래 Windows 이름에는 `window::window_tabs_test::window_table_caption_test::`를 붙인다. 기존 v9 표적만 `window::window_tabs_test::`를 붙인다. 기존 격리 프로필과 강제 종료 writer/별도 프로세스 probe를 사용한다.

- `n015_equation_pair_survives_restart_in_both_orders_and_formats`는 HWP·HWPX 두 순서, 같은 바이트의 다른 문서, 다른 업무, 둘째 수식 내용 변경을 확인한다.
- `n015_equation_pair_rejects_same_bytes_replacement_at_first_paint_in_both_formats`는 파일을 첫 성공 paint 직후 물리적으로 교체해 발행을 차단하는지 확인한다.
- `view_preferences::tests::ordered_equation_pair_rejects_a_stale_second_payload_in_both_formats`는 파일 지문·주소·경계를 유지하고 둘째 SVG만 바꿔 쌍 전체가 거절되는지 확인한다.
- 기존 대조 표적은 `n015_inline_picture_pair_restarts_exact_click_order_in_both_formats` (v9), `n015_direct_equation_view_survives_forced_restart_in_both_formats` (v10), `n015_mixed_object_view_survives_forced_restart_in_both_orders_and_formats` (v11)이다.

정적 소스 대조 및 `git diff --cached --check`를 수행했다. 해당 개정의 Cargo, 링크, HWND 및 프로세스 재시작 결과는 #17 검수에 남아 있다.
