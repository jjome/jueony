# A041 Windows 현재 쪽 감추기

기준 aa0e9047. 쪽 메뉴 ID 1623을 사용한다. 기존 파일 명령 보호에서 탭과 편집 입력을 고정하고 확인창은 현재 쪽 번호, 여섯 플래그의 순서와 0/1 의미, 기존 값을 표시한다. 확인 뒤 현재 문서 탭, 표시 쪽과 승인된 원래 본문 문단, 리비전을 다시 대조한다. 감추기 컨트롤이 생긴 뒤에도 동일한 쪽을 다시 확인할 수 있도록 G059 소유 증명의 문단 주소를 사용한다. G060은 기존 캐럿 좌표 확인을 유지한다.

Windows GNU Rust 1.93.1, 고정 엔진 51a97fdb577378f1, 오프라인 캐시 및 폐기 프로필로 build/rhwp-wrap/a041-win32/editor.exe를 빌드했다. 비활성 데스크톱을 쓰는 각 표적은 새 프로세스에서 순차 실행했다.

    editor.exe native_page_hide_menu_uses_current_hwpx_page --nocapture --test-threads=1
    editor.exe win32_menu_ids_match_only_genuine_menu_commands --nocapture --test-threads=1
    editor.exe native_body_page_menu_checks_display_caret_and_stale_confirmation --nocapture --test-threads=1
    editor.exe native_page_text_menu_checks_tab_revision_cancel_and_undo --nocapture --test-threads=1

4건 통과, 실패 0건. A041은 취소·잘못된 입력·모달 중 표시 쪽 변경·리비전 변경 거절, 단일 반영, 같은 세션에서 기존 플래그 재조회, HWPX 사본 재열기와 원본 바이트·쪽 레이아웃 보존, 메뉴 Undo 한 번을 확인했다. A041 표적 로그 SHA-256 cd90742c14c7bdfbf76a547d101e1c1b38c0deea0d6cc3565c6073539a8a589f.

모델 전송과 Agent, HWP, 복합 문서, 전체 Cargo는 이번 검사 범위 밖이다.
