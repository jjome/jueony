# NR-26 2a7a4bae 홀짝 배경·문단 번호·누름틀

작업 17 · NR-08/NR-26 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

기준은 `2a7a4bae8851cae88a0e6d9cd1cc243afbe5260a`다. Git 아카이브의 커밋 ID와 SHA-256 `cc2389c8cf19f4800b46c282a75144fa859e6330f278eb6e0316c798b477b213`을 확인했다. 준비 엔진 입력 ID는 `1bf746d86ab660f6`이다.

## 정규 비테스트 릴리스

기본 기능의 최적화 Cargo 빌드는 종료 코드 0으로 완료됐다. 편집기·문서 CLI·업무 실행 파일이 생성됐으며 편집기 경고 18개를 기록했다. `build/task17/release-2a7a4bae/release-results.json`에 세 실행 파일의 SHA-256이 있다. 결과 파일의 SHA-256은 `ef26ffd72b00fdd77a02d9e3a4589f69567a6e91a066109d02bcc2913abcf36f`다. 같은 폴더의 `release-build.log` SHA-256은 `0876c40ba7055d0aecfa8c01f02544a091e84b3f26fd911fef3d387a121e9035`다.

## 격리 Win32

정규 빌드가 통과한 뒤 비활성 Win32 데스크톱에서 자식 4개를 실행했다. 모두 종료 코드 0이었다. `parity-results/agent-children.json`의 SHA-256은 `5648258c29900a5f4a4a3771190c21f5ca7292aac16bd4d3bc242afa46dd23ab`이며 자식별 로그 해시가 있다.

- 홀짝 배경은 각각의 색을 실제 메뉴로 설정하고 두 형식에서 저장·재열었다. 반대쪽 색·공통색과 바탕쪽·이웃 구역이 유지됐고, 지우기와 Undo로 각 색을 복원했다. 색상은 조판 투영으로 비교했다.
- 문단 번호는 HWP 및 HWPX 입력 각각에서 취소·잘못된 수준 거절, 적용·해제, 두 번의 Undo를 검사했다. 저장 사본의 번호·본문·스타일·정렬·문단 속성과 원본 바이트를 대조했다.
- 누름틀은 두 형식에서 이모지 뒤의 필드와 소유 주소를 확인했다. 취소와 지원하지 않는 제어 문자는 리비전을 유지했다. 편집본과 Undo본을 각각 재열어 필드 이름·주소·값과 본문을 대조했고 원본 바이트가 유지됐다.

## 재현

`$tools`, `$rustToolchain`, `$mingwBin`은 검증된 오프라인 도구 경로다. [준비 엔진과 정규 빌드 실행기](nr-26-release-checkpoint-probe.md)

```powershell
$root = 'build/task17/release-2a7a4bae'
& ./scripts/Verify-NativeReleaseCheckpoint.ps1 `
  -Commit 2a7a4bae8851cae88a0e6d9cd1cc243afbe5260a `
  -ToolsDirectory $tools -OutputDirectory $root -PrepareOnly
# 고정 Cargo 및 GNU 도구 환경에서 실행
& "$rustToolchain/bin/cargo.exe" build --release --locked --offline `
  --target x86_64-pc-windows-gnu --jobs 2 --lib --bins `
  --manifest-path "$root/source/apps/editor-native/Cargo.toml" --target-dir "$root/cargo-target"
# 위 릴리스 빌드가 성공한 뒤 실행
& ./scripts/New-NativeAgentVerificationSource.ps1 -SourceDirectory "$root/source" `
  -OutputDirectory "$root/parity-source" -ParityNumberingFields
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/parity-source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/parity-build" -IsolatedDesktopTests
& ./scripts/Verify-NativeAgentChildren.ps1 -TestExecutable "$root/parity-build/editor-app-tests.exe" `
  -OutputDirectory "$root/parity-results" -ParityNumberingFields
```

정규 단계는 `59c36598`의 릴리스 의존성 캐시를 별도 출력 폴더로 복사해 사용했다. 이전 릴리스 출력은 그대로 보관했다. 검수용 소스 사본은 문단 번호의 HWPX 입력을 추가하고, 누름틀 편집본과 Undo본을 원본과 분리해 저장한다.

한글 2024, 외부 실계정, 실제 두벌식·화면 읽기, 물리 장치·인쇄 및 최종 출시는 환경 응답 대기로 `NOT_RUN`이다.
