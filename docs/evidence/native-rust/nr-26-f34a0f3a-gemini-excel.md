# NR-26 f34a0f3a Gemini·Excel 및 모델 회귀

작업 17 · NR-08/NR-26 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

고정 앱 기준은 `f34a0f3ac532ec753e80d2ddc97a5ca3eb310e24`다. Git 아카이브에서 커밋 ID를 확인했다. 아카이브 SHA-256은 `8d7af73c4aa22ff7de0860d6fc26eb116d20bb35ea1b1f8a661a7ca2c0b12fcc`다. 고정 엔진과 잠금 버전의 오프라인 빌드 캐시를 재사용했다. 앱 테스트용 사본에서 비활성 데스크톱에 연결하고 Excel 소유 창의 대화상자를 타이머로 구동한다. OpenAI·Claude의 기존 루프백 테스트는 그대로 실행한다.

## Gemini와 Excel

- Gemini 일반 요청은 정확한 모델 경로, 질문·생성 한도, 일반 응답과 원본 바이트를 확인했다. 도구 요청은 선택한 본문, 허용 함수와 슬롯 스키마를 확인했다. 거절, 잘린 응답, 잘못된 슬롯, 승인 후 취소, 오래된 문서 버전, 승인 적용·Undo에서 합성 원본 바이트를 대조했다. `results/gemini-wire.log`
- Excel 승인 화면에는 `현행!B1`의 선택한 값만 표시됐다. 숨김·매우 숨김 시트, 이전 시트, 미선택 값은 제외됐다. 승인된 경우에만 합성 작업자가 실행됐고 취소, 채팅 전환, 모델 변경, 파일 교체, 잘못된 워크북은 전송되지 않았다. 의도적인 파일 교체를 포함해 각 사례의 예상 바이트를 확인했다. 정확한 라이브러리 회귀는 숨김·매우 숨김 시트를 직접 인용할 수 없으며 승인된 셀 하나만 허용됨을 확인했다. `results/excel-reference.log`, `model-runtime.log`

## OpenAI·Claude 회귀

OpenAI·Claude의 기존 WinHTTP 도구 루프백과 채팅 모델 메뉴를 같은 기준에서 재실행했다. Gemini·Excel을 포함한 자식 5개 모두 종료 코드 0이었다. `results/agent-children.json`의 SHA-256은 `9152842c123b627ac276193e87edf2234041b79e0d217cf09712a4dda9845e34`이며 자식별 로그 해시가 포함되어 있다. 정확한 소스의 기본 모델 런타임 검사는 32건 통과, 15건 무시, 0건 실패였다.

추가 WinHTTP 루프백에서는 승인 인용의 사용자 데이터 블록 분리, 다른 모델·공급자의 인용 전송 차단, Gemini·OpenAI·Claude 응답을 확인했다. 묶음 실행 두 번에서 대용량 OpenAI 응답 검사가 예상한 `ResponseTooLarge` 대신 `TimedOut`을 반환했다. 두 실행 모두 11건 통과, 1건 실패였다. 같은 바이너리에서 해당 검사만 실행하면 통과했다. 묶음 실패 원인은 확인을 기다린다. `model-runtime-loopback.log`, `model-runtime-loopback-retry.log`, `oversized-retry.log`

## 재현

`$rustToolchain`과 `$mingwBin`은 고정 도구 경로다. `source`에 검증한 아카이브를 푼다. [아카이브와 고정 도구 준비](nr-26-af6a8b3a-openai-pdf-checkpoint.md#재현)

```powershell
$root = 'build/task17/f34a0f3a'
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/exact" `
  -IsolatedDesktopTests -ModelLoopbackTests
& ./scripts/New-NativeAgentVerificationSource.ps1 -SourceDirectory "$root/source" `
  -OutputDirectory "$root/gemini-excel-source" -GeminiExcel
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/gemini-excel-source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/gemini-excel-build" `
  -ExistingCheckpointBuild "$root/exact" -IsolatedDesktopTests -ModelLoopbackTests
& ./scripts/Verify-NativeAgentChildren.ps1 `
  -TestExecutable "$root/gemini-excel-build/editor-app-tests.exe" `
  -OutputDirectory "$root/results" -GeminiExcel
& "$root/exact/editor-lib-tests.exe" model_runtime:: --test-threads=1
& "$root/exact/editor-lib-tests.exe" model_runtime::tests:: --ignored --skip hyperclova --test-threads=1
```

## 실환경 상태

한글 2024 설치·사용 환경은 답변 대기다. 한글 상호 편집, 외부 실계정, 실제 두벌식·화면 읽기, 물리 장치·인쇄와 최종 출시 검수는 `NOT_RUN`이다.
