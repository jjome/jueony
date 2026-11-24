# A043 줄 번호 로컬 wire 및 Windows 확인창

기준 75bf17b0. 앱이 문서·리비전·구역 및 기존과 제안 설정을 고정한다. 합성 JSON은 set_section_line_numbers 단일 호출의 정수 슬롯 0만 받는다. 슬롯 타입·값, 중복 키·호출, 설정값·좌표·문서 주입, 다른 도구, 오래된 리비전 및 다른 구역·편집기를 거절했다. 실제 Win32 확인창에서 기존값과 제안값을 직접 읽고 Escape 취소와 적용을 확인했다.

HWP 변경 후보를 거절하고 HWP 바이트를 보존했다. HWPX 사본 재열기에서 대상 설정과 이웃 구역을 확인했고 원본과 단일 Undo를 대조했다. HWP 내보내기는 줄 번호 손실에 ContentLoss를 반환했다. 일반 수동 메뉴 ID 1566을 유지했다.

Windows GNU Rust 1.93.1, 준비 엔진 51a97fdb577378f1, 오프라인 캐시와 폐기 프로필을 사용했다. build/rhwp-wrap/a043-wire/editor.exe에서 각 표적을 --include-ignored --nocapture --test-threads=1 옵션과 함께 별도 프로세스로 실행했다.

- a043_local_wire_uses_the_native_agent_confirmation
- native_line_number_menu_cancels_rejects_and_saves_to_hwpx
- win32_menu_ids_match_only_genuine_menu_commands
- owned_agent_review_returns_focus_and_dispatches_only_live_confirmations

4건 통과, 실패 0건. 로컬 wire 실행 로그 SHA-256 6cd7af198e92fbbc30312bbf039b1bfd7cea46ff9db8bc9c61f8e22a4f9a3f77. 실제 공급자, 생산 AI 메뉴, 전체 Cargo는 범위 밖이다.
