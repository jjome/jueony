# Windows 네이티브 릴리스 자동 검수

[NR-26 작업 계획](149-native-rust-work-plan.md) · [검수 스크립트](../scripts/Verify-NativeRelease.ps1) · [휴대 패키지 만들기](native-editor-portable-package.md)

Windows x64와 PowerShell 7에서 휴대 패키지를 검증하고 패키지의 실제 `jueony-doc.exe`로 HWP·HWPX를 검사한다. 두 원본은 쪽 수를 미리 아는 검수용 문서로 지정한다. 선택한 쪽의 PDF를 새 파일로 만들고 로컬 Poppler `pdfinfo.exe`로 열어 쪽 수를 확인한다. `pdfinfo.exe`는 검수 PC의 도구이며 패키지는 자체 구성 그대로 사용한다. [CLI 계약](../apps/editor-native/.dosa/bin/jueony-doc.md)

2026년 11월 24일 `8130bd3d` 리비전으로 Windows GNU release를 잠금 파일과 캐시에서 다시 빌드했다. 패키지 매니페스트 SHA-256은 `7d8a94ef63ebf19fb7779229fe0fea6728c7573caf376db772803c61c6fe6db4`다. 한국어 이름의 합성 HWP와 HWPX에서 각각 2쪽을 검사하고 해당 쪽의 PDF를 Poppler로 열어 1쪽임을 확인했다. 범위 초과와 기존 출력 경로를 거절했고 두 원본과 패키지 바이트를 보존했다. `build/rhwp-wrap/native-checkpoint-8130bd3d-verified/release-check.json`의 SHA-256은 `bc3b83cbb711d61c6577925a77d74332e7982199dcfbfd074b3a158e5dd3b0e5`다. 이 보고서는 패키지 CLI 실행을 다룬다.

## 실행

별도로 보관한 패키지 매니페스트 SHA-256을 준비한다. 아래 예시에서 `$packageDirectory`, `$trustedManifestSha256`, `$hwpFixture`, `$hwpxFixture`는 검수하는 릴리스와 문서에 맞게 지정한다. `-ProbePage`는 두 문서에 모두 존재하는 1부터 시작하는 쪽 번호다. `-OutputDirectory`에는 기존 로컬 부모 폴더 아래의 새 이름을 사용한다.

```powershell
$pdfInfo = (Get-Command pdfinfo.exe -CommandType Application).Source

& ./scripts/Verify-NativeRelease.ps1 `
  -PackageDirectory $packageDirectory `
  -ExpectedManifestSha256 $trustedManifestSha256 `
  -HwpFile $hwpFixture -HwpExpectedPages 2 `
  -HwpxFile $hwpxFixture -HwpxExpectedPages 2 `
  -ProbePage 2 `
  -PdfInfoExecutable $pdfInfo `
  -EditorTestReceipt build/rhwp-wrap/verification-editor-test.json `
  -OutputDirectory build/rhwp-wrap/native-release-check-0.1.0
```

`-EditorTestReceipt`는 선택 항목이다. 검증 실행기가 성공한 `Editor` 테스트 뒤에 작성한 JSON을 사용한다. 대상, 엔진 커밋, 소스 ID, 패치 수, 엔진 매니페스트 및 `Cargo.lock` 지문이 패키지와 일치하면 `MATCHED_INPUTS`로 기록한다. 테스트의 `dev`·`release` 프로필과 ignored 테스트 포함 여부를 함께 남긴다. 이 영수증은 기록된 테스트 입력의 대조에 사용한다. 패키지 EXE 자체는 별도의 아래 실행 단계에서 검증한다. [빌드 및 테스트 실행기](../scripts/Build-RhwpWrap.ps1)

## 사용 계약과 로컬 IPR

| 검사 | 확인 내용 |
| --- | --- |
| 패키지와 환경 | 기존 패키지 검증 스크립트로 파일 구성이 보관한 SHA-256과 일치하는지 확인하고 CLI 포함 여부를 검사한다. Windows 버전·아키텍처와 PowerShell 버전, PDF 검사 도구의 지문을 기록한다. |
| 두 원본 `inspect` | 형식, 알려진 전체 쪽 수, 선택 쪽 번호, 유효한 DIP 치수와 표·셀 개수를 확인한다. |
| 두 원본 `export-pdf` | 범위 밖 요청이 출력 없이 끝나는지 확인한다. 선택한 한 쪽을 새 파일로 내보내고 PDF 시그니처, 내보내기 JSON과 독립 도구가 읽은 쪽 수, PDF 바이트 수와 SHA-256을 기록한다. |
| 기존 출력 및 원본 보존 | 같은 경로로 내보내기를 요청해 기존 파일 오류와 동일한 PDF 지문을 확인한다. 작업 뒤 두 원본 지문과 휴대 패키지 전체를 다시 검증한다. |

각 프로세스는 셸 없이 실행하고 Windows와 System32만 실행 검색 경로에 둔다. 개별 실행 제한은 기본 60초이며 `-TimeoutSeconds`로 바꿀 수 있다. 제한을 넘기면 그 검증 프로세스 트리만 종료한다. 보고서에는 해당 항목에 `TIMEOUT`, 이후 수행하지 않은 검사에 `NOT_RUN`을 기록한다. 이미 있던 대상 폴더와 재분석 지점을 거절한다. 출력 폴더를 만들기 전에 입력 검증에서 실패하면 파일을 생성하지 않는다. 시작 뒤 실패하면 그 실행의 새 폴더에 실패 시점까지의 결과를 남긴다.

## 결과와 수동 검수

`release-check.json`에는 검사별 상태, 해당되는 프로세스 종료 코드, 원본과 PDF 지문이 들어간다. 렌더러가 단일폭 대체 글꼴을 찾지 못했다고 보고하면 `fontFallbackWarning`을 기록한다. 본문 또는 원본의 절대 경로는 보고서의 검사 데이터에 넣지 않는다. 성공은 `AUTOMATED_PASS`, 실행 중 실패는 `AUTOMATED_FAIL`이다.

한글 2024 실물 비교, 외부망·네트워크 차단 환경, 물리 프린터, 편집기 GUI 및 깨끗한 Windows 설치는 `manualChecks`에서 `NOT_RUN`으로 남긴다. 해당 환경의 근거는 별도로 남기고 릴리스 검수 기록에서 함께 검토한다. [비교용 문서](evidence/native-rust/nr-08-authoring-case.md) · [설치 및 업데이트 검수](native-editor-portable-package.md#설치-및-업데이트-검수)

검증한 실제 보고서 `build/rhwp-wrap/native-release-check-qa-98d7b1ba/release-check.json`의 SHA-256은 `33a28127c3507c18ac71cabd3793a37992fd40d6e41f2910413b1ae0c2c8f56c`다. 동작 오류 검사는 기존 출력, 잘못된 지문과 잠금 영수증, 독립 PDF 검사기의 제한 시간을 확인했다.

## 검증 빌드 캐시

`Verify-NativeReleaseCheckpoint.ps1`은 연결된 worktree에서 메인 작업 폴더의 `build/cargo-cache/windows-gnu-release-checkpoint`를 공유한다. 릴리스와 키보드 시험의 Cargo 빌드는 실행 파일 복사까지 잠금으로 보호한다. 다른 캐시는 `-ReleaseCacheDirectory`, 기준 커밋과 일치하는 별도 준비 엔진은 `-EngineSourceDirectory`로 지정한다. 검증 폴더에는 Cargo 로그, 배포용 실행 파일, 키보드 시험 로그, 엔진 매니페스트와 재현 지문을 남긴다. `-PrepareOnly`는 후속 재현을 위해 소스를 출력 폴더에 남긴다.

수동 검증 배치도 [공용 실행기](../scripts/Invoke-NativeVerificationBatch.ps1)를 사용한다. `-Commit`에 기준 커밋, `-CacheKey`에 호환되는 도구 체인·타깃·프로필의 이름, `-Inputs`에 패치 지문과 시험 인자를 전달한다. `-Run`은 보존 폴더, 전용 임시 폴더, 공유 Cargo 경로를 차례로 받는다. Cargo에는 세 번째 경로를 `--target-dir`로 전달하고, 로그·필수 시료·배포본은 첫 번째 경로에 저장한다. 임시 소스와 테스트 EXE는 두 번째 경로에 둔다. 검증 실패도 예외로 반환하면 실행기가 실패 영수증을 남기고 자기 임시 폴더를 정리한다. 여러 배치가 동일한 Cargo 출력 이름을 재사용할 때는 빌드와 실행 파일 복사를 함께 잠그거나 Cargo JSON이 보고한 배치별 실행 파일을 사용한다.

공유하지 않는 검증은 두 실행기에서 `-IsolatedCache`를 지정한다. 해당 배치의 임시 폴더 안에 전용 Cargo 캐시를 만들고 `CARGO_TARGET_DIR`로 설정한다. 배치가 성공하거나 실패하면 임시 소스와 캐시를 함께 정리한다. `-PrepareOnly`는 다음 실행에 사용할 준비 소스를 남기는 모드다. 프로세스를 강제 종료하면 배치 종료 정리가 실행되지 않을 수 있다.

검증한 엔진을 배치마다 복사할 필요가 없는 경우에는 [엔진 경로 설정 스크립트](../scripts/Set-NativeVerificationEnginePaths.ps1)를 사용할 수 있다. 아카이브를 푼 배치 전용 소스와 정본 `build/rhwp-engine/source-<id>`의 경로, 미리 검증한 엔진 매니페스트 SHA-256을 전달한다. 배치 소스의 Cargo 매니페스트 두 개만 고정 엔진을 참조하게 바꾸며, 원본·변경 매니페스트와 잠금 파일 지문을 반환한다. 반환값은 배치의 재현 정보로 보관한다.

## 통합 회귀와 변경 영향

바뀐 파일에서 다시 돌릴 시험 표적을 고르고, 래퍼 단독·패키지 CLI 실경로·한글 비교 결과를 같은 엔진 지문과 문서 SHA-256으로 묶는 절차는 [통합 회귀와 모듈별 변경 영향 검증](native-editor-change-impact.md)에 있다.
