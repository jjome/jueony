# NR-21 R10 · 읽기 제안 포트의 호출 전 동의

기준 `948872aed91979acb6fa3598857facfb7e7dd2a2`. 56차는 일반·참고자료 워커의 포트 진입 전 동의를, 57차는 텍스트·읽기 제안 응답의 모델 일치를 확인했다. 60차는 N032의 적용 뒤 Save As·재열기와 중복 완료 거절, 기록 잠금 및 읽기 재계획을 통과했다. [56차](nr-26-batch56-windows.md), [57차](nr-26-batch57-windows.md), [60차](nr-26-batch60-windows.md)

활성 N032 메뉴는 기존 `ProviderPort`를 `spawn_read_suggestion_with`에 넘긴다. 기본 어댑터는 동의를 검사하지만, 주입 포트에서는 워커 자체가 정확한 모델·공급자 동의를 보장하지 않았다. 기존 `NetworkConsent::permits`를 이 경계에도 적용한다. 불일치는 포트 호출 없이 기존 `ReadSuggestion` 결과 안에서 `ConsentRequired`가 되며, 읽기 전용 결과·탭 결속·재계획 표식을 유지한다. 503에서만 재계획하는 동작과 편집 승인·적용 로직은 변경하지 않았다.

메모리 포트 표적은 같은 공급자의 다른 모델과 이름이 같은 다른 공급자를 최초 읽기·재계획에서 각각 거절한다. 해당 포트에 잘못 진입하면 정상 응답을 반환하므로 단언이 실패한다. 기존 양성 읽기·탭 가드가 대조군이다.

```powershell
& $testExe --exact model_job::tests::r10_read_suggestion_rejects_foreign_consent_before_entering_provider_port
& $testExe --exact model_job::tests::read_suggestion_uses_the_typed_port_and_retains_the_tab_guard
```

`git diff --check`를 통과했다. QA 슬롯·Cargo·링크·HWND·실제 제공자는 사용하지 않았다. 다른 구조화·반복 경로의 구체 어댑터 선택까지 일반화하는 범위는 이 후보에 포함되지 않는다.

## 163차 구조화 재작성과 반복 후보 승인

공용 모델 작업자는 정확한 공급자·모델로 승인된 요청을 원격 포트 콜백에 전달한다. 구조화 재작성과 단일·제한 반복 후보의 주입 콜백은 같은 공급자의 다른 모델과 이름이 같은 다른 공급자의 동의를 거절한다. 후보 응답이 선택한 모델과 다르면 해당 텍스트와 토큰 집계가 노출되지 않고 후속 요청도 실행되지 않는다. 기존 N032 읽기 전용 결과의 재계획 표식과 탭 결속을 유지했다.

정규 264의 R10 주입 표적 2건, 실제 창의 N032 읽기·재계획 2건과 G086 단일·제한 반복 2건이 각각 실제 1건, 종료 0이었다. 응답은 로컬 합성으로 검증했다. 통합 `model_job.rs`가 실행 소스와 일치했다. 같은 봉인 EXE의 파일 선택 표적 3건도 통과했다.

봉인 EXE SHA-256 `0e13a63acb8e4d289e3bc0ffe7f508bb0916c366c15fddc6a7de15064acb4ad2`, 결과 SHA-256 `1bfc2f9b0fd2b62c4c377242ded9b64f57a3029e70b0bf0e3a8535c0a09629ff`. 원시 `build/nr26/preserved-batch163-r10-n043`.
