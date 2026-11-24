# A043 HWPX 줄 번호 합성 내부 검토

기준은 `a9741abaf109d03f29804e6949d8295a74478a87`이다. 테스트 전용 `agent_review::line_number_tests`에서 두 일반 본문 구역 중 첫 구역 하나를 대상으로 검토 전후 설정 문자열, 편집기·문서 버전·구역 캡처와 명시 승인 소비를 확인했다. 기존 Agent 사전 검사의 HWPX 임시 사본 저장·재열기 경로를 그대로 호출했다.

승인 취소, 다른 편집기·구역·리비전 거절, 승인 후 사본 재열기, 이웃 구역 설정 유지와 단일 Undo를 확인했다. Undo 후 전체 HWPX 직렬화 바이트와 원래 디스크 파일을 각각 기준과 대조했다.

Windows GNU Rust 1.93.1, 준비 엔진 `51a97fdb577378f1` 및 오프라인 캐시로 테스트 바이너리를 만들고, 폐기 프로필에서 `editor.exe a043_synthetic_line_number_review_checks_context_and_reopens_copy --nocapture --test-threads=1`을 실행했다. 1건 통과, 실패 0건. `build/rhwp-wrap/a043/test.log` SHA-256은 `a945cd3a970e341ef8e8e082fd539f4953248dbf1f4fb5079dd558b41ab5347c`이다.

검토 문자열을 테스트에서 직접 확인했다. 실제 모달, 출시 메뉴, 공급자 호출, HWP와 복합 구역은 이 검증 범위 밖이다.
