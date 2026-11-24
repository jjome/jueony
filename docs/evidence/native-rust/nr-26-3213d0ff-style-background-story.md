# NR-26 3213d0ff 스타일·단색 배경·머리말/꼬리말 복원

작업 17 · NR-08/NR-26 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

앱 기준 `3213d0ff525938a39fa6fa50e131c6c8ad7f0869`를 Git 아카이브에서 확인했다. 아카이브 SHA-256은 `0e8e508fbdfa4ae1d99285342b72462508c571c697849c8dbaf1c39c1252f9f4`다. 고정 엔진과 오프라인 캐시를 사용했다. 검사 빌드가 새 래퍼 매니페스트의 `serde`를 링크하도록 빌드 스크립트를 보완했다.

격리 자식마다 임시 프로필을 지정했다. 테스트 소스 사본은 비활성 데스크톱에서 물리 커서 위치를 읽을 수 없을 때 스타일 선택 팝업에 합성 좌표를 제공한다. Windows 팝업과 모달은 실제 창을 사용한다. 스타일 가져오기에서 원본뿐 아니라 편집 대상의 입력 파일도 바이트 대조를 추가했다.

## 결과

격리 Win32 자식 3개가 모두 종료 코드 0으로 통과했다. `build/task17/3213d0ff/results/agent-children.json`의 SHA-256은 `57ab049d5f00d51cf9d695d8cb75f34cfa02ba75c1c7a0349b17aec2346fc4bf`다.

- 스타일 가져오기는 동일 형식 양쪽에서 승인과 사본 재열기·Undo를 확인했다. 경로·이름 취소, 누락 파일·리소스와 중복 이름을 거절했다. 리소스가 맞지 않는 합성 교차 형식 사례도 양방향에서 거절했다. 원본과 대상 입력의 바이트, 선택, 직접 서식이 유지됐다.
- 구역 단색 배경은 실제 입력 창에서 취소·잘못된 색 거절, `#CFE5FA` 적용, 제거와 Undo·Redo를 확인했다. 두 형식의 저장 사본을 재열었으며 바탕쪽과 이웃 구역 조판, 원본이 유지됐다.
- 머리말·꼬리말은 실제 편집 컨트롤의 선택을 기록하고 같은 파일을 다시 열어 복원했다. 양형식에서 UTF-16 선택과 본문 복귀 캐럿, 원본 바이트를 확인했다.

## 재현

`$rustToolchain`과 `$mingwBin`은 고정 도구 경로다. `source`는 고정 Git 아카이브를 푼 디렉터리다. [고정 도구와 아카이브 준비](nr-26-2162ff69-four-providers.md#재현)

```powershell
$root = 'build/task17/3213d0ff'
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/exact-final" -IsolatedDesktopTests
& ./scripts/New-NativeAgentVerificationSource.ps1 -SourceDirectory "$root/source" `
  -OutputDirectory "$root/style-source" -StyleBackgroundStory
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/style-source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/style-build" `
  -ExistingCheckpointBuild "$root/exact-final" -IsolatedDesktopTests
& ./scripts/Verify-NativeAgentChildren.ps1 -TestExecutable "$root/style-build/editor-app-tests.exe" `
  -OutputDirectory "$root/results" -StyleBackgroundStory
```

한글 2024, 외부 실계정, 실제 두벌식·화면 읽기, 물리 장치·인쇄와 최종 출시는 환경 응답 대기로 `NOT_RUN`이다.
