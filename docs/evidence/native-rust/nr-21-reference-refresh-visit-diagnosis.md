# NR-21 참고 문서 갱신 visit 1/2 진단

기준 `f5cb128beed529dc2f2a230a99f53aea48bafe38`. 재연결·해제 후보 `30c4be2f9`와 별도 브랜치다. 21차 고정 EXE SHA-256 `B9FA8F235A8624BAB863710209AABB5C5CAEB54977D1F8C56B27F0F6CA0F442C`에서 실패 표적은 폐기 프로필 두 개에서 각각 1/2로 종료했다. 같은 EXE에서 비동기 게시를 기다리는 인접 통제 표적 `native_three_source_auto_refresh_keeps_order_and_recovers_from_budget_stop`은 1건 통과했다. 통제는 원래 단일 HWPX 경로의 수정 후 성공을 입증하지 않는다.

## 멈춘 경계

첫 방문은 “연결된 참고 문서 선택”이다. 두 번째는 인용 검색·선택과 갱신이 끝난 뒤에만 센다. 원래 단일 HWPX 드라이버는 검색 명령을 보내자마자 행 수를 읽고, 행이 아직 없으면 창을 닫는다. 반면 기준의 `reference_selection_dialog`는 `PendingSearch`를 띄운 뒤 완료를 별도로 소비해 행을 게시한다. 원래 시험에는 이 첫 대기가 없고, 늦은 인용 거절 뒤 두 번째 검색도 즉시 검사했다. 소스상 첫 검색 완료 대기가 우선 누락됐다. 기존 EXE의 출력에는 어느 내부 단언에서 창을 닫았는지 나타나지 않으므로, 원본 쓰기 성공이나 실패가 관측됐다고 판단할 수 없다.

작업자는 문서 ID와 SHA-256으로 재확인한 파일 핸들을 `PreparedSearch`에 전달한다. UI 완료 처리에서는 검증된 행을 게시한 직후 가드를 해제한다. 새 드라이버는 게시된 정상 행을 다음 타이머 메시지에서 관찰한 뒤 파일을 교체한다. 파일 교체가 실패하거나 이전 인용이 무효화되지 않으면 진단을 남긴다. 이후 `REPLACED`로 재검색하고 비동기 완료를 다시 기다린 뒤 정확한 위치와 미리보기 값을 검사한다. 최종 취소 후 작업 및 편집 승인 슬롯 없음, 합성 전송 채널 수신 없음, 교체된 파일 바이트 보존을 확인한다. 제품 검색·파일 핸들 코드는 수정하지 않았다.

## 정확 표적과 로그

```powershell
& $testExe --exact window::window_model_agent_test::reference_evidence_test::native_linked_reference_refresh_dispatch --include-ignored --nocapture --test-threads=1
& $batch21Exe --exact window::window_model_agent_test::reference_evidence_test::native_three_source_auto_refresh_keeps_order_and_recovers_from_budget_stop --include-ignored --nocapture --test-threads=1
```

- 구 EXE 실패 재실행 stderr SHA-256 `B839588FAE6515D27F665C50BA9EE9364FD6EA1AEA1EBFFCB0EB10D17A2E0AA7` (`build/reference-handoff/refresh-rerun`).
- 구 EXE 통제 stdout SHA-256 `DA7A0611A0BBD3EEE4F7C3DCFBB7CEA827CEF3857B254A61EBF0B78269E9E253` (`build/reference-handoff/async-control`).

새 후보는 `git diff --check` 통과. 22차 큰 링크 순번을 위해 새 컴파일·런타임은 보류했다. 다음 실행에서는 “stale selection rejected, waiting for REPLACED search”와 최종 성공을 함께 확인한다. 실제 모델과 실사용 문서·프로필을 사용하지 않았다.
