# A041 쪽 감추기 테스트 전용 wire

기준 ed408191. 앱 테스트가 문서·현재 쪽·여섯 플래그를 캡처한 뒤 로컬 JSON 응답으로 단일 set_page_hide 호출의 정수 슬롯 0만 승인 후보로 만든다. 좌표와 문서 지정, 플래그 삽입, 잘못된 슬롯 타입·값, 중복 키·호출, 빈 호출 및 다른 도구 이름을 거절한다. 동일한 정상 응답도 다른 문서 또는 오래된 쪽·리비전에서는 승인 후보를 만들지 못한다. 응답 해석 후에도 명시 편집 승인이 필요하다.

고정 엔진 51a97fdb577378f1, Windows GNU 캐시, 폐기 프로필과 비활성 데스크톱을 사용했다. build/rhwp-wrap/a041-wire의 editor.exe에서 다음 표적을 별도 프로세스로 실행했다.

    editor.exe synthetic_agent_page_hide_requires_current_local_approval --nocapture --test-threads=1
    editor.exe native_page_hide_menu_uses_current_hwpx_page --nocapture --test-threads=1

2건 통과, 실패 0건. 합성 wire 로그 SHA-256 a229834bac2267814d6919d56c3bbafd40cf5ccafa4856e716321c3cfdf939ed. 기존 HWPX 사본·원본·Undo 계약도 같은 표적에서 재확인했다. 실제 HTTP·공급자·모델 및 출시 Agent 메뉴는 범위 밖이다.
