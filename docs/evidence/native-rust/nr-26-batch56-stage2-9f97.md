# 56차 후속 정적 준비

기준은 56차 선행 ref의 9f9716ee6500e982485f8dedbc8c12cb5d88ea28이다. 적용 순서는 G038 앱·시료 1112fd65 → R11/G088 30feef2c → N016 경계 문서 15fd4d3a이며 새 커밋은 각각 27ba14a07, 12db0d3d1, 7d4a309a7이다. 각 원본과 적용본의 stable patch ID가 일치하고 수동 충돌 해소는 없었다. N016은 원본 커밋 자체가 문서 한 파일만 추가한다. 포커스 수정 6cfd39d4는 55차의 f6bc62aed에 있으므로 재적용하지 않았다.

## Windows 실행 순서

1. 공식 래퍼 기본 lib에서 rhwp::objects::tests::g038_export_direct_rectangle_order_fixtures를 --exact --include-ignored로 실행한다. JUEONY_G038_RECTANGLE_FIXTURES를 새 빈 절대 경로로 지정한다. rectangle-order 및 rectangle-order-protected 각각의 HWP/HWPX 네 파일을 읽기 전용으로 생성하며, 생성 직후와 앱 검수 직후 SHA-256을 비교한다.
2. 같은 환경 변수를 가진 격리 앱(--features native-isolated-desktop-tests)에서 window::window_body_style::tests::g038_native_direct_rectangle_style_order_hwp 및 window::window_body_style::tests::g038_native_direct_rectangle_style_order_hwpx를 별도 폐기 프로세스로 --exact --include-ignored 실행한다. 기존 래퍼 대조는 rhwp::objects::tests::g038_direct_rectangle_style_order_hwp 및 rhwp::objects::tests::g038_direct_rectangle_style_order_hwpx다. 55차가 승인되면 같은 파일의 B079/G091 연결을 포함한 확정 소스에서 55차 G038 혼합 격자 앱과 래퍼 등록도 보존됐는지 대조한다.
3. 앱 기본 lib에서 macro_store::tests::n038_single_inline_png_resize_recipe_preserves_source_and_history 및 macro_store::tests::r11_legacy_v1_reopens_through_macro_and_form_ports_in_both_formats를 각각 --exact --test-threads=1 --nocapture로 실행한다. 첫 시험은 양형식에서 승인 뒤 원본 교체 시 ChangedSource, 게시·Undo 없음, 원본/문서/개체/레시피 보존을 검사한다. 두 번째 시험은 v1 재열기, 미지원 명령, stale 승인과 외부 변경, Undo 호환을 대조한다.

## 55차 승인 후 확인

55차 final prep 48f560c1286197c314b0e5327003d1a193889975와 공통 조상 이후 파일 목록을 비교했다. 이번 증분에서 직접 공유하는 소스는 window_body_style.rs와 rhwp/objects.rs다. 혼합 격자와 Rectangle이 같은 시료 선택·검수 도우미를 쓰므로 ENV 분기, 양형식 등록 및 각 보호 시료 단언을 다시 확인한다. 56차 선행분까지 포함한 공통 소스는 추가로 window.rs, domain/services/editing.rs, recovery_process_test.rs, 래퍼 lib.rs 및 cell_endnote_owner.rs다. 승인된 기준에서 N016 활성 프로필 읽기와 N044/G035/N018 형식별 표적을 다시 대조한다. N016 문서는 소유권과 재시작 잔여 경계만 기록한다.

확인은 Git 적용, stable patch ID, 파일 교집합, 테스트 정적 등록 및 git diff --check까지다. Cargo·링크·바이너리 실행은 55차 기준 확정 뒤 검수 슬롯에서 수행한다.
