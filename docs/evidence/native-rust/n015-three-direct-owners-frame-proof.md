# N015 두 PNG와 한 수식의 프레임 증표

기준 `862c3a2ef22d883c496009cc5468a1395b256bc0`. 현 렌더러는 완전히 보이는 직속 수식의 주소와 payload SHA-256, 완전히 보이는 인라인 PNG 주소들을 성공한 EndDraw 뒤 하나의 증표에 게시한다. Preview는 이를 문서 버전과 쪽으로 묶는다. 그림 증표에는 개별 payload SHA가 없으므로 기존 그림의 저장 증표와 실제 픽셀을 별도로 대조했다.

exact `window::window_tabs_test::window_table_caption_test::n015_three_direct_owners_have_ordered_hits_with_one_frame_in_both_formats`는 기존 합성 수식 시료에서 직속 수식 한 개를 제외하고, 별도 평문 문단 두 개에 서로 다른 빨강·파랑 PNG를 넣는다. HWP·HWPX를 실제 격리 창에서 열어 3개 주소와 겹치지 않는 경계를 확인한다. 성공 프레임 하나에서 두 PNG의 구별되는 픽셀 및 두 PNG와 수식의 소유 증표를 읽는다. 이어 실제 세 클릭 순서를 테스트에서만 기록하고 각각 수식 지문 또는 PNG 주소·payload 확인을 수행한다. 클릭이 요구하는 실제 다시 그리기와 최초 공동 프레임 증표는 별개다. 창 표시 갱신 뒤 증표 무효화, 같은 바이트의 물리 원본 교체 거절, 개정·쪽·업무·탭 및 원본 바이트도 검증한다.

제품에는 세 개체 제스처나 직렬화를 추가하지 않았다. v9–v12와 기존 두 개체 경로는 그대로다. `git diff --cached --check`와 원본 합성 HWPX XML 구조 확인을 수행했다. 실제 양형식 렌더·클릭은 #17 검수 대기다.
