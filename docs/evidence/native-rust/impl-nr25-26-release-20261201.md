# NR-25·NR-26·NR-07 배포·출시 검수 구현 노트

2026-12-01 · 브랜치 `claude/nr25-26-release-c10d88` · 기준 `e9481b385` · 대상 N045, R15, N041, N042

이 세션은 스크립트와 문서를 작성만 했다. Cargo 빌드, Windows GUI 시험, 패키징·설치 스크립트, 새로 쓴 스크립트는 하나도 실행하지 않았다. 이 PC에는 PowerShell 7이 없어 새 스크립트는 Windows PowerShell 5.1 파서로 구문만 확인했다(오류 0건). 아래 "합본에서 실행"의 명령은 통합 담당이 합본 빌드 뒤에 실행한다.

## 한글 2024 설치 조회 (읽기 전용)

2026-12-01 이 PC에서 레지스트리와 폴더만 조회했다. 한글 2024는 설치되어 있지 않다.

| 조회 대상 | 결과 |
| --- | --- |
| `HKLM\SOFTWARE\HNC`, `HKLM\SOFTWARE\WOW6432Node\HNC`, `HKCU\SOFTWARE\HNC` | 없음 |
| ProgID `HWPFrame.HwpObject` (HKLM·HKCU·HKCR, WOW6432Node 포함), `Hwp.Document` | 없음 |
| `App Paths\Hwp.exe` (64·32비트) | 없음 |
| 제거 목록의 Hancom·HNC·한글·한컴 항목 | 없음 |
| `Program Files\HNC`, `Program Files (x86)\HNC`, `%LOCALAPPDATA%\HNC`, `%APPDATA%\HNC`, `%ProgramData%\HNC` | 없음 |
| `.hwp`·`.hwpx` 클래스 등록 | 없음. 사용자 OpenWithList에는 `jueony-editor.exe`만 있음 |
| PowerShell 7 (`pwsh.exe`) | 없음. Windows PowerShell 5.1.26100만 있음 |

따라서 N041·N042는 이 PC에서 실행할 수 없고, 설치되어 있었더라도 이번 지시에 따라 실행하지 않는다.

## N045 · 기관 배포용 완전 오프라인 자산/허용 서버 정책 — 구현 완료, 합본·기관 PC 실행 대기

### 이미 있던 것

키트 생성(`New-NativeEditorOfflineKit.ps1`), 선언 기반 자산·고지·실행 경로·정책 목적지 감사(`Test-NativeEditorInstitutionKit.ps1`), 설치 스크립트의 정책 경로·SHA 전달, 앱의 정책 해석과 전송 전 차단, `jueony-workspace inspect-institution-policy`.

### 이번에 채운 것

| 빈 곳 | 구현 |
| --- | --- |
| 외부 주소 분류가 선언에 적힌 값에만 의존했다. 실제 EXE에 들어 있는 주소는 보지 않았다 | `Test-NativeEditorOfflineEndpoints.ps1`: 키트의 모든 파일 바이트에서 주소 문자열(ASCII·UTF-16·퍼센트 인코딩)과 제품 서비스 호스트 이름을 찾아 `service`·`reference`·`loopback`으로 분류. 분류표에 없는 호스트는 중단 |
| 정책 없는 키트도 통과했다 | 패키지에 모델 끝점이 들어 있으면 기관 정책이 있어야 통과. 정책 밖 끝점(Google 데스크톱 로그인)은 선언하거나 명시 승인해야 통과 |
| 감사는 통과하지만 제품 해석기가 거절하는 정책이 가능했다 | 규칙의 공급자·모델·주소를 제품의 실제 전송 주소와 글자 단위로 대조. 선언한 서비스 주소도 제품 끝점이어야 함 |
| 선언 파일을 손으로 만들었다 | `New-NativeEditorInstitutionDeclaration.ps1`: 패키지·Poppler·정책·도구에서 선언 생성 |
| 기관 PC에 감사 도구가 없었다 | `New-NativeEditorOfflineKit.ps1 -IncludeInstitutionTools`: 감사·실행·시작 도구와 분류표를 키트에 넣고, 게시 전에 끝점 감사까지 통과해야 함 |
| 오프라인 실행을 확인하는 절차가 없었다 | `Test-NativeEditorOfflineRun.ps1`: 네트워크 상태 기록, 설치, CLI 검사·변환·PDF, 정책 해석, 편집기 열기·닫기, 편집기 프로세스의 TCP 상대 표집 |
| 허용 서버 연결을 확인하는 절차가 없었다 | `Test-NativeEditorAllowedServers.ps1 -Probe`: 허용 호스트의 이름 풀이·TCP 443·TLS 검증. 요청·키·문서 내용은 보내지 않음 |
| 정책을 물리고 여는 진입점이 설치 명령뿐이었다 | `Start-NativeEditorInstitution.ps1`: 시작할 때마다 키트를 감사하고 정책 경로·SHA와 함께 설치본을 연다 |

### 바꾼 파일

- 새 파일: `scripts/Test-NativeEditorOfflineEndpoints.ps1`, `scripts/New-NativeEditorInstitutionDeclaration.ps1`, `scripts/Test-NativeEditorOfflineRun.ps1`, `scripts/Test-NativeEditorAllowedServers.ps1`, `scripts/Start-NativeEditorInstitution.ps1`, `scripts/test-native-editor-offline-endpoints.ps1`, `scripts/native-offline/endpoint-classification.json`, `scripts/native-offline/institution-tools.json`, `docs/native-editor-institution-offline.md`
- 기존 파일: `scripts/New-NativeEditorOfflineKit.ps1`(선택 매개변수 `-IncludeInstitutionTools`, `-AcknowledgedEndpointId`와 결과 필드 두 개 추가. 기본 동작은 그대로), `docs/native-editor-portable-package.md`(링크 한 문단)

### 합본에서 실행

```powershell
# 1. 합성 회귀 10가지. 기존 두 회귀도 그대로 통과해야 한다.
pwsh -File scripts/test-native-editor-offline-endpoints.ps1 -ScratchDirectory build/rhwp-wrap/offline-endpoints-qa
pwsh -File scripts/test-native-editor-institution-kit.ps1 -ScratchDirectory build/rhwp-wrap/institution-kit-qa
pwsh -File scripts/test-package-native-editor.ps1 -ScratchDirectory build/rhwp-wrap/portable-package-qa

# 2. 실제 릴리스 패키지의 주소 목록 조사(도구 없이 만든 선언과 키트에 대해).
& ./scripts/Test-NativeEditorOfflineEndpoints.ps1 -KitDirectory $kit -Declaration $declaration `
  -ExpectedDeclarationSha256 $declarationSha256 -InventoryOnly | ConvertTo-Json -Depth 8
```

2번에서 `Failures`에 `Unclassified host`가 나오면 그 호스트를 제품이 어떻게 쓰는지 확인한 뒤 `endpoint-classification.json`에 근거와 함께 추가한다. 그다음 [기관 키트 문서](../../native-editor-institution-offline.md)의 순서(선언 → 도구 포함 키트 → 기관 PC 세 검사 → 시작)를 따른다.

### 못 끝낸 것과 이유

- 실제 릴리스 EXE의 주소 목록 조사: 이 worktree에는 빌드 산출물이 없다. 분류표의 참고 호스트는 소스와 고지를 읽고 만든 초기값이라 첫 조사에서 추가가 필요할 수 있다.
- 깨끗한 기관 Windows의 오프라인 실행과 기관망의 허용 서버 연결: 해당 환경이 필요하다. 완료 기준(`깨끗한 기관 Windows의 오프라인 실행 및 허용 서버 연결`)은 그 실행 결과가 있어야 충족된다.
- EXE를 직접 실행하면 정책 없이 동작한다: 앱이 정책 환경 변수가 없을 때 일반 경로로 동작하기 때문이다(`institutional_policy.rs`의 `check_configured_request`). 스크립트로는 시작 스크립트 배포까지만 강제할 수 있다. 설치 폴더의 기관 표식을 앱이 읽게 하는 변경은 `apps/editor-native/src/`와 패키지 파일 목록(`Package-NativeEditor.ps1`)을 고쳐야 해 이번 범위 밖이다. 후속 작업으로 남긴다.
- 다른 세션(NR-20 계정)이 새 로그인·모델 끝점을 추가하면 `endpoint-classification.json`의 `serviceEndpoints`에 추가해야 한다. 추가하지 않으면 새 호스트가 주소 문자열로 들어 있는 경우 감사가 중단하고(의도한 동작), 호스트 이름만 들어 있는 경우에는 감지하지 못한다.

## N041 · 독립 한글에서 복합 코퍼스 일괄 검수 — 키트 준비, 외부 환경 필요

한글 2024에서 실행하기 전까지 완료가 아니다. 이번에는 한글이 있는 PC에서 그대로 돌릴 수 있는 키트만 만들었다. 절차 전문은 [한글 2024 복합 코퍼스 일괄 검수 키트](../../native-editor-hancom-audit.md)에 있다.

### 만든 것

| 파일 | 역할 |
| --- | --- |
| `scripts/hancom-audit/corpus.json` | 코퍼스 10사례 × HWP·HWPX. 사례별 생성기, 기대 쪽·표·셀 수, 원문 표식, 한글에서 넣을 표식, 용지 |
| `scripts/hancom-audit/Get-HancomEnvironment.ps1` | 읽기 전용 환경 조회: 한글 등록·실행 파일 판본과 SHA-256, 보안 모듈 등록, 글꼴 지문, 프린터 |
| `scripts/hancom-audit/HancomAutomation.psm1` | `HWPFrame.HwpObject` 열기·쪽 수·본문·표식 입력·저장·PDF·닫기, 엔진 지문 계산, 묶음 검증 |
| `scripts/hancom-audit/New-HancomAuditBundle.ps1` | 빌드 PC에서 패키지와 코퍼스 문서를 검증해 묶음(`bundle.json`, 문서, Jueony PDF 기준)을 만든다 |
| `scripts/hancom-audit/Invoke-HancomCorpusAudit.ps1` | 한글 PC에서 사본 열기 → 표식 문단 추가 → 같은 형식 저장 → PDF → 재열기. 자동화·수동 두 방식 |
| `scripts/hancom-audit/Compare-HancomRoundTrip.ps1` | 한글이 저장한 파일을 같은 패키지의 `jueony-doc.exe`로 다시 열어 쪽·표·셀·배치 검사·표식·원문 대조와 차이 분류 |
| `docs/native-editor-hancom-audit.md` | 운영자 절차, 상태 값, 미검증 가정, 완료 판정 기준 |

스크립트는 Windows PowerShell 5.1과 7에서 모두 실행되게 썼다(한글 PC에 PowerShell 7이 없을 수 있다). 모든 결과에 엔진 지문 ID(`commit`, `sourceId`, `patchCount`, `sourceManifestSha256`을 LF로 이은 문자열의 SHA-256), 패키지 매니페스트 SHA-256, 한글 판본·실행 파일 SHA-256, 글꼴 지문이 붙는다.

### 한글 2024 PC에서 실행할 절차

1. 빌드 PC(합본 빌드 뒤): 코퍼스 문서를 한 폴더에 모으고 묶음을 만든다.

   ```powershell
   powershell -NoProfile -File scripts/hancom-audit/New-HancomAuditBundle.ps1 -PackageDirectory $packageDirectory -ExpectedManifestSha256 $trustedManifestSha256 -CorpusDirectory build/hancom-audit/corpus -OutputDirectory build/hancom-audit/bundle
   ```

2. 한글 PC: 묶음 폴더와 `scripts/hancom-audit` 폴더를 로컬 디스크에 복사하고, 환경을 확인한 뒤 한 문서로 자동화 호출부터 검증한다.

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File .\hancom-audit\Get-HancomEnvironment.ps1 -CorpusManifest .\bundle\corpus.json -OutputPath .\hancom-environment.json -RequireHangul2024
   ```

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File .\hancom-audit\Invoke-HancomCorpusAudit.ps1 -BundleDirectory .\bundle -OutputDirectory .\hancom-run-probe -CaseId blank -Visible
   ```

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File .\hancom-audit\Invoke-HancomCorpusAudit.ps1 -BundleDirectory .\bundle -OutputDirectory .\hancom-run -Visible
   ```

   자동화 호출이 맞지 않으면 `-Mode Manual`로 같은 절차를 사람이 한글 화면에서 수행한다. 파일 접근 허용 창이 뜨면 허용한다.

3. 비교(Jueony 패키지와 Poppler `pdftotext.exe`가 있는 PC):

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/hancom-audit/Compare-HancomRoundTrip.ps1 -BundleDirectory build/hancom-audit/bundle -HancomRunDirectory build/hancom-audit/hancom-run -JueonyCli $packageDirectory/jueony-doc.exe -PdfToText $pdfToText -OutputDirectory build/hancom-audit/comparison
   ```

   `comparison.json`의 `status`가 `HANCOM_AUDIT_PASS`이거나 모든 `DIFF`에 허용 사유·결함 번호가 붙어야 완료다.

### 못 끝낸 것과 이유

- 실행 자체: 이 PC에 한글 2024가 없다.
- 한글 자동화 호출(`Open`, `SaveAs`, `GetTextFile`, `HAction`, 인쇄 매개변수 등)은 설치본 없이 작성해 검증하지 못했다. 가정 목록은 문서의 "미검증 가정" 표에 있다. 각 함수는 반환값 대신 파일 존재·서명·재열기로 결과를 확인하고, 수동 방식으로도 같은 결과 파일을 만들 수 있다.
- 코퍼스 10사례 중 3사례(`mixed-paper-sections`, `explicit-font-runs`, `composite-body-field-table-picture`)는 저장소에 생성기가 없다. 앱 예제를 새로 쓰면 다른 세션의 API 변경과 충돌해 합본 빌드를 깨뜨릴 수 있어 만들지 않았다. 합본 빌드에서 문서를 만들어 넣어야 하며, 비워 두면 `NOT_RUN`으로 남아 전체가 `HANCOM_AUDIT_PASS`가 되지 않는다.
- 시험 원본을 그대로 쓰는 3사례(`field-click-here`, `picture-caption`, `nested-table-pictures`)는 래퍼 저장 경로를 거쳤다는 근거가 저장소에 없어 `wrapperSaved`에 그 사실을 남겼다. 기대값은 묶음 생성 때 관측값으로 봉인한다.

## N042 · 한글·Jueony 인쇄/PDF 조판 비교 — 키트 준비, 외부 환경 필요

한글 2024에서 실행하기 전까지 완료가 아니다. 절차 전문은 [한글·Jueony 인쇄/PDF 조판 비교 키트](../../native-editor-hancom-print-comparison.md)에 있다. N041과 같은 묶음을 쓰며, 묶음의 `jueony-pdf/`가 편집 전 문서의 Jueony 조판 기준이다.

### 만든 것

| 파일 | 역할 |
| --- | --- |
| `scripts/hancom-audit/Export-HancomPrintSet.ps1` | 한글 PC에서 묶음 사본을 편집 없이 열어 PDF로 저장하고, 선택하면 PDF 프린터로도 인쇄한다. 같은 PC에서 Jueony PDF를 다시 만들 수도 있다. 자동화·수동 두 방식 |
| `scripts/hancom-audit/Compare-HancomPrintLayout.ps1` | Poppler로 두 PDF의 쪽 수, 용지·방향, 추출 텍스트, 글줄 나눔, 쪽 나눔, 표식 단어 위치, 글꼴, 생산자, 선택 래스터를 비교하고 결함을 분류한다 |
| `scripts/hancom-audit/tolerances.json` | 엄격한 기본 허용값, 생산자 규칙, 승인된 예외 칸 |
| `scripts/hancom-audit/tolerance-record.template.md` | 허용 오차 기록 양식과 `tolerances.json`으로 옮기는 법 |
| `scripts/hancom-audit/physical-print-record.template.md` | 물리 프린터 실측 기록 양식(mm) |
| `docs/native-editor-hancom-print-comparison.md` | 운영자 절차, 결함 분류, 미검증 가정, 완료 판정 기준 |

교차 생산자와 글꼴 지문은 fail-closed다. 생산자 규칙에 맞지 않거나 글꼴 계열이 승인 없이 다르면 사례가 `BLOCKED`가 되어 전체가 `HANCOM_AUDIT_FAIL`이다. 기본값보다 느슨한 허용값은 승인 기록이 없으면 스크립트가 거절한다.

### 한글 2024 PC에서 실행할 절차

1. 빌드 PC에서 N041과 같은 묶음을 만든다(위 N041 절차 1).
2. 한글 PC에서 PDF를 모은다. 인쇄 경로도 보려면 `-PrinterName "Hancom PDF"`를 붙인다.

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File .\hancom-audit\Export-HancomPrintSet.ps1 -BundleDirectory .\bundle -OutputDirectory .\hancom-print-probe -CaseId blank -Visible
   ```

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File .\hancom-audit\Export-HancomPrintSet.ps1 -BundleDirectory .\bundle -OutputDirectory .\hancom-print -Visible
   ```

3. Poppler가 있는 PC에서 비교한다.

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/hancom-audit/Compare-HancomPrintLayout.ps1 -BundleDirectory build/hancom-audit/bundle -HancomPrintDirectory build/hancom-audit/hancom-print -PdfInfo $pdfInfo -PdfToText $pdfToText -PdfFonts $pdfFonts -PdfToPpm $pdfToPpm -OutputDirectory build/hancom-audit/print-comparison
   ```

4. 첫 실행에서 `PRODUCER_UNVERIFIED`가 나오면 `comparison.json`의 `metrics.producerJueony`·`producerHancom`·`creatorHancom`을 확인해 `tolerances.json`의 `producers`를 실제 값으로 고친다.
5. 같은 프린터로 두 프로그램의 실물을 인쇄해 물리 인쇄 기록 양식을 채운다.

### 못 끝낸 것과 이유

- 실행 자체: 이 PC에 한글 2024가 없다.
- 한글의 PDF 저장·인쇄 자동화 호출, 두 생산자의 실제 `Producer`·`Creator` 문자열, 한글 PDF에서 `pdftotext -bbox-layout`·`pdffonts`가 내는 출력 형식은 확인하지 못한 가정이다. 문서의 "미검증 가정" 표에 있다. 생산자 규칙이 틀리면 통과하지 않고 `BLOCKED`로 멈춘다.
- 용지 비교는 `corpus.json`의 쪽별 `printChecks.pages`를 쓴다. 생성기가 없는 세 사례와 기대값을 묶음 때 봉인하는 사례는 용지 기대값이 비어 있어 두 PDF끼리와 묶음의 쪽 정의로만 비교한다.

## R15 · 통합 회귀와 모듈별 변경 영향 검증 — 구현 완료, 합본 실행 대기

절차 전문은 [통합 회귀와 모듈별 변경 영향 검증](../../native-editor-change-impact.md)에 있다.

### 이미 있던 것

기능별 Windows 검수 스크립트, `Verify-NativeR15Desktop.ps1`의 Win32 스위트, 공용 배치 실행기, 패키지 매니페스트의 엔진 기록. 이들을 하나의 엔진 지문과 같은 문서에 묶는 실행기와 변경 영향 대응은 없었다.

### 이번에 채운 것

| 빈 곳 | 구현 |
| --- | --- |
| 래퍼·앱·한글 결과를 같은 엔진으로 묶는 기준이 없었다 | `Get-NativeEngineFingerprint.ps1`: `engineFingerprintId` = SHA-256(`commit` LF `sourceId` LF `patchCount` LF `sourceManifestSha256`). 준비 엔진과 패키지가 다르면 중단. 래퍼·앱 크레이트 버전, `Cargo.lock`, Git 트리 ID도 기록. 한글 키트도 같은 식을 쓴다 |
| 바뀐 모듈에서 돌릴 시험을 고르는 방법이 없었다 | `scripts/native-verification/change-impact-map.json`: 4개 층(wrapper, app, package, hancom) 표적 61개와 경로 규칙 38개. 규칙이 없는 소스 파일은 전체 회귀로 돌아간다. `Get-NativeChangeImpact.ps1`이 Git 비교나 경로 목록에서 표적과 실행 명령을 만든다 |
| 같은 문서에서 래퍼 단독과 실제 앱 경로의 정상·실패 결과를 함께 남기지 않았다 | `Invoke-NativeIntegratedRegression.ps1`: 고른 Cargo 표적, 래퍼 단독 probe(`r15_corpus_roundtrip.rs`를 `rustc`로 따로 컴파일해 열기·쪽 수·같은 형식 인코딩·다시 열기·손상 사본 거절), 패키지 `jueony-doc.exe`의 정상 단계(검사·배치 검사·두 형식 변환과 다시 열기·PDF)와 실패 기대 단계(범위 밖 쪽, 기존 출력, 손상 원본)를 문서 SHA-256별로 기록. 같은 문서의 래퍼와 앱 쪽 수가 다르면 실패 |
| 한글 결과를 따로 공개하는 칸이 없었다 | 한글 `comparison.json`은 엔진 지문과 패키지 매니페스트가 같을 때만 읽고 `hancomStatus`로만 공개한다. 자동 판정에 섞지 않는다 |
| 대응표가 낡는 것을 막을 장치가 없었다 | `test-native-change-impact.ps1`: 규칙 패턴·시험 파일·필터·스크립트 존재와 예시 선택을 정적으로 확인 |

작성 중에 대응표의 시험 파일 이름과 필터를 저장소 소스와 한 번 대조했다(읽기만 함). 없는 것은 아직 만들지 않은 자기 검사 스크립트 하나뿐이었고 지금은 만들었다.

### 바꾼 파일

- 새 파일: `scripts/Get-NativeEngineFingerprint.ps1`, `scripts/Get-NativeChangeImpact.ps1`, `scripts/Invoke-NativeIntegratedRegression.ps1`, `scripts/test-native-change-impact.ps1`, `scripts/native-verification/change-impact-map.json`, `scripts/native-verification/r15_corpus_roundtrip.rs`(Cargo가 빌드하지 않는 probe 원본), `docs/native-editor-change-impact.md`
- 기존 파일: `docs/native-editor-release-check.md`(끝에 링크 한 문단)

### 합본에서 실행

```powershell
pwsh -File scripts/test-native-change-impact.ps1

& ./scripts/Get-NativeEngineFingerprint.ps1 -EngineDirectory build/rhwp-wrap/pinned-rhwp `
  -PackageDirectory $packageDirectory -ExpectedManifestSha256 $trustedManifestSha256 `
  -OutputPath build/rhwp-wrap/r15/fingerprint.json

& ./scripts/Get-NativeChangeImpact.ps1 -BaseRef e9481b385 -HeadRef HEAD -OutputPath build/rhwp-wrap/r15/impact.json

& ./scripts/Invoke-NativeIntegratedRegression.ps1 -FingerprintPath build/rhwp-wrap/r15/fingerprint.json `
  -ImpactPath build/rhwp-wrap/r15/impact.json `
  -PackageDirectory $packageDirectory -ExpectedManifestSha256 $trustedManifestSha256 `
  -CorpusDirectory build/hancom-audit/corpus -PdfInfo $pdfInfo `
  -OutputDirectory build/rhwp-wrap/r15/integrated-1
```

출시 전에는 `-ImpactPath` 대신 `-Full`. 한글 결과가 생기면 `-HancomN041Result`, `-HancomN042Result`를 더한다. 묶음 폴더가 있으면 `-CorpusDirectory` 대신 `-BundleDirectory`를 쓴다.

### 못 끝낸 것과 이유

- 실행: 이 worktree에는 준비된 엔진, `.tools`, 패키지가 없다. 첫 실행에서 대응표의 Cargo 필터 일부가 시험을 고르지 못하면 `NO_TESTS`로 실패하며, 그때 필터를 고쳐야 한다.
- 래퍼 단독 probe는 `rustc`로 래퍼 rlib에 직접 링크하는 방식이라 합본 Cargo 산출물의 의존 경로가 예상과 다르면 컴파일되지 않을 수 있다. 실패는 보고서에 기록되고 자동 판정이 실패한다.
- 원래 범위의 "가짜와 실제 adapter 계약 일치"는 기존 Cargo 시험 묶음이 다루며, 이번 묶음이 새로 확인하는 항목은 아니다.
- 패키지 층의 스크립트 표적(설치, 기관 키트, 코퍼스 검수 등)은 입력이 표적마다 달라 명령만 기록하고 실행하지 않는다(`DELEGATED`).

## 커밋

| 커밋 | 내용 |
| --- | --- |
| `805c51c50` | N045 끝점 감사·기관 시작·오프라인 실행·허용 서버 점검 |
| `29fbc39df` | N045 오프라인 실행 보고서 보강 |
| `8ad05d708` | N041 한글 2024 코퍼스 검수 키트 |
| `5698c75fe` | R15 엔진 지문·변경 영향·통합 회귀 |
| `3aca14c54` | N042 인쇄/PDF 조판 비교 키트 |

## 통합 때 충돌할 수 있는 공유 파일

- `scripts/New-NativeEditorOfflineKit.ps1`: 선택 매개변수 두 개와 단계 두 개, 결과 필드 두 개를 추가했다. 다른 세션이 이 파일을 고쳤다면 줄 단위 병합이 필요할 수 있다.
- `docs/native-editor-portable-package.md`, `docs/native-editor-release-check.md`: 각각 한 문단 추가.
- `scripts/native-offline/endpoint-classification.json`: 다른 세션이 새 네트워크 호스트(예: NR-20 계정의 로그인 주소)를 제품에 넣었다면 이 파일에 같은 호스트를 추가해야 기관 키트 감사가 통과한다.
- `scripts/native-verification/change-impact-map.json`: 다른 세션이 새 소스 모듈을 만들었다면 규칙에 경로를 추가해야 표적이 좁혀진다. 추가하지 않아도 전체 회귀가 골라지므로 틀린 결과는 나오지 않는다.

앱 소스(`apps/editor-native/src/`)와 래퍼 소스, Cargo 파일, 금지 목록의 문서는 바꾸지 않았다.

## 통합 브랜치 반영 (R15 대응표 갱신)

통합 담당 요청으로 `claude/native-integration-20261201`(`449666f82`)을 이 브랜치에 합쳤다(빨리 감기). 합친 트리에서 변경 영향 대응표를 다시 대조했다(읽기만 함).

- 다른 세션이 새로 만든 소스 32개가 어느 규칙에도 맞지 않아 전체 회귀로만 덮였다. 셸 분리(R12)로 `window.rs`에서 나온 `window_*.rs` 16개와 단축키·명령 대응·모달·화면 맞춤·환경 기본값·검토 구조·작업 반복 확장, 래퍼의 글자 스타일 연결·스타일 자원 복사·이야기 증거·병합 표 격자 모듈이다. 각 파일을 기능 규칙에 넣었다. 예: 문서 열기는 창 핵심, 찾기·최근 문서·글 가져오기·빠른 메뉴·단축키·확대는 셸, 인쇄 출력은 인쇄·PDF, 개체 명령·묶음 강조는 개체, 중첩 캡션 수명은 표, Google 계정은 모델 실행부.
- 새 단위 시험 모듈을 해당 Cargo 표적 필터에 더했고, 새 통합 시험 파일 9개를 앱 통합 시험 묶음에 넣었다.
- 다시 대조한 결과 모든 시험 파일·필터가 소스에 있고, 모든 규칙 패턴이 추적 파일을 가리키며, 전체 회귀로만 덮이는 Rust 소스와 어느 표적에도 없는 통합 시험 파일은 0개다.
- `Verify-NativeR15Desktop.ps1`의 `-DocumentApprovalsAndReferences` 스위트가 없는 시험 이름(`native_openai_bookmark_delete_loopback`)을 가리키고 있었다. 합치기 전 기준 `e9481b385`에서도 같았다. 실제 이름 `native_openai_bookmark_delete_release_menu`로 한 줄 고쳤다.

## R02·R03·G003 이름 붙은 검사와 R15 Cargo 기록 (통합 7b9ea39ba 기준)

통합 브랜치 `7b9ea39ba`를 합친 뒤(빨리 감기) 통합 실행이 ID로 찾을 수 있도록 검사 이름 앞에 소문자 ID를 붙였다. 빌드·테스트는 하지 않았고, 대응표 대조와 래퍼 공개 경계 검사의 모형 실행(PowerShell로 같은 규칙을 현재 소스에 적용, 위반 0건)만 했다.

| ID | 검사 | 위치 |
| --- | --- | --- |
| R02 | 편집기·이력 매니페스트에 엔진 직접·별칭·하위 표 선언 없음, 두 `Cargo.lock`에서 엔진에 의존하는 패키지는 `rhwp-wrap` 하나, 편집기 소스·시험·예제에 엔진 크레이트 경로 없음, 래퍼가 어댑터에서 재노출하는 타입과 `lib.rs` 공개 서명에 엔진 타입 없음, 외부 소비자가 파사드 타입만으로 두 형식 열기·조판·재인코딩. 각 스캐너의 합성 거절 사례 포함, 9건 | `apps/editor-native/tests/r02_module_boundary.rs` |
| R03 | `open()`마다 독립 호스트, 명령 한 번에 판 하나와 실행 취소 한 단계, 새 파일 저장 한 번에 문서 파일 하나, 거절된 열기·저장 뒤 파일 없음과 편집기·문서 유지, 닫은 문서만 해제. 5건. 격리 Win32의 창 닫기 요청 수명과 첫 프레임 실패 정리는 기존 검사를 부르는 `r03_` 별칭 2건 | `apps/editor-native/tests/r03_composition_root.rs`, `src/window_tabs_test.rs` |
| G003 | 실제 HWND에서 빈 쪽을 96·144 DPI로 그리고(대상 유지), 장치 대상 손실 뒤 같은 픽셀로 다시 그림. 포커스 사례는 기존 검사를 부르는 `g003_` 별칭. 최소 실행기 `Verify-NativeWindowsMinimum.ps1`에 `blank_page` 사례 추가 | `src/render/target_loss_test.rs`, `src/window_tabs_test.rs` |
| R15 | 같은 문서(SHA-256)를 래퍼 단독과 편집기 파사드로 각각 열기·조판·같은 형식 재인코딩과 다시 열기(편집기는 다른 형식 변환도)하고, 손상 사본과 닫은 판의 거절을 기록. 두 층 쪽 수 일치, 엔진 지문(공용 식 고정 벡터 2개), 래퍼·앱 버전과 `Cargo.lock` 지문. 한글 결과는 같은 지문일 때만 `hancomStatus`로 따로 기록. 4건 | `apps/editor-native/tests/r15_regression_record.rs` |

R15 기록은 `JUEONY_R15_RECORD`에 새 파일 경로를 주면 JSON으로 남는다. 추가 코퍼스는 `JUEONY_R15_CORPUS`, 한글 결과는 `JUEONY_R15_HANCOM_N041`·`N042`로 넣는다. 한글 2024 비교는 외부 후속으로 남았다.

변경 영향 대응표도 새 통합 기준에 맞췄다. 새 시험 파일과 새로 합쳐진 모듈(셸 분리 `window_*.rs` 등 52개 파일)을 규칙과 표적에 넣었고, G003 실행기 표적과 규칙을 추가했다. 대조 결과 전체 회귀로만 덮이는 Rust 소스, 어느 표적에도 없는 통합 시험 파일, 소스에 없는 필터는 0개다.

컴파일하지 않은 새 시험이므로 합본 첫 실행에서 오류가 나면 이 세션이 고친다. 특히 G003 시험은 `Frame` 필드 목록을 그대로 적었으므로 다른 세션이 필드를 더하면 같은 파일의 기존 시험과 함께 고쳐야 한다.

## N036 · BM25·임베딩·하이브리드 비교 실험 하니스 (통합 963dd78f1 기준)

`apps/editor-native/tests/n036_retrieval_comparison.rs`. 빌드·실행하지 않았다.

- 같은 합성 코퍼스(`fixtures/rag-evaluation`, 논리 문서 16개·파일 21개·질문 22개)와 같은 업무 범위에서 네 방법을 돌린다. `question`은 제품 `TemporaryReferences::find_question`, `bm25`는 기존 `tests/support/rag_bm25.rs`, `embedding`은 같은 BM25 발췌 위의 결정적 대체 임베딩(부호 있는 해시 문자 2·3-gram, 512차원, L2 정규화, 코사인 하한 0.30), `hybrid`는 두 방법이 함께 돌려준 발췌의 RRF(`k=60`, 기존 Python 실험과 같은 정의)다.
- 방법·질문별로 첫 정답 문서 순위(평균 역순위 포함), 기대 근거 포함, 무답 질문의 빈 결과(오탐 수), 판본 질문의 최신·이전 판본 1위를 기록한다. `JUEONY_N036_RECORD`에 새 파일 경로를 주면 JSON 기록을 남긴다.
- `n036_` 시험 4건: 대체 임베딩의 결정성·정규화·겹침에 따른 순서, 하이브리드 융합 규칙, 순위·무답·판본 집계, 코퍼스 전체 비교. 코퍼스 비교는 모든 방법에서 질문 22·정답 있음 18·무답 4를 확인하고, 제품 질문 검색이 기존 코퍼스 시험의 기준(정답 1위 13 이상, 최신 판본 3 이상, 이전 판본 3, 무답 오탐 0)을 지키는지만 판정한다. 대체 임베딩과 하이브리드의 품질 수치는 기록만 하고 판정하지 않는다.

실제 임베딩 모델이 있어야 하는 것(기록의 `realModelRequired`에도 적었다):

1. 학습된 다국어 문장 임베딩(이전 로컬 E5 실측)의 검색 품질: 정답 순위, 무답 오탐, 판본 선호. 대체 임베딩은 문자열 겹침만 잰다.
2. 그 모델에 맞춘 코사인 하한. 대체 임베딩의 0.30과 E5의 0.80은 비교할 수 없다.
3. 실제 모델의 로딩·색인·질의 시간과 메모리(ONNX Runtime CPU). 대체 임베딩의 시간은 하니스 비용일 뿐이다.
4. 기관 배포용 모델·토크나이저 SHA-256, 라이선스, 폐쇄망 자산 검증.

변경 영향 대응표에 이 시험과 이번 통합에서 들어온 시험 파일 12개, `host_*_test.rs`를 넣었다. 대조 결과 표적에 없는 통합 시험 파일과 전체 회귀로만 덮이는 Rust 소스는 0개다.

## 대응표 누락 검사 (통합 222229d42 기준)

통합 브랜치 `222229d42`를 합친 뒤(빨리 감기) 대응표를 다시 대조했다. 새 소스 모듈(오늘 들어온 `<id>_agent_` 시험 모듈과 에이전트 포트 34개 포함)은 모두 기존 규칙에 맞았고 필터도 모두 소스에 있었다. 표적에 없던 통합 시험 5개(`g089_agent_basic_draft`, `native_g018_agent_refusal`, `native_reference_agent`, `native_g087_agent_recipe`, `nr13_section_layout_agent`)를 에이전트 문맥·매크로·쪽 개체 묶음에 넣었다.

디스크에 있는 시험 표적이 대응표에 없으면 실패하는 검사를 두 곳에 넣었다. Cargo 시험 `apps/editor-native/tests/r15_change_impact_map.rs`(`r15_` 3건)는 편집기와 래퍼의 `tests/<이름>.rs`·`tests/<이름>/main.rs`와 단위 시험이 있는 `src/bin` 실행 파일이 Cargo 표적의 `tests`·`bins`에 있는지, 대응표가 이름 붙인 표적이 실제로 있는지, 통합 시험 하나가 묶음 하나에만 있는지 확인한다. `scripts/test-native-change-impact.ps1`에도 같은 검사를 넣었다. 같은 규칙을 지금 트리에 읽기만 하여 적용한 결과 167개 표적이 모두 대응표에 있었고 중복과 없는 이름은 0개였다. 빌드·시험은 하지 않았다.

## 교차 검토 (통합 0d1c87e2d 기준, 빌드·실행 없음)

통합 `0d1c87e2d`를 합친 뒤(빨리 감기) 시험 35건을 현재 제품 코드·픽스처와 대조했다.

| 대상 | 건수 | 결과 |
| --- | ---: | --- |
| `tests/r02_module_boundary.rs` | 9 | 통과 예상. 편집기 매니페스트·두 `Cargo.lock`·소스에 엔진 직접 참조 없음, 래퍼 재노출 38개와 `lib.rs` 공개 서명에 상위 엔진 타입 없음을 같은 규칙으로 다시 확인 |
| `tests/r03_composition_root.rs` + `window_tabs_test.rs` `r03_` 별칭 | 5 + 2 | 통과 예상. 문서 ID는 프로세스 공용 카운터라 편집기 사이에서 항상 다르고 시험도 다름만 단정한다. 빈 문서 기록이 비어 있어 두 번째 Undo가 `HistoryUnavailable`, `.txt` 저장은 쓰기 전에 `InvalidTarget`, 저장 임시 폴더는 확장자가 없어 문서 파일 수에 들어가지 않음 |
| `render/target_loss_test.rs` `g003_` + 별칭 | 2 | 통과 예상. 캐럿이 없는 프레임은 캐럿 목록이 비고, DPI만 바뀌면 `SetDpi`로 같은 대상을 쓰며, 데스크톱에는 `fn` 포인터만 넘긴다 |
| `tests/r15_regression_record.rs` | 4 | 통과 예상. 래퍼 `open_document`·`layout`·`encode`와 파사드 메서드 서명 일치 |
| `tests/r15_change_impact_map.rs` | 3 | 통과 예상. 현재 트리에 같은 규칙을 적용하면 표적 167개 모두 대응표에 있고 중복·없는 이름 0, 전체 회귀로만 덮이는 소스 0, 필터·스크립트 누락 0 |
| `tests/n036_retrieval_comparison.rs` | 4 | 통과 예상. 제품 질문 검색 기준은 기존 코퍼스 시험의 단정과 같다 |
| nr11 `tests/nr11_style_list_acceptance.rs` (A008, A011~A015) | 6 | 통과 예상. 20개 파사드 메서드 서명, 오류 변형(없는 문단 `ParagraphNotFound`→`InvalidRange`, 기본 스타일 0·번호 있는 문단·글머리 있는 문단 `Unsupported`, 범위 밖 수준·시작 0 `InvalidRange`), 새 스타일의 다음 스타일=자기 자신, 정의 ID=개수+1, 같은 값 재적용 시 같은 판, Undo 순서를 래퍼 구현과 대조 |

고친 시험 0건, 의심되는 제품 결함 0건. 정적으로 확인할 수 없어 첫 실행에서 볼 가정은 다음과 같다: A008의 다시 연 HWP 스타일에서 `raw_data`와 다시 직렬화한 값이 같아야 다음 스타일을 바꿀 수 있다. A014는 다시 연 HWP의 `bullet_count`가 글머리 정의 수와 같아야 한다. G003은 빈 쪽 내부 픽셀이 정확히 흰색이어야 한다. R15는 앞 512바이트만 남긴 HWP를 래퍼와 편집기가 모두 오류로 거절해야 한다(공황이면 기록에 `panicked`로 남고 실패한다).

## 통합 충돌 해결 검토 (통합 8d35ffcbf 기준, 읽기만)

통합 `8d35ffcbf`를 합친 뒤(빨리 감기) 2026-12-01T23:00 이후 손으로 푼 병합 10건(`e2145e712` `41b601f5a` `d796717d2` `46c8bb8f6` `6f9f3317b` `fbd3b482e` `53597465a` `48b07d721` `8aa040aa7` `541258514`)의 `git show --cc` 덩어리와 현재 파일 전체를 함께 대조했다.

| 파일 | 확인한 것 | 결과 |
| --- | --- | --- |
| `document_menu.rs` | `MenuCommand` 435개의 이름·ID 중복, 표(`MENUS`·정렬·글꼴)에 빠진 변형, 팝업 안 라벨 중복, ID 시험 표의 `(id, 변형)`과 열거값·설치 여부, A021 순서(1865·1866·1669) | 이상 없음 |
| `window_menu_dispatch.rs` | `match command`(`_` 없음) 435갈래의 중복·누락·없는 변형, 부르는 `self.` 함수가 모두 정의됐는지 | 이상 없음 |
| `window_model_requests.rs` | `ModelCommand` 92개가 `let mut edit = match command`에 모두 있음, `openai_edit` 목록 = 그 `None` 갈래의 편집 변형(양쪽 차이는 읽기·초안 21개뿐), 요청 생성 사슬이 목록의 모든 변형을 자기 갈래로 받는지(머리말 생성·삭제, 중첩 3종, `TableGeometry(ColumnWidth)`가 일반 `TableGeometry`보다 앞), 고정 문구 `if`에 `table_geometry`, 구역 쪽·개요·번호·빈 표·본문 삽입은 각자 문구 검사 | 이상 없음 |
| `model_session.rs` | 확인 편집 `match`가 `PendingDocumentEdit` 51개를 한 번씩만 나열 | 이상 없음 |
| `window_agent_loop.rs` | 슬롯 필드와 `mod` 선언(`story`·`style_transfer`·`character_style`·`basic_draft`·`reference_question`), 바쁨 검사, `is_agent_loop_turn`과 `continue_agent_loop`이 같은 네 종류를 같은 순서로 라우팅, `window_model_completion.rs`에서 에이전트 갈래보다 앞서 끝나는 갈래 없음 | 이상 없음. `transfer_request` 필드가 없는 것은 병합 실수가 아니라 뒤 커밋 `49fd60154`가 N011·N013 요청을 `style_transfer`의 스레드 기록으로 옮긴 것(바쁨 검사에 이유 주석 있음) |
| `agent_context.rs` | 프로토콜 문구에 `unsupported` 줄과 `structures` 설명이 함께 있고, 디코더·`PROTOCOL_ACTIONS`(5개)와 일치 | 이상 없음 |
| `agent_loop.rs` | 가져오기 `AppliedStructure`·`WireError`가 정의돼 있고 둘 다 쓰임 | 이상 없음 |
| `window_model_agent_test.rs` | `#[path]` 27개 파일이 모두 있고 모듈 이름 중복 없음. `g070_`·`g089_` 두 모듈 모두 남음 | 이상 없음. `../tests/support/word_fixture.rs`는 네 곳에서 따로 포함하는 픽스처라 의도된 것 |

고친 것 0건. 의심 항목(병합 전부터 있던 것, 고치지 않음):

- `window_model_requests.rs`의 OpenAI가 아닌 모델 안내 두 사슬(`notice`, `unsupported_openai_model`)은 마지막 `else`가 "점 책갈피" 문구다. 그래서 중첩 표 3종, `TableRowSplit`, `SectionPaper`, `SectionColumns`, `ParagraphOutline`, `NumberingClone`, `BlankTable`, `HeaderFooterCreation`·`HeaderFooterDeletion`, `RectangleMerge`, `AssignTitles`를 OpenAI 외 모델로 요청하면 책갈피 안내가 뜬다. 두 병합 부모의 사슬을 비교하면 결과는 합집합(`section_layout`, `table_geometry` 줄 보존)이므로 병합이 만든 문제는 아니다. 문구만 틀리고 전송은 막힌다.

## R15 로컬 가능 부분: 래퍼 단독·앱 실경로를 같은 엔진 지문으로 대조 (통합 eab55fb02 기준)

빌드·시험은 돌리지 않았다. PowerShell 스크립트는 Windows PowerShell 5.1 파서로 문법만, 대응표는 5.1 `ConvertFrom-Json`으로 읽기만 확인했다. 시험 벡터는 Git Bash `sha256sum`으로 계산했다. 한글 2024 비교는 후속으로 남겼다.

| 항목 | 내용 |
| --- | --- |
| 공용 엔진 식별 | `engine/rhwp-wrap/tests/r15_support/engine_identity.rs`. 래퍼 시험과 편집기 시험이 `#[path]`로 같이 컴파일한다(에디션 2021·2024 공통 문법, let chain 없음). 기존 지문 식에 더해 `patchSetSha256`(준비 엔진 `patches`의 `name\tsha256\n` 서수 정렬 SHA-256), `checkoutPatchSetSha256`(`engine/patches/*.patch`), `patchSetMatchesCheckout`을 기록한다 |
| 래퍼 단독 기록 | `engine/rhwp-wrap/tests/r15_wrapper_record.rs`. 래퍼 `Cargo.lock`으로 따로 빌드한 래퍼가 공용 문서(추적 고정 문서 4개 + `JUEONY_R15_CORPUS`)를 열기·쪽 수·같은 형식 인코딩·다시 열기·손상 사본 거절로 기록하고 `JUEONY_R15_WRAPPER_RECORD`에 쓴다 |
| 앱 실경로 기록과 대조 | `apps/editor-native/tests/r15_regression_record.rs`. 파일 열기 → 같은 형식·다른 형식 새 파일 저장 → 별도 편집기로 다시 열기, 이미 있는 대상 거절(바이트 유지)·닫은 판·손상 파일 거절. 다른 형식이 쓰기 전에 `ContentLoss`로 거절되면 실제 문서에서는 정상으로 본다. 같은 바이너리의 래퍼 층과, 주어지면 단독 래퍼 기록과 지문·패치 집합·준비 매니페스트·잠근 엔진 버전·문서별 통과와 쪽 수를 대조해 `JUEONY_R15_COMPARISON`에 쓴다. 행마다 `hancom: "후속"` |
| 영향 시험 고르기 | `Get-NativeChangeImpact.ps1`, `test-native-change-impact.ps1`, `Get-NativeEngineFingerprint.ps1`을 PowerShell 5.1로 옮겼다(`-AsHashtable`, `utf8NoBOM`, `[Convert]::ToHexString` 제거). 스크립트 표적 명령은 `#requires -Version`을 읽어 `pwsh`/`powershell`을 고른다. 대응표에 `wrapper-it-r15-record` 표적과 `r15-records` 규칙을 더했다 |

시험(모두 `r15_`):

- 래퍼 `r15_wrapper_record`: `r15_wrapper_record_names_the_pinned_patch_set_and_passes_the_shared_documents`, `r15_patch_set_hash_is_order_free_and_matches_the_shared_vectors`, `r15_wrapper_record_compares_with_itself_and_not_with_another_engine`
- 편집기 `r15_regression_record` 새 시험: `r15_app_file_path_record_matches_the_wrapper_on_the_same_engine_and_documents`, `r15_layer_comparison_rejects_another_engine_a_stale_patch_set_or_a_disagreeing_document`
- 편집기 기존 시험 보강: `r15_engine_fingerprint_formula_matches_the_shared_vectors`(패치 집합 일치), `r15_record_ties_wrapper_app_and_engine_to_the_same_documents`(공용 문서 4개 추가), `r15_record_fails_a_document_on_layer_disagreement_or_an_accepted_bad_input`(쓰기 전 거절만 허용)
- 정적 자기 검사 `test-native-change-impact.ps1` 예시 2개 추가: R15 공용 파일이 두 기록 표적을 고르는지, 스크립트 실행 호스트가 맞는지

첫 실행에서 볼 가정: 공용 고정 문서 4개가 래퍼와 편집기에서 같은 쪽 수를 낸다. 같은 형식 새 파일 저장이 네 문서 모두 성공한다(기존 시험이 각각 저장·다시 열기를 함). 준비 엔진이 현재 `engine/patches`로 만들어졌다(아니면 `patchSetMatchesCheckout` 단정이 실패하고 엔진을 다시 준비하라는 메시지를 낸다). `Invoke-NativeIntegratedRegression.ps1`과 `-PackageDirectory`는 여전히 PowerShell 7이 필요하다.

## 대응표 누락 보충 (23차 59f256250 실패)

23차에서 `r15_every_test_target_on_disk_is_in_the_change_impact_map`이 NR-11의 새 통합 시험 `nr11_list_id_validation`이 대응표에 없다고 실패했다. 같은 NR-11 목록 시험 `nr11_style_list_acceptance`가 있는 `app-it-body` 묶음에 넣었다. 같은 규칙으로 정적으로 다시 세면 시험 표적 169개 모두 대응표에 있고, 없는 이름·중복은 0이다(실행하지 않음). 시험의 실패 메시지는 그대로 두어, 다른 세션이 시험 파일을 더하면 같은 안내로 대응표를 고치게 한다.
