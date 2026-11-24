# NR-26 837175fd 매크로·1단·스타일과 텍스트 사본

작업 17 · NR-08/NR-26 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

기준은 `837175fd8ee0c9d0930acd983ae54bdb776379d3`다. Git 아카이브의 커밋 ID와 SHA-256 `6163cf45da7f378c66cf8ca8d155555254f029254caae53a07943fcd5a6846d1`을 확인했다. 고정 엔진과 오프라인 캐시를 사용했다.

## 격리 Win32

별도 비활성 데스크톱에서 자식 4개가 모두 종료 코드 0으로 통과했다.

- 본문 반복 치환은 HWP·HWPX에서 실제 입력·확인 모달을 열었다. 취소는 리비전을 유지했고, 승인 한 번으로 두 곳을 치환했다. 사본 재열기, Undo와 원본 바이트를 확인했다.
- 2단에서 1단으로 복귀할 때 양형식의 조판·본문·이웃 구역·캐럿, Undo·Redo와 저장 사본 재열기를 확인했다.
- 스타일 생성은 HWP와 HWPX를 각각 원본으로 열어 취소, 잘못된 이름과 중복 거절, 정의 한 건 생성, 직접 서식과 기존 스타일 유지, 저장·재열기, Undo·Redo를 확인했다.

`build/task17/837175fd/results/agent-children.json`의 SHA-256은 `ec1d127ddb95eff173d21fc4ba6b17979dc342f9c7b7fc85828cb1b61ab86b83`이며 자식별 로그 해시를 포함한다. 구역 매크로의 양형식 라이브러리 검사도 1건 통과했다. 실제 Win32 매크로 검수는 본문 반복 치환을 실행했다. 표 셀과 구역 매크로 라이브러리의 Win32 승인·취소는 이번에 실행하지 않았다.

## DOCX·PDF 사본

정확한 기준 CLI로 검토 보고서의 손실과 승인 해시를 읽었다. 명시 승인 플래그가 없거나 승인 해시가 오래된 경우 양쪽 모두 사본이 생기지 않았다. 기존 대상의 표식 바이트를 보존했다. 같은 신규 대상에 대한 CLI 프로세스 두 개를 시작했을 때 DOCX·PDF 각각 하나만 성공했다. 성공한 HWPX를 CLI로 재열었으며 읽기 전후의 사본과 원본 해시를 대조했다. 결과와 사례별 로그는 `build/task17/837175fd/office`에 있다.

두 형식의 경합 종료 코드는 각각 `[1, 0]`이었다. DOCX의 실패 프로세스는 `TargetExists`, PDF의 실패 프로세스는 `ExternalChange`를 반환했다. DOCX 사본은 1쪽, PDF 사본은 2쪽이었다. `office-copies.json` SHA-256은 `cc32e02386fc1d7d37aff74a3001ba4d71b8d570743349852b59916395e24c98`이다. 이 CLI 재열기는 형식과 쪽 수를 확인했다.

## 재현

`$rustToolchain`, `$mingwBin`, `$pdfToText`는 기존 고정 도구의 경로다. `source`는 Git 아카이브를 푼 디렉터리다. [고정 도구 준비](nr-26-af6a8b3a-openai-pdf-checkpoint.md#재현)

```powershell
$root = 'build/task17/837175fd'
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/exact" -IsolatedDesktopTests
& ./scripts/New-NativeAgentVerificationSource.ps1 -SourceDirectory "$root/source" `
  -OutputDirectory "$root/macro-source" -MacroStyle
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/macro-source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/macro-build-verified" `
  -ExistingCheckpointBuild "$root/exact" -IsolatedDesktopTests
& ./scripts/Verify-NativeAgentChildren.ps1 -TestExecutable "$root/macro-build-verified/editor-app-tests.exe" `
  -OutputDirectory "$root/results" -MacroStyle
& ./scripts/Verify-NativeOfficeCopies.ps1 -Cli "$root/exact/jueony-doc.exe" `
  -PdfFixture build/task17/af6a8b3a/synthetic-two-pages.pdf -PdfToText $pdfToText `
  -OutputDirectory "$root/office"
& "$root/exact/editor-lib-tests.exe" macro_replay:: --test-threads=1
```

한글 2024, 외부 실계정, 실제 두벌식·화면 읽기, 물리 장치·인쇄와 최종 출시는 환경 응답 대기로 `NOT_RUN`이다.
