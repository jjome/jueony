# A041 HWPX 쪽 감추기 합성 내부 승인 검증

기준 e9e5d7ae. 기존 Win32 쪽 메뉴와 같은 Preview 캡처·적용 포트 및 도메인 문서 검증을 재사용하는 테스트 전용 승인이다. 응답은 메모리에서 여섯 불리언으로 제공한다. 대기 응답과 검토 캡처를 현재 쪽, 창, 활성 탭, 편집기·문서 및 리비전에 고정한다. 테스트에서 현재 값과 제안 값의 여섯 플래그 및 쪽 번호를 확인했다.

응답 취소·검토 취소, 변경된 쪽·리비전의 응답과 승인, 다른 탭·편집기·문서의 적용을 거절했다. 같은 세션 재조회, 같은 형식 사본 재열기, 원본 바이트와 비대상 쪽 레이아웃, 메뉴 Undo 한 번을 확인했다. 기존 수동 쪽 감추기 메뉴도 별도 실행했다.

준비 엔진 51a97fdb577378f1, 캐시된 Windows GNU Rust 1.93.1, 폐기 프로필과 비활성 데스크톱을 사용했다. build/rhwp-wrap/a041-agent-test의 editor.exe에서 다음 표적을 각각 새 프로세스로 실행했다.

    editor.exe synthetic_agent_page_hide_requires_current_local_approval --nocapture --test-threads=1
    editor.exe native_page_hide_menu_uses_current_hwpx_page --nocapture --test-threads=1

2건 통과, 실패 0건. 합성 승인 로그 SHA-256 c1964246bf805577debfa8855139c17b0b94416987f38d9f435681dd976bbd14.

실제 Agent 승인 모달, 외부 모델·공급자·키, 출시 메뉴 변경, HWP·복합 문서 및 전체 Cargo는 이번 범위 밖이다.
