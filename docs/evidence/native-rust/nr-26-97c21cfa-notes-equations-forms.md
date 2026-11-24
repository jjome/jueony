# NR-26 97c21cfa 각주·미주·수식·양식 사본 검수

작업 17 · NR-08/NR-26 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

기준은 `97c21cfabbcef1b8de45a0672a381583ebb2df0a`다. Git 아카이브의 기준 ID와 SHA-256 `e9cf0cd44dc74c5832fe1391c609e8ac724feaf46dca01ecbb1822d2a094c479`을 확인했다. 고정 엔진과 오프라인 캐시를 사용했다.

## 결과

격리 Win32 자식 7개가 모두 종료 코드 0으로 통과했다. `build/task17/97c21cfa/results/agent-children.json`의 SHA-256은 `e8cbbb7b490232bf72e4f59b315dd1dc034976256a213ba72950f23a39b31a4d`다. 실행 파일과 자식별 로그 해시가 포함되어 있다.

- 각주·미주는 실제 편집 모달의 취소·승인, 본문 포커스와 이모지 뒤 캐럿, 두 주석의 소유자와 이웃 주석을 확인했다. 편집본과 Undo본을 별도 경로에 저장해 재열고, 원본 바이트를 대조했다. 미주 쪽 간 이동도 양형식으로 실행했다.
- 읽기 전용 수식 정보, 숫자 분수 `1 over 2`, 한 자리 제곱근 `sqrt {3}`을 확인했다. 실제 HWND에서 분자·분수선·분모와 제곱근 기호·숫자의 잉크 픽셀을 확인했고, 양형식 조판 경계와 잉크 마스크가 일치했다. 읽기와 선택 후 원본을 대조했다.
- 양식 사본은 실제 업무 메뉴의 변수 입력·승인 창과 Shell 저장 대화상자를 구동했다. 승인 취소·저장 취소 시 파일이 생기지 않았고 기존 대상은 보존됐다. HWP·HWPX 승인 사본을 재열어 치환된 문구를 확인했다. 활성 원본에 Undo 명령을 보내도 기존 경로·리비전·본문·SHA-256이 유지됐다. 정확한 소스의 라이브러리 양식 검사 2건도 통과했다. `build/task17/97c21cfa/business-form.log`

## 재현

`$rustToolchain`과 `$mingwBin`은 고정 도구 경로다. `source`는 위 기준의 Git 아카이브를 푼 디렉터리다. [고정 도구와 아카이브 준비](nr-26-2162ff69-four-providers.md#재현)

```powershell
$root = 'build/task17/97c21cfa'
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/exact" -IsolatedDesktopTests
& ./scripts/New-NativeAgentVerificationSource.ps1 -SourceDirectory "$root/source" `
  -OutputDirectory "$root/notes-source" -NotesEquations
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/notes-source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/notes-build" `
  -ExistingCheckpointBuild "$root/exact" -IsolatedDesktopTests
& ./scripts/Verify-NativeAgentChildren.ps1 -TestExecutable "$root/notes-build/editor-app-tests.exe" `
  -OutputDirectory "$root/results" -NotesEquations
& "$root/exact/editor-lib-tests.exe" business_form:: --test-threads=1
```

한글 2024, 외부 실계정, 실제 두벌식·화면 읽기, 물리 장치·인쇄 및 최종 출시는 환경 응답 대기로 `NOT_RUN`이다.
