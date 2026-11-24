# A043 Windows 본문 줄 번호와 양형식 보존

기준 60d80fcdb9aec65e1b85d319c18617d4e5c1bb2e. 기존 정규 메뉴 ID 1566을 유지한다. 대화상자는 현재 구역 번호와 설정 항목·기존 값을 표시한다. 승인 전에 활성 탭, 도메인 적용 전에 문서 리비전과 현재 구역을 다시 대조한다.

합성 HWPX 두 구역에서 첫 구역의 줄 번호만 변경했다. 두 번째 구역에는 별도의 시작 번호를 미리 넣어 사본 재열기에서 그대로 유지되는지 확인했다. 취소, 범위 오류, 확인 중 문서 개정은 새 줄 번호를 만들지 않았다. 승인 후 리비전 1 증가와 메뉴 Undo 한 번, 원본 바이트 보존을 확인했다. HWP는 메뉴에서 변경을 거절했고 HWP 사본 재열기 후 레이아웃이 같았다. 줄 번호를 포함한 HWPX의 HWP 내보내기는 ContentLoss를 반환했다.

Windows GNU Rust 1.93.1, 고정 엔진 51a97fdb577378f1의 오프라인 캐시와 폐기 프로필을 사용했다. 다음 표적을 build/rhwp-wrap/a043-win32/editor.exe에서 별도 프로세스로 실행했다.

    editor.exe native_line_number_menu_cancels_rejects_and_saves_to_hwpx --nocapture --test-threads=1
    editor.exe a043_synthetic_line_number_review_checks_context_and_reopens_copy --nocapture --test-threads=1
    editor.exe win32_menu_ids_match_only_genuine_menu_commands --nocapture --test-threads=1

3건 통과, 실패 0건. A043 메뉴 로그 SHA-256 1b53337d3f91094083ca69fc6cda7812e2aacc0d4f5b11ebaa34ed9ca9122900. 실제 provider, 독립 한컴 한글 및 전체 Cargo는 미실행이다.
