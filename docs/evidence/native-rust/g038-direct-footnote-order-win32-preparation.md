# G038 직속 각주 스타일 순서의 Win32 회귀

기준 `8ac5540133761d1a7f415eb84fe747b94c8029f2`, 각주 래퍼 이식 `48d9751c0`. 기존 G038 머리말과 동일 창 드라이버에서 각주 시료를 추가한다. 두 인접 정의 각각의 위·아래 이동, 취소, 한 Undo/Redo, 실제 SaveAs 재열기를 검사한다. 본문 ID는 독립 평문 문단을 조회하며 각주 소유 문단의 원문도 검사한다. 각주의 정확한 페이지·주소·UTF-8 마커·스타일/모양, 번호 및 직접 글자를 포함한 전체 페이지, 서로의 다음 스타일 링크를 대조한다. 기존 머리말 FQN과 제품 동작은 그대로다.

정확 HWND 표적은 `window::window_body_style::tests::g038_native_direct_footnote_style_order_hwp`, `window::window_body_style::tests::g038_native_direct_footnote_style_order_hwpx`. 각각 독립 프로세스의 `--exact --ignored --nocapture --test-threads=1`을 사용한다. `JUEONY_G038_SYNTHETIC_FIXTURES`에 `footnote-order.hwp/.hwpx` 폴더를 지정한다. 래퍼 내보내기 표적은 `rhwp::notes::tests::g038_export_footnote_order_fixtures`다. 로컬 소형 실행법은 `build/g038-footnote-order-win32/run.ps1`이다.

37차와 별도로 새 GUI 링크와 HWND 실행을 시작하지 않았다. 래퍼의 정확 HWP/HWPX 모델 시험에는 각 방향의 체크포인트 Undo·Redo 이후 동형식 바이트 비교가 있다.
