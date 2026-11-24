# NR-26 c5b8214 계산·균등 다단·바탕쪽·그림 검수

작업 17 · NR-08/NR-26 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

앱 기준은 `c5b8214ea48927024f4a5ce838c342dd285695bd`다. Git 아카이브에서 커밋 ID를 확인했다. 아카이브 SHA-256은 `0e5ed5027f1c88aac77d7daf1e932e7cf4cbdddc587315cb24c76e12f9a2e695`다. 고정 엔진과 기존 오프라인 캐시를 사용했다. 앱 테스트 사본에만 별도 데스크톱 연결을 적용했다. 테스트별 Windows 자식 프로세스와 프로필을 분리했다.

## 재현

격리 자식 5개가 모두 종료 코드 0으로 통과했다. `build/task17/c5b8214/results/agent-children.json`의 SHA-256은 `57b8eed3fcbf660f996c3bf2869324ad911902c4987761e4542979f7357e9818`이다. 각 자식 로그와 실행 파일 해시가 기록됐다.

- 계산은 프랑스어 Windows 스레드 로캘에서 정수·소수 한 자리·두 자리와 천 단위 쉼표 유무를 HWP·HWPX 각각에 적용했다. 12가지에서 취소, 승인, Undo·Redo, 셀과 페이지 재열기 및 원본 바이트 보존을 확인했다. 적용·오래된 승인 사례도 실행했다.
- 균등 다단은 현재 설정 표시, 취소·잘못된 입력·중복 적용, 900 HWPUNIT 간격의 두 단 저장·재열기, 캐럿과 이웃 구역 유지, Undo 및 원본 보존을 확인했다.
- 바탕쪽은 한 줄 추가·편집·삭제의 저장 사본을 재열고, 삭제 Undo·Redo, 이웃 쪽 조판 및 원본 보존을 확인했다.
- 그림 선택은 같은 파일·업무에서 재열 때 선택이 복원되고, 다른 업무나 바뀐 파일에는 복원되지 않음을 확인했다. 선택 상태는 보기 프로필에 저장된다. 별도 PNG 크기 모달 검사에서 취소·승인, 편집 사본과 Undo 사본의 재열기 및 원본 보존을 확인했다.

계산과 PNG 크기 사례에서 Win32 데스크톱 핸들은 전용 자식 종료까지 유지됐다.

## 실행 명령

`$rustToolchain`과 `$mingwBin`은 고정 도구 경로다. `source`는 위 기준의 아카이브를 푼 디렉터리다. [고정 도구와 아카이브 준비](nr-26-2162ff69-four-providers.md#재현)

```powershell
$root = 'build/task17/c5b8214'
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/exact" -IsolatedDesktopTests
& ./scripts/New-NativeAgentVerificationSource.ps1 -SourceDirectory "$root/source" `
  -OutputDirectory "$root/layout-source"
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/layout-source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/layout-build" `
  -ExistingCheckpointBuild "$root/exact" -IsolatedDesktopTests
& ./scripts/Verify-NativeAgentChildren.ps1 -TestExecutable "$root/layout-build/editor-app-tests.exe" `
  -OutputDirectory "$root/results" -CalculationLayout
```

한글 2024, 외부 실계정, 실제 두벌식·화면 읽기, 물리 장치·인쇄와 최종 출시는 환경 응답 대기로 `NOT_RUN`이다.
