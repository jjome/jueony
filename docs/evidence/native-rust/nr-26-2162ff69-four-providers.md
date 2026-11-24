# NR-26 2162ff69 네 공급자와 혼합 인용 격리 검수

작업 17 · NR-08/NR-26 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

고정 기준은 `2162ff699bd6ea07cce5a1a0f4fba0f470a675a4`다. Git 아카이브에서 커밋 ID를 확인했다. 아카이브 SHA-256은 `0b1da581b7c44d7654ec08dc74549d73fe95750fff6b5895ae1e25d2de0032a2`다. 고정 엔진 및 오프라인 캐시를 사용했다.

## OpenAI 전송 오류와 네 공급자 인용 경계

정확한 소스에서 빌드한 동일 라이브러리 테스트 실행 파일을 세 번 실행했다. 각 프로세스가 정확히 한 테스트를 실행했고 모두 종료 코드 0이었다.

- 한도를 1바이트 넘긴 응답을 실제로 보내면 `ResponseTooLarge`를 반환했다.
- 같은 크기를 헤더로 알리고 본문 1바이트 뒤 전송을 멈추면 `TimedOut`을 반환했다. 소켓 해제도 확인했다.
- 네 공급자에서 승인 인용은 질문과 분리된 사용자 데이터 블록으로 전송됐다.

`build/task17/2162ff69/exact-results.json`에 동일 실행 파일과 개별 로그의 SHA-256이 있다. 결과 파일의 SHA-256은 `918fc50771ea2e3edb172f482705619f1e08671279dcc023d1925db2e9c2c14b`다.

## 격리 Win32 결과

같은 앱 검수 바이너리에서 OpenAI·Claude·Gemini·HyperCLOVA 루프백과 채팅 모델 메뉴, 혼합 인용을 각각 자식 프로세스로 실행했다. 6개 모두 종료 코드 0이었다. 공급자별 도구 검토 승인·취소와 적용·Undo를 검사했다. 혼합 PDF·DOCX·XLSX에서는 통합 순위와 정확한 출처·발췌 한 건의 루프백 JSON을 대조했다. 취소, 타 채팅·업무 전환과 원본 교체는 전송을 막았다. 원본은 고의 교체 사례만 예상 교체 바이트로 확인했다.

`build/task17/2162ff69/results/agent-children.json`에 앱 바이너리와 자식별 로그 SHA-256이 있다. 결과 파일의 SHA-256은 `5450dca72877d1cde06d402c038704c63bc18084a255c2eb6d750f81c714f30e`다. 기존 Poppler 실행 파일의 SHA-256은 `1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f`로 전후 동일했다.

## 재현

`$rustToolchain`, `$mingwBin`, `$pdfToText`는 기존 고정 도구의 경로다. `source`는 정확한 커밋의 아카이브를 푼 디렉터리다. [고정 도구와 아카이브 준비](nr-26-af6a8b3a-openai-pdf-checkpoint.md#재현)

```powershell
$root = 'build/task17/2162ff69'
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/exact" `
  -IsolatedDesktopTests -ModelLoopbackTests
& ./scripts/New-NativeAgentVerificationSource.ps1 -SourceDirectory "$root/source" `
  -OutputDirectory "$root/four-source" -FourProviders
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/four-source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/four-build" `
  -ExistingCheckpointBuild "$root/exact" -IsolatedDesktopTests -ModelLoopbackTests
& ./scripts/Verify-NativeAgentChildren.ps1 `
  -TestExecutable "$root/four-build/editor-app-tests.exe" `
  -OutputDirectory "$root/results" -FourProviders -PdfToText $pdfToText

$lib = "$root/exact/editor-lib-tests.exe"
foreach ($test in 'oversized_response_is_stopped_at_the_transport_boundary',
    'advertised_large_response_that_stalls_before_the_limit_times_out',
    'approved_citation_stays_in_a_separate_user_data_block_at_all_four_providers') {
    & $lib --ignored --exact "model_runtime::tests::$test" --test-threads=1 --nocapture
    if ($LASTEXITCODE) { throw "$test failed" }
}
```

## 이전 기준과 실환경 상태

`f34a0f3a` 대용량 응답의 묶음 두 번 실패와 단독 실행 통과는 이전 기록에 남겼다. 한글 2024 상호 편집, 외부 실계정, 실제 두벌식·화면 읽기, 물리 장치·인쇄 및 최종 출시는 환경 응답 대기로 `NOT_RUN`이다. [이전 루프백 결과](nr-26-f34a0f3a-gemini-excel.md)
