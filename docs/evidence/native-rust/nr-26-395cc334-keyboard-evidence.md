# NR-26 395cc334 문단 경계 선택과 인용 검수

작업 17 · NR-08/NR-26 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

고정 앱 기준은 `395cc334ab9f2d84295ac3d4d56a1f52195ed580`이며 Git 아카이브에서 확인했다. 아카이브 SHA-256은 `311f95d4981a722daff044db6658f3a00a795e3c32d04409db9e0d21c712c8ff`다. 고정 엔진과 기존 오프라인 빌드 캐시를 사용했다. 검수용 소스 사본에서만 데스크톱 연결, 모달 타이머, 편집 사본 재열기를 적용했다.

## 문단 경계 선택

합성 HWP·HWPX에서 실제 Win32 창에 Shift+화살표 메시지를 보냈다. 여러 문단에 걸친 역방향 UTF-16 선택, 문서 시작에서의 범위 제한과 앵커 유지, Delete 한 번과 Undo 한 번으로 원래 문단이 돌아오는 것을 확인했다. 캡처·포커스 상실 동안 선택 유지, 잘못된 붙여넣기 거절, 직접 붙여넣기와 삭제 후 붙여넣기의 별도 Undo도 통과했다. 저장 결과는 원본과 분리해 재열었고 원본 바이트를 대조했다. `build/task17/395cc334/results/keyboard-span.log`

## 재현

격리 자식 3개가 모두 종료 코드 0으로 통과했다. `build/task17/395cc334/results/agent-children.json`의 SHA-256은 `fd3e4c618cf3817754ab59e72ccd35c98e10255f20ae6483e0a5c485decee6e1`이며 자식별 로그 해시를 포함한다.

### 공급자 미디어와 판본·근거

OpenAI·Claude·Gemini·HyperCLOVA 각 루프백에서 JSON처럼 보이는 본문을 `text/html`로 보내면 거절했다. HTTP 503과 잘린 JSON도 검사했으며, OpenAI 이외 세 공급자는 응답 크기 한도도 확인했다. 오류 뒤 합성 문서와 승인된 채팅 스코프가 유지됐고 편집 또는 Undo 항목이 생기지 않았다.

판본 검사는 합성 PDF·DOCX·XLSX의 충돌한 세 금액을 검색했다. 선택 없는 충돌, 무결과 검색, 충분한 근거를 고르지 않은 경우 전송이 없었다. 명시 선택한 각 판본은 해당 주소와 발췌만 OpenAI 루프백 JSON에 나타났다. 네 공급자 미디어 검사와 판본 검사는 별도 프로세스였다.

## 실행 명령

`$rustToolchain`, `$mingwBin`, `$pdfToText`는 기존 고정 도구 경로다. `source`는 위 커밋의 Git 아카이브를 푼 디렉터리다. [오프라인 도구 준비](nr-26-2162ff69-four-providers.md#재현)

```powershell
$root = 'build/task17/395cc334'
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/exact" `
  -IsolatedDesktopTests -ModelLoopbackTests
& ./scripts/New-NativeAgentVerificationSource.ps1 -SourceDirectory "$root/source" `
  -OutputDirectory "$root/keyboard-source" -KeyboardEvidence
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/keyboard-source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/keyboard-build" `
  -ExistingCheckpointBuild "$root/exact" -IsolatedDesktopTests -ModelLoopbackTests
& ./scripts/Verify-NativeAgentChildren.ps1 -TestExecutable "$root/keyboard-build/editor-app-tests.exe" `
  -OutputDirectory "$root/results" -KeyboardEvidence -PdfToText $pdfToText
```

한글 2024, 외부 실계정, 실제 두벌식·화면 읽기, 물리 장치·인쇄와 최종 출시는 환경 응답 대기로 `NOT_RUN`이다.
