# G038 직속 꼬리말 Win32 회귀 준비

기준 `66f94f894037124ee3f4671987b0c1cd3d748358`. 제품 코드는 그대로 두고, G038 머리말·각주 위·아래 드라이버에 독립 꼬리말 시료를 추가했다. 실제 페이지의 직속 꼬리말 주소, 변경된 두 정의 ID 및 서로의 다음 ID, 독립 본문 스타일, 꼬리말 평문·직접 굵기·정렬·전체 조판을 대조한다. 두 방향 각각 취소, 단일 Undo/Redo, 실제 SaveAs와 동형식 재열기, 원본 파일 및 읽기 전용 시료 바이트 보존을 검사한다. 꼬리말 모델의 참조 ID와 원시 봉인은 별도 래퍼 표적이 검증한다.

- `window::window_body_style::tests::g038_native_direct_footer_style_order_hwp`
- `window::window_body_style::tests::g038_native_direct_footer_style_order_hwpx`

각각 `--exact --ignored --nocapture --test-threads=1`로 새 프로세스에서 실행한다. `JUEONY_G038_SYNTHETIC_FIXTURES`는 `footer-order.hwp/.hwpx`가 있는 폴더다. 내보내기 표적 `rhwp::header_footer::tests::g038_export_footer_order_fixtures`를 실행하면 새 값을 생성한다. 스크립트 `build/g038-footer-order-win32/run.ps1`는 유휴 슬롯에서 검증된 257 래퍼만 링크하고 생성한 파일을 읽기 전용으로 설정한다. 새 GUI 링크와 실제 HWND 실행은 40차에 남긴다.
