# NR-26 1e233aa2 문자 글머리표·메모 삭제·정규 릴리스

작업 17 · NR-08/NR-26 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

고정 기준은 `1e233aa2e15546dcc8206dd176bfc02d86035ea2`다. 정규 릴리스는 고정 제품 소스의 기본 Cargo 기능을 빌드한다. 실제 Win32 검수는 별도 비활성 데스크톱에서 실행한다. 검수용 사본에서만 물리 커서 조회가 실패할 때 글머리표 팝업에 합성 좌표를 제공하고, 메모 삭제본과 Undo본을 별도 파일에 저장한다.

아카이브 SHA-256은 `dfe807b35650dcdaf54a40bd0b8f5a3f8ae25b7b2cd9bbf8b3507fffcb48e4d0`이며 준비 엔진 ID는 `1bf746d86ab660f6`이다.

## 격리 Win32

자식 2개가 모두 종료 코드 0으로 통과했다. 문자 글머리표는 HWP·HWPX에서 실제 팝업 취소·적용·해제와 Undo 두 단계, 사본 재열기, 이웃 문단 번호·스타일·선택과 원본 보존을 확인했다. 점 메모는 두 형식에서 실제 확인 창 취소·승인, 본문 포커스·이모지 뒤 캐럿, 이웃 메모 및 원본 보존을 확인했다. 삭제본과 Undo본을 각각 재열어 메모 주소, 작성자와 복원된 메모 값을 비교했다.

`build/task17/release-1e233aa2/bullet-results/agent-children.json`의 SHA-256은 `d9ef7de645656efda32960fa4b830e361b22417acdcf572dde7e7eff2fab8bbd`다.

## 재현

기본 기능의 정규 Windows Cargo 릴리스가 종료 코드 0으로 통과했다. 이전 `69bee461`의 의존성 캐시를 독립 출력 폴더에 복사했고, 고정 엔진·래퍼·앱은 이 기준에서 컴파일했다. 편집기·CLI·업무 실행 파일이 생성됐으며 편집기에 경고 18개가 있었다. `build/task17/release-1e233aa2/release-results.json`은 세 실행 파일의 해시를 포함한다. 결과 SHA-256은 `c686a99cdfb6026eefec87f3e71c39c05e65527bae7ea0f9fe0a17a3920ff0f6`, 빌드 로그 SHA-256은 `0d475f28f08156598853d6f010d4a64d07eed12cb37186f64d83a2a2fc219818`이다. 이 문서의 릴리스와 두 Win32 검사가 작업 17의 마지막 고정 검수 범위다.

## 실행 명령

`$tools`, `$rustToolchain`, `$mingwBin`은 기존 고정 도구 경로다. [오프라인 도구와 엔진 준비](nr-26-release-checkpoint-probe.md)

```powershell
$root = 'build/task17/release-1e233aa2'
& ./scripts/Verify-NativeReleaseCheckpoint.ps1 `
  -Commit 1e233aa2e15546dcc8206dd176bfc02d86035ea2 `
  -ToolsDirectory $tools -OutputDirectory $root -PrepareOnly
# 고정 Cargo/GNU 환경에서 실행
& "$rustToolchain/bin/cargo.exe" build --release --locked --offline `
  --target x86_64-pc-windows-gnu --jobs 2 --lib --bins `
  --manifest-path "$root/source/apps/editor-native/Cargo.toml" --target-dir "$root/cargo-target"
& ./scripts/New-NativeAgentVerificationSource.ps1 -SourceDirectory "$root/source" `
  -OutputDirectory "$root/bullet-source-final" -BulletMemoDelete
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/bullet-source-final" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/bullet-build" -IsolatedDesktopTests
& ./scripts/Verify-NativeAgentChildren.ps1 -TestExecutable "$root/bullet-build/editor-app-tests.exe" `
  -OutputDirectory "$root/bullet-results" -BulletMemoDelete
```

## 최종 출시 판정

**보류.** 한글 2024 설치·활성화와 동일 글꼴을 갖춘 Windows, 실제 두벌식 키보드·지정 화면 읽기 프로그램, 승인된 시험 계정·모델과 외부 송신 가능 망, 실제 기관 서식·ACL·MCP 환경, 물리 프린터·드라이버·용지, 최종 배포 패키지를 확인할 오프라인 클린 Windows가 필요하다. 이 항목과 최종 환경 검수는 `NOT_RUN`이다. [환경별 재착수 조건과 대조 항목](nr-26-69bee461-memo-view-release.md#최종-출시-판정)
