# A049 / N008 내부 Agent 승인

기준 f2734e6de57a2dc97aa5427df538c9be3c9c6331. 기존 고정 rhwp 캐시를 링크하고 Rust 1.93.1 오프라인 도구로 Windows 래퍼 및 앱 검사를 빌드했다. 현재 셀·쪽·다음 표 주소와 기존 편집기/버전/소스 seal, 기존 읽기 전용 호환 검사, 복제본 저장·재열기 사전 검사, PendingDocumentEdit 승인 대기열 및 별도의 승인 타입을 사용한다. 일반 외부 provider의 명령이나 메뉴는 추가하지 않았다.

기준에 UserStyleShortcuts와 ReadSelection이 1637을 공유해 Windows 테스트 빌드가 E0081로 실패했다(a049-agent-baseline-id.log). 임시 검증에서만 ReadSelection과 ID 검사의 대응 수치를 1799로 바꿔 build/rhwp-wrap/g098/run-a049-agent-compat.ps1의 테스트 바이너리를 작성했다. 이후 메뉴 파일을 원복했고 커밋에 포함하지 않았다.

a049-agent-final.log 기준 2건 통과. 동일 바이트의 다른 편집기 seal을 거절했다. 격리 HWND에서는 실제 수동 A049 메뉴가 동작했고 내부 승인 컨트롤러에 합성 결정(취소/승인)을 전달했다. 셀 이동 후 대기열 적용은 무변경, 정상 승인 적용은 한 리비전 증가, HWPX 사본 재열기 후 이동 셀 문자, Ctrl+Z 한 번으로 두 표 복원을 확인했다. 실제 Agent 확인 모달, 외부 provider, 한컴 2024 및 ID 충돌을 포함한 기준 그대로의 Windows 테스트 성공은 미검증이다.
