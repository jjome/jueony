# NR-21 두 업무 참고 폴더 인수인계 · 21차 고정 EXE

기준 `f5cb128beed529dc2f2a230a99f53aea48bafe38`. 257패치 21차 격리 EXE를 읽기 전용으로 사용했다. 전후 SHA-256 `B9FA8F235A8624BAB863710209AABB5C5CAEB54977D1F8C56B27F0F6CA0F442C`. 같은 HWND 시험 EXE가 실행 중이지 않은 순번에 각각 새 폐기 프로필과 별도 프로세스로 실행했다. 새 Rust 빌드·GUI 링크나 외부 모델은 사용하지 않았다. 정확한 인자는 `build/reference-handoff/*-command.json`에 있다.

| 정확한 등록명 | 결과 | stdout SHA-256 |
| --- | --- | --- |
| `workspace_dialog::tests::linked_folder_relink_preserves_root_and_rejects_old_citation` | 통과. 같은 루트 ID로 재연결, 오래된 인용 거절, 이웃/다른 업무의 등록 보존, 원본 바이트 유지 | `6FF6DD7D4343E77EF0BBE8126E4D658B0DB1DEE70590D4996B698617275C1866` |
| `workspace_dialog::tests::work_root_modal_selects_displays_and_detaches_real_folder` | 통과. 실제 폴더 선택창에서 작업 루트 지정·해제, 이웃 업무 작업 루트 및 독립 참고 폴더 등록 보존 | `1E22354981265CF3797B4F11031F251E974D9175A64D5519C2914A8595ED7FE8` |
| `window::window_model_agent_test::reference_evidence_test::native_linked_reference_refresh_dispatch` | 실패. 종료 101, `window_reference_evidence_test.rs:287`에서 방문 기대 2, 실제 1. 새 폐기 프로필로 재실행해 같은 실패 | `EB3C3BA0B07E658F7368173A00C3F3443E3A31B8249D1EB34CC02BB733E1D01C` |

참고 갱신 표적은 방문 수 단언에서 중단됐다. 이후의 작업 슬롯과 합성 전송 무발생 단언은 실행되지 않았다. 이 로그만으로 조회 결과 미표시와 드라이버 타이밍 중 어느 쪽인지 판정할 수 없다. 최초 stderr `7546F5EE9E6D1530AA3DAF999F5805508A70DD7821D6B076F432CA6D1A7FE6C9`, 재실행 stderr `B839588FAE6515D27F665C50BA9EE9364FD6EA1AEA1EBFFCB0EB10D17A2E0AA7`. 원시 실행 로그 `build/reference-handoff/run.log` SHA-256 `2F9EC595F978B8D8FA23AA8580D03451DF7222C081B8EDB060CFB952F2BCE734`.

## 통합 흐름 후보

두 번째 통과 표적은 작업 루트 해제까지 검증한다. 같은 참고 폴더의 재연결 뒤 그 등록을 해제하고 새 인용을 폐기하는 결합 경계는 별개다. 첫 표적에 새 위치로 발급한 인용의 읽기, 해제 거절과 명시 확인, 재열기 후 해당 참고 등록·인용 무효, 두 업무 간 상대 루트 ID 사용 거절, 이웃 원본과 등록 보존을 추가했다. 기존 폴더 브라우저의 `DETACH_ROOT` 명령을 사용한다. 제품 코드는 수정하지 않았다.

후속 22차 조율 링크에서는 최신 후보 시험 EXE에 다음 정확 명령을 적용한다. 구 EXE에서는 이번 추가 단언을 실행할 수 없다.

```powershell
& $testExe --exact workspace_dialog::tests::linked_folder_relink_preserves_root_and_rejects_old_citation --include-ignored --nocapture --test-threads=1
```

추가 후보의 `git diff --check`는 통과했다. 컴파일과 HWND 실행은 대기 중이다. 구 EXE의 참고 갱신 실패는 별도 조사 상태다.
