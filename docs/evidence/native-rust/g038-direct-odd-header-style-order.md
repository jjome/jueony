# G038 직속 홀수 쪽 머리말이 있는 문서의 스타일 순서

기준 `83344f513b304d55a651175665d75a3d10af3892`. 기존 문단 스타일 관리의 위·아래 명령과 편집 이력을 그대로 사용한다. G038 일반 본문 포트는 기존 검증 경로를 유지한다. 새 래퍼 범위는 한 구역·한 쪽, 평문 한 문단과 저장 줄 하나의 유일한 직속 홀수 쪽 머리말이 실제 렌더되는 열린 문서다. 표·각주·꼬리말·다른 머리말·미해석 기록, 원시 구역을 정확히 다시 쓸 수 없는 경우는 거절한다.

하나의 ID 매핑으로 스타일 순서, 모든 다음 스타일 링크, 본문과 직속 머리말 참조를 옮긴다. 전체 모델·리소스·페이지가 정확히 같아야 하며, HWP 재열기의 구역 바이트와 봉인은 계획에서 독립 직렬화하여 대조한다. 기존 라이브 원시 캐시 검사를 유지한다. 최초 안전 후보의 HWP에서 재열기 후 원시 스트림 및 봉인 생성으로 증명 비교가 실패했다. 모델만 비교하는 방식은 적용하지 않았다. HWPX 최초 시험의 본문 제어 비교는 기대값이 머리말 내부의 새 ID를 포함하도록 교정했다.

읽기 전용 공식 257 캐시에서 `pwsh -NoProfile -File build/g038-header-direct/run.ps1`로 래퍼만 컴파일했다. `g038_` 4건 성공. 두 형식에서 두 방향 이동, 본문·머리말의 정의 ID와 다음 스타일, 직접 글자·저장 줄 및 페이지 보존, 동형식 재열기, 체크포인트 한 번 복원 후 바이트 일치, 복합 특수 영역 거절을 확인했다. 일반 본문과 불투명 레코드 대조도 통과했다.

- `rhwp::header_footer::tests::g038_direct_odd_header_style_order_hwp`
- `rhwp::header_footer::tests::g038_direct_odd_header_style_order_hwpx`
- `rhwp::paragraph_alignment::tests::g038_style_order_preserves_links_and_remote_body_in_both_formats`
- `rhwp::paragraph_alignment::tests::g038_refuses_opaque_style_records_and_special_stories`

실행 기록은 `build/g038-header-direct/run.log`, 최초 실패는 `first-run.log`에 있다. 앱 링크·실제 Win32 특수 영역 위·아래 및 제품 한 번 Undo와 한글 비교는 실행하지 않았다.
