# G038 43차 직속 미주 HWND 시험 준비

기준 `871145b4987019814c622bb8bc7cad599ae4cbfa`. 기존 G038 위·아래 드라이버를 재사용한다. 정확 표적은 `window::window_body_style::tests::g038_native_direct_endnote_style_order_hwp`, `window::window_body_style::tests::g038_native_direct_endnote_style_order_hwpx`다. 각각 별도 프로세스의 `--exact --ignored --nocapture --test-threads=1`로 실행한다. 제품 코드는 그대로다.

독립 미주 시료는 평문 독립 문단 앞의 명시 쪽 나눔으로 구성한다. 내보내기 전에 HWP/HWPX를 각각 재열어 총 두 쪽, 원본 본문 제어의 페이지 1(두 번째 쪽), UTF-8 마커와 가상 문단, 첫 쪽의 미주 부재와 둘째 쪽의 실제 미주 렌더를 단언한다. 이동 후에는 원시 구역 스트림·봉인과 전체 두 쪽을 비교한다. HWND는 취소·위/아래·한 번 Undo/Redo·SaveAs, 독립 본문 및 다음 ID, 미주 주소/마커/내용·전체 조판과 원본을 대조한다.

슬롯 실행 명령 `pwsh -NoProfile -File build/g038-endnote-order-win32/run.ps1`. 공식 257 읽기 전용 캐시에 링크하는 소형 래퍼이며 Cargo, 앱 링크를 사용하지 않는다. `g038_`로 기존 본문·머리말·꼬리말·각주와 새 미주를 대조한 뒤 `rhwp::notes::tests::g038_export_endnote_order_fixtures --exact --ignored --test-threads=1`로 `menu-fixtures/endnote-order.hwp/.hwpx` 두 파일과 SHA-256을 내보낸다. 통합에서 `JUEONY_G038_SYNTHETIC_FIXTURES`에 시료 폴더를 지정한다. 현재는 정적 diff만 확인했고 43차 슬롯 전까지 실행하지 않았다.
