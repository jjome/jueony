# G038 36차 직속 머리말 시험의 본문 소유 조회 수정

기준 `2a3d582a6`. 36차 두 형식의 첫 실패는 적용 전 재열기 확인의 `editor.paragraph_style(saved, body)`였다. 머리말 제어를 소유한 0번 문단은 평문 문단 모양 포트가 의도적으로 거절한다. 이 로그로 특수 영역 메뉴 이동 실패를 판정할 수 없다.

합성 파일에 독립 일반 본문 문단 하나를 추가하고 이동 대상 본문 스타일을 부여했다. HWND 시험은 독립 문단에서 실제 스타일 ID와 원문을 조회하고, 머리말 제어를 소유한 문단의 원문도 계속 비교한다. 래퍼 시험은 머리말 소유 문단 전체의 기존 지문 단언을 유지하고 독립 본문의 ID와 원문을 추가 확인한다. 제품 코드와 원시 스트림/봉인·직접 서식·다음 ID 보존 기준은 그대로다.

공식 257 읽기 전용 캐시의 `build/g038-header-order-36-fix/run.ps1`: 래퍼 4건, 시료 내보내기 1건 모두 통과. 새 GUI 링크와 HWND 실행은 하지 않았다.

새 읽기 전용 시료 폴더는 `build/g038-header-order-36-fix/menu-fixtures`이며 다음 SHA-256을 사용한다.

- header-order.hwp `11df20566b1f0e6b008336c1f656cff4e1584bb4677b2e0dc6618d01673e7193`
- header-order.hwpx `0201bb5e53e54604b138d67534c7055308801c242ca308ae277ed5ca08612b76`

`JUEONY_G038_SYNTHETIC_FIXTURES`에 위 폴더를 지정한다. 기존 `window::window_body_style::tests::g038_native_direct_header_style_order_hwp`, `window::window_body_style::tests::g038_native_direct_header_style_order_hwpx`를 이전과 같은 옵션으로 실행한다.
