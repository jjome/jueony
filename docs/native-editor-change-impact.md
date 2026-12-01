# 통합 회귀와 모듈별 변경 영향 검증 (R15)

[NR-26 작업 계획](149-native-rust-work-plan.md) · [변경 영향 대응표](../scripts/native-verification/change-impact-map.json) · [통합 회귀 실행기](../scripts/Invoke-NativeIntegratedRegression.ps1) · [릴리스 자동 검수](native-editor-release-check.md) · [한글 2024 코퍼스 검수](native-editor-hancom-audit.md) · [한글 인쇄/PDF 비교](native-editor-hancom-print-comparison.md)

래퍼 단독 시험, 패키지에 든 Jueony 실제 실행 경로, 한글 2024 비교 결과를 같은 엔진 지문 하나에 묶는다. 같은 문서는 SHA-256으로 구별해, 래퍼와 앱이 같은 문서에서 낸 정상·실패 결과를 한 보고서에 남긴다. 바뀐 파일 목록에서 다시 돌릴 시험 표적을 고르는 대응표도 함께 둔다.

실행 환경: 엔진 지문(`Get-NativeEngineFingerprint.ps1`), 표적 고르기(`Get-NativeChangeImpact.ps1`), 대응표 자기 검사(`test-native-change-impact.ps1`)는 Windows PowerShell 5.1과 PowerShell 7에서 모두 돈다. 래퍼·앱 기록과 대조([아래](#cargo-회귀-기록-r15_))는 Cargo만 있으면 된다. 패키지·코퍼스를 묶는 [통합 회귀 실행기](../scripts/Invoke-NativeIntegratedRegression.ps1)와 `-PackageDirectory`(패키지 검증 스크립트)만 PowerShell 7이 필요하다.

**현재 상태: 구현만 했고 실행하지 않았다.** 2026-12-01 이 worktree에는 `build/`, `.tools/`, 준비된 엔진이 없어 Cargo와 패키지를 쓸 수 없었다. 스크립트 문법은 Windows PowerShell 5.1 파서로만 확인했다. 2026-12-02에 세 스크립트를 PowerShell 5.1로 옮기고 래퍼 단독 기록과 앱 실경로 기록의 대조를 더했다. 한글 2024 비교는 후속이다.

## 엔진 지문

`engineFingerprintId`는 다음 네 값을 LF로 이어 붙인 UTF-8 문자열(끝 줄바꿈 없음)의 SHA-256 소문자 16진수다.

```text
{commit}\n{sourceId}\n{patchCount}\n{sourceManifestSha256}
```

| 값 | 출처 |
| --- | --- |
| `commit`, `sourceId` | 준비된 엔진의 `.jueony-prepared.json`의 `baseCommit`, `sourceId` |
| `patchCount` | 같은 파일의 `patches` 개수 |
| `sourceManifestSha256` | `.jueony-prepared.json` 파일 바이트의 SHA-256 |

패키지의 `package.json` `engine` 항목에도 같은 네 값이 들어 있다([패키지 스크립트](../scripts/Package-NativeEditor.ps1)). 한글 키트의 `bundle.json`과 결과 파일도 같은 식으로 계산한다. 지문이 다르면 결과를 합치지 않는다.

```powershell
& ./scripts/Get-NativeEngineFingerprint.ps1 -EngineDirectory build/rhwp-wrap/pinned-rhwp `
  -PackageDirectory $packageDirectory -ExpectedManifestSha256 $trustedManifestSha256 `
  -OutputPath build/rhwp-wrap/r15/fingerprint.json
```

둘을 함께 주면 준비 엔진과 패키지의 지문이 같아야 하고, 패키지에 기록된 `Cargo.lock` SHA-256이 현재 `apps/editor-native/Cargo.lock`과 같아야 한다. 결과에는 래퍼·앱 크레이트 버전, `Cargo.lock` 지문, Git 트리 ID와 작업 트리 변경 여부, 패키지 파일 지문이 들어간다.

**고정 패치 집합 해시.** `patchSetSha256`은 준비된 엔진(`pinned-rhwp`)의 `patches` 항목마다 `{name}\t{sha256}\n` 한 줄을 만들고 이름의 서수 순서로 이어 붙인 UTF-8 문자열의 SHA-256이다. `checkoutPatchSetSha256`은 현재 checkout의 `engine/patches/*.patch` 파일 바이트로 같은 식을 계산한 값이다. 둘이 다르면(`patchSetMatchesCheckout: false`) 준비된 엔진이 지금 패치 목록보다 오래된 것이므로 엔진을 다시 준비한다. 지문 식은 한글 키트와 맞추기 위해 그대로 두고, 패치 집합 해시를 옆에 함께 기록한다. 시험 벡터: `a.patch`(`a`×64)와 `b.patch`(`b`×64) → `3d2bdc6c…2ddb`, 빈 집합 → `e3b0c442…b855`.

## 변경 영향 표

[대응표](../scripts/native-verification/change-impact-map.json)는 경로 규칙을 시험 표적에 연결한다. 표적은 네 층으로 나뉜다.

| 층 | 표적 종류 | 예 |
| --- | --- | --- |
| `wrapper` | `engine/rhwp-wrap`의 Cargo 시험 묶음 | `wrapper-lib-tables`, `wrapper-it-documents` |
| `app` | `apps/editor-native`의 Cargo 시험 묶음, `Verify-NativeR15Desktop.ps1` 스위트 | `app-lib-institution-policy`, `desktop-r15-default` |
| `package` | 패키지·키트·코퍼스·설치본 검수 스크립트 | `package-release-check`, `corpus-release` |
| `hancom` | 한글 2024 키트 결과 | `hancom-n041-roundtrip`, `hancom-n042-print` |

```powershell
& ./scripts/Get-NativeChangeImpact.ps1 -BaseRef e9481b385 -HeadRef HEAD `
  -OutputPath build/rhwp-wrap/r15/impact.json
```

- `-ChangedPath`로 경로를 직접 주거나 `-All`로 모든 표적을 고를 수 있다. `-IncludeWorkingTree`는 커밋하지 않은 변경과 추적하지 않는 파일도 넣는다.
- 규칙은 `**`(폴더를 건너뜀), `*`, `?`를 쓰는 대소문자 구분 경로 패턴이다.
- 문서만 바뀌면 표적이 없다. 소스 경로(`engine/rhwp-wrap/`, `apps/editor-native/src/` 등)가 바뀌면 `always`의 `app-cli-doc`이 항상 들어간다.
- 어느 규칙에도 맞지 않는 소스 파일은 `fallback`으로 전체 회귀를 고른다. 새 모듈은 규칙을 추가하기 전까지 전체 회귀를 부른다.
- 엔진 고정·패치·래퍼 `Cargo.lock`이 바뀌면 지문이 바뀌므로 네 층 모두를 고른다.

결과의 `targets`에는 표적별 실행 명령, 필요한 환경(`prepared-engine`, `mingw`, `poppler`, `package`, `desktop`, `hancom-2024`), 고른 이유(규칙 ID)가 있다.

## 통합 회귀 묶음

합본 빌드와 휴대 패키지를 만든 뒤 통합 담당이 실행한다. 코퍼스는 한글 키트 묶음 폴더(`bundle.json`이 있는 폴더)나 `.hwp`·`.hwpx`가 든 일반 폴더를 쓴다.

```powershell
& ./scripts/Invoke-NativeIntegratedRegression.ps1 `
  -FingerprintPath build/rhwp-wrap/r15/fingerprint.json `
  -ImpactPath build/rhwp-wrap/r15/impact.json `
  -PackageDirectory $packageDirectory -ExpectedManifestSha256 $trustedManifestSha256 `
  -BundleDirectory build/hancom-audit/bundle `
  -PdfInfo $pdfInfo `
  -OutputDirectory build/rhwp-wrap/r15/integrated-$(Get-Date -Format yyyyMMdd-HHmm)
```

출시 전에는 `-ImpactPath` 대신 `-Full`로 모든 표적을 고른다. 한글 결과가 있으면 `-HancomN041Result`, `-HancomN042Result`에 각 `comparison.json`을 넘긴다.

| 층 | 실행 내용 |
| --- | --- |
| wrapper | 고른 Cargo 표적. 로컬 GNU 도구가 있으면 [래퍼 단독 probe](../scripts/native-verification/r15_corpus_roundtrip.rs)를 `rustc`로 따로 컴파일해 모든 코퍼스 문서를 공개 래퍼 API로 열기·쪽 수·같은 형식 인코딩·다시 열기 하고, 앞부분만 남긴 손상 사본을 거절하는지 본다. Cargo는 이 probe를 빌드하지 않는다 |
| app | 고른 Cargo 표적. 패키지의 `jueony-doc.exe`로 모든 코퍼스 문서에 `inspect`, 1쪽 `inspect`, `audit`, 같은 형식·다른 형식 `convert`와 다시 열기, 1쪽 `export-pdf`(선택 시 `pdfinfo` 쪽 수)를 실행한다. 실패 기대값으로 범위 밖 쪽(종료 2, 파일 없음), 기존 출력 경로(종료 1, 기존 PDF 지문 유지), 손상 사본의 `inspect`·`convert`(종료 1, 대상 없음)를 확인한다 |
| package | 스크립트 표적은 명령만 기록하고 실행하지 않는다(`DELEGATED`). 각 스크립트의 입력이 달라 사람이 실행한다 |
| hancom | 결과 파일의 `kind`, `schema`, `engineFingerprintId`, `package.manifestSha256`이 현재와 같을 때만 읽는다. 다르면 `FINGERPRINT_MISMATCH`, 없으면 `NOT_RUN` |

같은 문서의 래퍼 쪽 수와 패키지 CLI 쪽 수가 다르면 `crossLayer` 실패로 기록한다. 끝에 모든 코퍼스 원본의 SHA-256과 패키지 매니페스트를 다시 확인한다.

Cargo 표적은 `build/rhwp-wrap/pinned-rhwp`의 준비 엔진 지문이 현재 지문과 같을 때만 실행한다. 기본 대상 폴더를 쓰면 [빌드 스크립트](../scripts/Build-RhwpWrap.ps1)와 같은 `build/rhwp-wrap/build.lock`을 잡고 실행한다. `-SkipCargo`, `-SkipWrapperProbe`로 건너뛴 부분은 `unverified`에 남는다.

[공용 배치 실행기](../scripts/Invoke-NativeVerificationBatch.ps1) 안에서 실행할 때는 세 번째 인수를 Cargo 대상 폴더로 넘긴다.

```powershell
& ./scripts/Invoke-NativeVerificationBatch.ps1 -OutputDirectory build/rhwp-wrap/r15/batch-$(Get-Date -Format yyyyMMdd-HHmm) `
  -Commit (git rev-parse HEAD) -CacheKey windows-gnu-r15 -Inputs @{ impact = 'full' } -Run {
    param($out, $scratch, $cache)
    & ./scripts/Invoke-NativeIntegratedRegression.ps1 -Full `
      -EngineDirectory build/rhwp-wrap/pinned-rhwp `
      -PackageDirectory $packageDirectory -ExpectedManifestSha256 $trustedManifestSha256 `
      -BundleDirectory build/hancom-audit/bundle -CargoTargetDirectory $cache `
      -OutputDirectory (Join-Path $out 'integrated')
  }
```

## 결과 읽기

`integrated-regression.json`의 주요 항목은 다음과 같다.

| 항목 | 뜻 |
| --- | --- |
| `fingerprint` | 엔진 지문 ID와 래퍼·앱·패키지 지문 |
| `impact` | 고른 표적과 대응표 SHA-256 |
| `layers.wrapper.targets`, `layers.app.targets` | 표적별 명령, 종료 코드, 통과·실패·무시 수, 로그 SHA-256 |
| `layers.wrapper.documents`, `layers.app.documents` | 문서 SHA-256별 정상 단계(`normal`)와 실패 기대 단계(`failures`) |
| `layers.hancom` | 한글 결과의 상태, 사례 상태 수, 한글 판본 |
| `automatedStatus` | `AUTOMATED_PASS` 또는 `AUTOMATED_FAIL` |
| `hancomStatus` | `HANCOM_AUDIT_PASS`, `HANCOM_AUDIT_DIFF`, `HANCOM_AUDIT_FAIL`, `NOT_RUN`, `FINGERPRINT_MISMATCH` |
| `unverified` | 이번 실행에서 확인하지 않은 항목 목록 |

한글 결과는 `hancomStatus`로만 공개하고 `automatedStatus`에 섞지 않는다. `AUTOMATED_PASS`라도 `hancomStatus`가 `HANCOM_AUDIT_PASS`가 아니면 한글 항목은 미검증이다. 자동 검수가 실패하면 보고서를 쓴 뒤 오류로 끝난다.

## 대응표 유지 규칙

- 새 소스 모듈을 만들면 해당 기능의 규칙에 경로를 더한다. 더하지 않으면 그 파일의 변경은 전체 회귀를 부른다.
- 새 시험 파일이나 필터를 표적에 넣을 때는 실제 파일과 모듈 이름을 확인한다. 정적 자기 검사로 맞는지 본다.
- 새 통합 시험 파일(`tests/<이름>.rs`, `tests/<이름>/main.rs`)과 단위 시험이 있는 실행 파일(`src/bin`)은 반드시 Cargo 표적 하나의 `tests`·`bins`에 넣는다. 빠지면 Cargo 시험 `r15_change_impact_map`과 정적 자기 검사가 실패한다. 통합 시험 하나는 묶음 하나에만 넣는다.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/test-native-change-impact.ps1
```

자기 검사는 규칙 패턴이 추적 중인 파일을 하나 이상 가리키는지, Cargo 표적의 시험 파일·실행 파일·필터와 스크립트 표적이 있는지, 예시 변경(문서만, 엔진 고정, 모델 실행부, 규칙 없는 소스, 패키지 스크립트, R15 공용 엔진 식별 파일, 스크립트 실행 호스트)에서 기대한 층이 골라지는지 확인한다. 전체 회귀로만 덮이는 Rust 파일 목록도 출력한다. 스크립트 표적의 실행 명령은 그 스크립트의 `#requires -Version`을 읽어, 6 이상이면 `pwsh`, 아니면 Windows PowerShell로 적는다.

## 한계

- 이 문서의 스크립트는 2026-12-01에 작성만 했다. 실제 합본 빌드에서 첫 실행 때 Cargo 필터 일부가 시험을 하나도 고르지 않으면 `NO_TESTS`로 실패한다. 그때는 대응표의 필터를 고친다.
- 대응표는 모듈 이름과 경로 규칙에 기대는 수작업 자료다. 호출 관계를 분석하지 않으므로 넓게 잡았고, 맞는 규칙이 없으면 전체 회귀로 돌아간다.
- 원래 R15 범위의 "가짜와 실제 adapter 계약 일치"는 기존 Cargo 시험 묶음이 다루며 이 묶음이 새로 확인하는 항목은 아니다.

## Cargo 회귀 기록 (r15_)

`apps/editor-native/tests/r15_regression_record.rs`는 같은 문서를 래퍼(`rhwp-wrap`)와 편집기 공개 파사드로 각각 열고, 쪽 수·같은 형식 재인코딩과 다시 열기·다른 형식 변환(편집기)의 정상 결과와 손상 사본·닫은 판의 거절을 문서 SHA-256별로 기록한다. 기록에는 위 식의 엔진 지문, 래퍼·앱 크레이트 버전과 `Cargo.lock` SHA-256이 같이 들어간다. 두 층의 쪽 수가 다르거나 기대한 거절이 일어나지 않으면 실패다. 한글 결과는 지문이 같을 때만 읽어 `hancomStatus`로 따로 적고 자동 판정에 섞지 않는다.

```powershell
$env:JUEONY_R15_RECORD = (Join-Path $out 'r15-record.json')
$env:JUEONY_R15_CORPUS = 'build/hancom-audit/corpus'   # 선택: 추가 HWP·HWPX 폴더
cargo test --locked --offline --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test r15_regression_record -- --test-threads=1
```

기본 코퍼스는 편집기로 만든 빈 문서·본문 한 문단·여러 문단을 HWP·HWPX로 저장한 6개와 아래 공용 문서 4개다. 한글 결과는 `JUEONY_R15_HANCOM_N041`, `JUEONY_R15_HANCOM_N042`에 각 `comparison.json` 경로를 넣으면 읽는다.

### 래퍼 단독 기록과 앱 실경로 기록 대조

두 크레이트의 시험이 [공용 엔진 식별 파일](../engine/rhwp-wrap/tests/r15_support/engine_identity.rs)을 `#[path]`로 함께 컴파일하므로 지문·패치 집합 해시·래퍼 층 검사를 같은 코드로 계산한다. 공용 문서는 기존 래퍼·편집기 시험이 이미 저장하고 다시 여는 추적 고정 문서 4개(`direct-body-rectangle-pair.hwpx`, `g070-equal-long-owned.hwpx`, `g096-unicode.hwp`, `g105-g106-caption-positive.hwp`)와 `JUEONY_R15_CORPUS`의 문서다.

| 순서 | 시험 | 하는 일 |
| --- | --- | --- |
| 1 | `engine/rhwp-wrap` `r15_wrapper_record` | 래퍼만 따로(래퍼 `Cargo.lock`) 빌드해 준비 엔진의 지문·`patchSetSha256`과 `engine/patches` 일치를 적고, 공용 문서마다 열기·쪽 수·같은 형식 인코딩·다시 열기·손상 사본 거절을 기록한다. `JUEONY_R15_WRAPPER_RECORD`가 있으면 새 파일로 쓴다 |
| 2 | `apps/editor-native` `r15_regression_record`의 `r15_app_file_path_record_matches_the_wrapper_on_the_same_engine_and_documents` | 편집기 실경로로 같은 문서를 연다: 파일 열기, 같은 형식·다른 형식 새 파일 저장, 별도 편집기로 다시 열기, 이미 있는 대상 거절(바이트 유지), 닫은 판·손상 파일 거절. 다른 형식 변환이 쓰기 전에 `ContentLoss`로 거절되면 실제 문서에서는 정상 결과로 적는다. 앱 기록을 `JUEONY_R15_APP_RECORD`에 쓰고, 같은 시험 바이너리에 든 래퍼 층과 대조한 뒤, `JUEONY_R15_WRAPPER_RECORD`가 있으면 1의 단독 기록과 대조해 `JUEONY_R15_COMPARISON`에 쓴다 |

대조(`R15_LAYERS_AGREE`) 조건: 두 기록이 각자의 층 기록이고, `engineFingerprintId`·`patchSetSha256`·`sourceManifestSha256`이 같은 64자리 소문자 16진수이며, 둘 다 `patchSetMatchesCheckout`이 참이고, 잠근 엔진 버전이 같고, SHA-256으로 맞춘 모든 문서가 두 층에서 통과하고 쪽 수가 같다. 하나라도 어긋나면 `R15_LAYERS_DIFFER`와 이유(`problems`, `disagreements`)를 남긴다. 각 문서 행의 `hancom` 칸과 `hancomStatus`는 `후속`이다. 한글 2024 비교는 [N041](native-editor-hancom-audit.md)·[N042](native-editor-hancom-print-comparison.md) 키트로 같은 `engineFingerprintId`에서 따로 기록한다.

```powershell
$out = (New-Item -ItemType Directory -Force 'build/rhwp-wrap/r15').FullName
$env:JUEONY_R15_WRAPPER_RECORD = (Join-Path $out 'wrapper-record.json')
cargo test --locked --offline --target x86_64-pc-windows-gnu --manifest-path engine/rhwp-wrap/Cargo.toml --test r15_wrapper_record -- --test-threads=1
$env:JUEONY_R15_APP_RECORD = (Join-Path $out 'app-record.json')
$env:JUEONY_R15_COMPARISON = (Join-Path $out 'comparison.json')
cargo test --locked --offline --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test r15_regression_record -- --test-threads=1
```

출력 파일은 모두 새로 만들며 이미 있으면 시험이 실패한다. 두 번째 명령에서 `JUEONY_R15_WRAPPER_RECORD`는 읽기만 한다. 변경 영향 대응표에서는 `wrapper-it-r15-record`(래퍼)와 `app-it-document-facade`(앱) 표적이고, 공용 파일이 바뀌면 규칙 `r15-records`가 둘을 고른다.
