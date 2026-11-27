# NR-21 N031 · 로컬 읽기 완료 신호 직전 취소

기준 `519325c2536ebd9e82a1f130c2816401310aff9a`. 61차는 양형식의 누적 4,000 스칼라와 명시 503 재계획, 62차는 로컬 조회 8회 뒤 최종 확인 및 호환 요청 출력 상한을 통과했다. 63차의 구역 불일치 시료는 거절됐고 64차에서 승인 구역으로 고친 정규 메뉴가 통과했다. 8회는 로컬 조회 실행기 예산이다. 정규 로컬 시드 메뉴는 주소 요청 뒤 승인된 한 문단의 후속 요청만 허용한다. [61차](nr-26-batch61-windows.md), [62차](nr-26-batch62-windows.md), [63차](nr-26-batch63-windows.md), [64차](nr-26-batch64-windows.md)

추가 회귀는 정규 메뉴에서 별도 승인한 문단 응답을 합성 localhost에서 모두 받아 워커가 끝난 뒤, 완료 타이머를 처리하기 전에 실제 취소 확인을 승인한다. 동일 완료 메시지 두 번에 응답·저장 창, 문단 읽기 증거, 후속 요청이 없어야 한다. 같은 시료의 정상 대조는 문단 읽기 증거가 생긴다. 원본·문서 개정·업무 기록은 보존한다. 제품 코드는 변경하지 않았다.

```powershell
& $testExe --exact window::window_model_agent_test::window_local_chat_test::n030_seed_menu_sends_only_active_section_addresses_to_reviewed_loopback --include-ignored --test-threads=1 --nocapture
```

`git diff --check`를 통과했다. 새 Cargo·링크·HWND 실행과 실제 제공자 검증은 수행하지 않았다.
