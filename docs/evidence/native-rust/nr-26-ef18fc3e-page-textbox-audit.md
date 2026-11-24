# NR-26 ef18fc3e 쪽 간 선택·글상자·감사 이동 검수

작업 17 · NR-08/NR-26 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

앱 기준 `ef18fc3eebd19e7668303e686d3c0d32022b7b8f`를 Git 아카이브에서 확인했다. 아카이브 SHA-256은 `f9765c029176da370d4d47ead14fdb0f60a38e1efdf85b5eb8655543ac5b18d1`이다. 고정 엔진과 오프라인 캐시를 사용했다.

두 경고를 재현하는 합성 감사 자료는 감사 담당 워크트리 `ecc9/jueony/build/rhwp-wrap/audit-navigation-fixtures`에서 읽어 이 워크트리의 `build/task17/ef18fc3e/fixtures`로 복사했다. 실행 전후 복사본 해시를 대조한다.

| 입력 | SHA-256 |
| --- | --- |
| `merged-overflow-hwp.hwp` | `b8c266b89ff2cfdcf71685442f913babf7df999872b09102d74925ac1a507f5a` |
| `merged-overflow-hwpx.hwpx` | `704d054f01145f6f101e278d89a47ec1318d614eab0645d5c3147eadd761a54b` |

## 결과

격리 Win32 자식 3개가 모두 종료 코드 0으로 통과했다. `build/task17/ef18fc3e/results/agent-children.json`의 SHA-256은 `2742166821be718fb997d967c6246a2d4686ff00c5f129da955e9d92fc05c2af`다.

- HWP·HWPX의 자연스러운 쪽 경계에서 Shift+화살표로 다음 쪽을 선택하고 다시 이전 쪽으로 이동했다. 창의 강조를 확인한 뒤 Delete와 Undo 사본을 각각 저장해 재열고 원본을 대조했다.
- 실제 글상자 모달에서 잘못된 개체 선택을 거절했고, 취소·승인 뒤 동일 형식 재열기와 Undo를 확인했다. 이웃 본문·캡션과 원본 바이트가 유지됐다.
- 감사 결과 창을 취소하면 셀 위치가 유지됐다. 두 번째 경고 행을 선택하면 해당 셀로 이동했고, 새 문서에서 이전 결과를 거절했다. 두 입력의 해시는 유지됐다. 별도 고정 라이브러리 테스트는 변경된 리비전에서 `StaleVersion`을 확인했다. `build/task17/ef18fc3e/stale-version.log`

## 재현

`$rustToolchain`과 `$mingwBin`은 고정 도구 경로다. `source`는 기준 아카이브를 푼 디렉터리다. [고정 도구와 아카이브 준비](nr-26-2162ff69-four-providers.md#재현)

```powershell
$root = 'build/task17/ef18fc3e'
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/exact" -IsolatedDesktopTests
& ./scripts/New-NativeAgentVerificationSource.ps1 -SourceDirectory "$root/source" `
  -OutputDirectory "$root/page-source-final" -PageTextboxAudit
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/page-source-final" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/page-build-final" `
  -ExistingCheckpointBuild "$root/exact" -IsolatedDesktopTests
& ./scripts/Verify-NativeAgentChildren.ps1 -TestExecutable "$root/page-build-final/editor-app-tests.exe" `
  -OutputDirectory "$root/results" -PageTextboxAudit -AuditFixtures "$root/fixtures"
& "$root/exact/editor-lib-tests.exe" --exact layout_audit::tests::range_limit_and_stale_versions_remain_typed --nocapture
```

한글 2024, 기관 실제 문서, 외부 실계정, 실제 두벌식·화면 읽기, 물리 장치·인쇄와 최종 출시는 환경 응답 대기로 `NOT_RUN`이다.
