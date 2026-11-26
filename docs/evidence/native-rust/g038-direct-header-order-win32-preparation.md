# G038 직속 머리말 Win32 회귀

기준 `5e49ed032c1e86825d61a9672e55deed2b407205`. 기존 G038 창 타이머와 문단 스타일 관리의 위·아래 버튼을 재사용한다. 디스크의 합성 입력을 읽고 폐기 프로필 폴더에 방향별 별도 사본을 만들어 테스트한다. 두 방향 각각 취소·한 번 적용, 한 번 Undo와 두 번째 Undo 무변경, 한 번 Redo, 실제 SaveAs와 동형식 재열기를 확인한다. 두 인접 스타일의 이동 이후 이름 및 상호 다음 링크, 본문과 머리말의 참조, 머리말 직접 굵기, 전체 페이지 레이아웃 및 원래 입력 바이트를 비교한다. 제품 및 원시 보존 계약은 그대로다.

`JUEONY_G038_SYNTHETIC_FIXTURES`는 읽기 전용 `header-order.hwp`와 `header-order.hwpx`가 있는 폴더다. 래퍼의 `rhwp::header_footer::tests::g038_export_header_order_fixtures --exact --ignored --test-threads=1`이 두 파일을 새로 만든다. 기존 257 캐시 재현은 `pwsh -NoProfile -File build/g038-header-direct/run.ps1`이며 로그와 지문은 같은 폴더에 기록한다.

다음 정확 필터를 `--exact --ignored --nocapture --test-threads=1`로 각각 별도 격리 프로세스에서 실행한다.

- `window::window_body_style::tests::g038_native_direct_header_style_order_hwp`
- `window::window_body_style::tests::g038_native_direct_header_style_order_hwpx`
- 기존 본문 대조 `window::window_body_style::tests::g038_native_style_order_roundtrips_and_undoes_once` (`--ignored` 없이)

새 GUI 링크와 실제 HWND 실행은 통합 단계에 남겨 둔다.

d4b30fc86e6b15b8645dea9971a347a6382bb65d에서 래퍼 4건 및 시료 내보내기 1건이 통과했다. 메타데이터 전용 래퍼, 앱 라이브러리, 격리 앱 시험은 모두 종료 0이다. 시료 위치는 build/g038-header-direct/menu-fixtures이며 두 파일의 Windows 읽기 전용 속성을 지정했다.

- header-order.hwp SHA-256 9d4a8012d257bff019e964002be56a82b982ed6158f49eb8de7daa6112e9f375
- header-order.hwpx SHA-256 7fb7a54e077027fe1e034703c6e702576e1bb9e565d16658fc43f1dd8959b830
