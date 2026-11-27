# NR-21 R10 · 공용 모델 포트 진입 전 승인 검사

기준 `2d1a2119749a66e2b5860abf944375476dea7a60`. 원래 R10 구조 조건과 기존 [네이티브 감사](nr-21-r10-completion-audit-4a9c0fdbc.md)를 아래 근거와 대조했다.

| 조건 | 기존 제품 경계와 근거 |
| --- | --- |
| 문서별 반복 한도와 늦은 취소 | `ModelJob`의 후속 호출은 문서 범위와 한 번 쓰는 승인에 결속된다. [G086 반복 완료 대조](nr-21-g086-completion-audit.md) |
| 다른 문서·업무와 한 번 적용 | `ModelSession`이 완료 슬롯을 소비하고 최종 편집 승인은 문서 ID·버전·선택을 확인한다. [R10 완료 대조](nr-21-r10-completion-audit-4a9c0fdbc.md) |
| 부분 실패와 별도 기록 동의 | 54차에서 편집 뒤 요약 잠금 충돌, 정상 기록, 읽기 재계획 표적이 통과했다. 저장은 편집 승인과 분리되며 쓰기 완료는 재계획하지 않는다. [요약 쓰기 잠금 근거](nr-21-n032-r10-activity-writer-busy.md) |
| 공급자 독립 조립 | 주입 가능한 `ProviderPort`는 프롬프트·모델·동의·승인된 참고 DTO를 받는다. 구조화 실행과 반복 후보의 일부는 여전히 구체 OpenAI 어댑터를 선택한다. 범용 실행 파사드 전체는 열린 구조 조건이다. [컨텍스트 계약](nr-21-r10-agent-context-boundary.md) |

공용 텍스트 워커 `ModelJob::spawn_with`는 다른 모델의 동의도 포트에 넘겼다. 기본 어댑터는 전송 전에 자체 검증하지만 주입된 포트가 그 검증을 구현한다는 보장은 없었다. 이제 워커가 승인과 모델 선택의 완전한 일치를 검사하고 실패 시 `ConsentRequired`로 종료한다. 일반 텍스트와 참고자료 분기에 공통으로 적용되며 어댑터의 기존 검증도 유지한다.

## 오프라인 exact 표적

```powershell
$targets = @(
  'model_job::tests::r10_generation_rejects_foreign_consent_before_entering_provider_port',
  'model_job::tests::generation_runs_off_the_window_thread_with_only_the_approved_prompt'
)
foreach ($test in $targets) {
  cargo test --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native -- $test --exact
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
```

합성 포트는 진입하면 정상 결과를 반환한다. 따라서 같은 제공자의 다른 모델 또는 이름이 같은 다른 제공자의 동의가 넘어가면 신규 검사가 실패한다. 정상 동의 대조는 동일 포트를 호출하며 원격 접속은 없다. 이 기준에서 `git diff --check`를 통과했다. #17과 순서를 분리해 Rust 컴파일 및 테스트는 실행하지 않았다.
