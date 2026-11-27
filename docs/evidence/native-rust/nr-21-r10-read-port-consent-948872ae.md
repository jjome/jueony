# NR-21 R10 · 읽기 제안 포트의 호출 전 동의

기준 `948872aed91979acb6fa3598857facfb7e7dd2a2`. 56차는 일반·참고자료 워커의 포트 진입 전 동의를, 57차는 텍스트·읽기 제안 응답의 모델 일치를 확인했다. 60차는 N032의 적용 뒤 Save As·재열기와 중복 완료 거절, 기록 잠금 및 읽기 재계획을 통과했다. [56차](nr-26-batch56-windows.md), [57차](nr-26-batch57-windows.md), [60차](nr-26-batch60-windows.md)

활성 N032 메뉴는 기존 `ProviderPort`를 `spawn_read_suggestion_with`에 넘긴다. 기본 어댑터는 동의를 검사하지만, 주입 포트에서는 워커 자체가 정확한 모델·공급자 동의를 보장하지 않았다. 기존 `NetworkConsent::permits`를 이 경계에도 적용한다. 불일치는 포트 호출 없이 기존 `ReadSuggestion` 결과 안에서 `ConsentRequired`가 되며, 읽기 전용 결과·탭 결속·재계획 표식을 유지한다. 503에서만 재계획하는 동작과 편집 승인·적용 로직은 변경하지 않았다.

메모리 포트 표적은 같은 공급자의 다른 모델과 이름이 같은 다른 공급자를 최초 읽기·재계획에서 각각 거절한다. 해당 포트에 잘못 진입하면 정상 응답을 반환하므로 단언이 실패한다. 기존 양성 읽기·탭 가드가 대조군이다.

```powershell
& $testExe --exact model_job::tests::r10_read_suggestion_rejects_foreign_consent_before_entering_provider_port
& $testExe --exact model_job::tests::read_suggestion_uses_the_typed_port_and_retains_the_tab_guard
```

`git diff --check`를 통과했다. QA 슬롯·Cargo·링크·HWND·실제 제공자는 사용하지 않았다. 다른 구조화·반복 경로의 구체 어댑터 선택까지 일반화하는 범위는 이 후보에 포함되지 않는다.
