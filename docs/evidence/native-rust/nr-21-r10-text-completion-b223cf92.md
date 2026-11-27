# NR-21 R10 · 공용 텍스트 완료의 공급자 경계

기준 `b223cf92fa115441069b32af46faae567b9b2312`. 일반 텍스트와 참고자료는 `ModelJob::spawn_with`에서 주입형 `ProviderPort`를 사용한다. 읽기 제안은 같은 포트를 쓰면서 탭 무효화와 재계획 표식을 담은 `ReadSuggestion`으로 결과를 감싼다. 두 경로는 같은 워커의 실행과 취소 수명을 공유한다. 로컬 호환 경로는 자격증명 없는 별도 연결 및 승인 검사를 사용하고, 구조화 편집·후보 반복에는 구체 어댑터를 선택하는 경계가 남는다.

공용 포트의 반환 타입에는 모델 선택이 들어 있다. 기존 텍스트와 읽기 제안은 포트가 반환한 선택을 그대로 완료에 전달했다. 후보는 두 경로 모두 요청한 선택과 같은 완료만 통과시키고, 다른 선택은 `InvalidResponse`로 처리한다. 읽기 제안은 탭 검사와 재계획 표식을 유지한다. 공급자 선택 UI, 구조화 도구, 로컬 연결, 승인 및 취소 수명은 수정하지 않았다.

## 오프라인 exact 표적

```powershell
$targets = @(
  'model_job::tests::r10_text_completion_rejects_a_different_provider_selection',
  'model_job::tests::generation_runs_off_the_window_thread_with_only_the_approved_prompt',
  'model_job::tests::read_suggestion_uses_the_typed_port_and_retains_the_tab_guard'
)
foreach ($test in $targets) {
  cargo test --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native -- $test --exact
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
```

신규 표적은 이름이 같은 다른 공급자의 성공 결과를 메모리 포트로 반환한다. 일반 텍스트 오류와 읽기 제안 내부 오류, 재계획 표식·탭 결속을 대조한다. 기존 두 표적은 정상 응답과 탭 무효화 대조군이다. 이 후보에서 `git diff --check`를 통과했다. #17과 순서를 분리해 Rust 컴파일 및 실행은 보류했다. 외부 연결과 실제 계정은 사용하지 않았다.
