# 한글 2024 복합 코퍼스 일괄 검수 키트 (N041)

[NR-26 작업 계획](149-native-rust-work-plan.md) · [검수 스크립트 폴더](../scripts/hancom-audit) · [코퍼스 목록](../scripts/hancom-audit/corpus.json) · [인쇄/PDF 조판 비교 키트 (N042)](native-editor-hancom-print-comparison.md) · [릴리스 자동 검수](native-editor-release-check.md)

Jueony(rhwp-wrap)로 저장한 HWP·HWPX를 독립 한글 2024에서 열고, 문서 끝에 표식 문단을 넣어 같은 형식으로 저장하고, PDF로 내보낸 뒤 다시 연다. 한글이 저장한 파일은 같은 패키지의 `jueony-doc.exe`로 다시 열어 쪽·표·셀 수, 배치 검사, 표식과 원문을 대조한다. 모든 결과에는 같은 엔진 지문 ID, 패키지 매니페스트 SHA-256, 한글 실행 파일 판본과 글꼴 지문이 붙는다.

**현재 상태: 완료.** 2026-12-04에 한글 2024(13.0.0.711) PC에서 20문서 모두 `HANCOM_AUDIT_PASS`를 얻었다. [실행 기록](evidence/native-rust/nr-26-n041-n042-hancom2024-20261204.md)

## 준비물

| 위치 | 필요한 것 |
| --- | --- |
| 빌드 PC | 통합 빌드로 만든 휴대 패키지(`jueony-doc.exe` 포함)와 별도로 보관한 패키지 매니페스트 SHA-256, 코퍼스 문서를 만든 폴더 |
| 한글 PC | 한글 2024, Windows PowerShell 5.1 이상, 빌드 PC에서 만든 묶음 폴더와 `scripts/hancom-audit` 폴더 사본 |
| 비교 PC | 묶음, 한글 PC의 결과 폴더, 같은 패키지의 `jueony-doc.exe`, Poppler `pdftotext.exe` |

스크립트는 PowerShell 5.1과 7에서 모두 실행된다. 비교 PC는 빌드 PC나 한글 PC와 같아도 된다. `pdftotext.exe`가 없으면 표식·원문 대조를 하지 못하므로 어떤 사례도 `PASS`가 되지 않는다.

## 코퍼스

`corpus.json`의 사례마다 HWP와 HWPX를 한 개씩 검수한다. 기대값은 저장소의 생성기·검수 스크립트·증거 문서에서 확인한 숫자만 적었다. 값이 `null`인 항목은 묶음을 만들 때 `jueony-doc inspect` 관측값으로 봉인하고 `expectedSource`에 그 사실을 남긴다.

| 사례 | 다루는 요소 | 원본을 얻는 방법 |
| --- | --- | --- |
| `body-table-header` | 본문 44문단, 쪽 경계, 2×2 표, 반복 머리말 | `verify_authoring_pair` 예제의 `a4.hwp`, `a4.hwpx` |
| `blank` | 빈 A4 한 쪽 | `release_fixture_assets` 예제의 `blank.*` |
| `picture` | 글자처럼 취급한 PNG 그림 | `release_fixture_assets` 예제의 `picture.*` |
| `indent` | 첫 줄 들여쓰기 24pt | `New-NativeIndentFixture.ps1`의 `indent.hwpx`, HWP는 예제 또는 묶음 스크립트의 `convert` |
| `mixed-paper-sections` | A4 세로와 Letter 가로, 네 문단 | 저장소의 `scripts/hancom-audit/fixtures/sections.hwp`와 `sections.hwpx`. [원본 생성 근거와 지문](evidence/native-rust/nr-07-cli-pdf-poppler.md) |
| `field-click-here` | 누름틀 한 개 | 저장소 시험 원본 `win32-input-field.*` (자동 사용) |
| `picture-caption` | 캡션이 붙은 그림 | 저장소 시험 원본 `picture-caption.*` (자동 사용) |
| `nested-table-pictures` | 두 쪽 중첩 표와 그림, 선언 글꼴 | 저장소 `nr17-multipage-nested.hwpx`, HWP는 묶음 스크립트의 `convert` |
| `explicit-font-runs` | 한 문단의 한글·라틴 글꼴 두 런 | `explicit-fonts.hwpx`의 함초롬바탕·함초롬돋움 두 런. 봉인된 CLI로 HWP를 만든다. |
| `composite-body-field-table-picture` | 두 쪽 본문, 누름틀·표·그림 | 기존 N016 합성 HWPX와 이 파일을 CLI로 변환한 HWP. 본문 마커, 표 3개, 누름틀 8개, 내장 PNG 2개를 대조한다. |

묶음을 만들 때 위 세 사례의 실제 구조를 확인하고 각 형식의 `syntheticStructure`에 기록한다. HWP는 봉인된 CLI로 다시 열어 HWPX로 내보낸 뒤 구조를 검사한다. 구조가 다르면 묶음 만들기가 실패한다. `wrapperSaved`의 `fixture-as-is`는 저장소의 원본 파일을 그대로 사용했음을 뜻한다.

## 1단계 · 묶음 만들기 (빌드 PC)

코퍼스 문서를 한 폴더에 모은다. 예제는 각각 새 폴더를 받으므로 만든 뒤 `corpus.json`의 `fileNames`에 적힌 이름으로 한 폴더에 복사한다.

```powershell
cargo run --locked --offline --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --example verify_authoring_pair -- build/hancom-audit/a4
```

```powershell
pwsh -NoProfile -File scripts/New-NativeIndentFixture.ps1 -SourceHwpx build/hancom-audit/a4/a4.hwpx -NewHwpx build/hancom-audit/indent.hwpx
```

```powershell
cargo run --locked --offline --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --example release_fixture_assets -- build/hancom-audit/assets build/hancom-audit/indent.hwpx
```

`a4.*`, `blank.*`, `picture.*`, `indent.*`를 `build/hancom-audit/corpus`에 모은다. 나머지 여섯 사례는 저장소에 포함된 합성 파일에서 읽는다. `$trustedManifestSha256`은 패키지와 따로 보관한 값이다.

```powershell
powershell -NoProfile -File scripts/hancom-audit/New-HancomAuditBundle.ps1 -PackageDirectory build/rhwp-wrap/Jueony-0.1.0-win-x64 -ExpectedManifestSha256 $trustedManifestSha256 -CorpusDirectory build/hancom-audit/corpus -OutputDirectory build/hancom-audit/bundle
```

스크립트는 패키지의 모든 파일을 `package.json`과 대조하고, 문서마다 `jueony-doc inspect`·`audit`·`export-pdf`를 실행한다. 관측한 쪽·표·셀 수가 `corpus.json`의 기대값과 다르면 묶음을 만들지 않는다. 빠진 문서가 있으면 실패한다. 빈자리를 기록하고 계속하려면 `-AllowMissingCases`를 붙인다. 결과 폴더 구성은 다음과 같다.

```text
bundle/bundle.json                     엔진 지문, 패키지 지문, 사례별 기준값
bundle/corpus.json                     코퍼스 목록 사본
bundle/documents/<사례>.<hwp|hwpx>      한글에서 열 원본
bundle/jueony-pdf/<사례>-<형식>.pdf     편집 전 문서의 Jueony PDF (N042 비교 입력)
```

엔진 지문 ID는 패키지 `engine` 항목의 `commit`, `sourceId`, `patchCount`, `sourceManifestSha256`을 줄바꿈(LF)으로 이은 UTF-8 문자열의 SHA-256이다. 래퍼 단독·Jueony 실경로·한글 비교 기록을 이 값으로 연결한다.

## 2단계 · 한글 PC에서 실행

묶음 폴더와 `scripts/hancom-audit` 폴더를 한글 PC의 로컬 디스크에 복사한다. 먼저 환경을 읽기 전용으로 확인한다. 이 명령은 레지스트리와 파일 정보만 읽는다.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\hancom-audit\Get-HancomEnvironment.ps1 -CorpusManifest .\bundle\corpus.json -OutputPath .\hancom-environment.json -RequireHangul2024
```

출력에서 `hancom.isHangul2024`, `hancom.executables`의 판본 문자열, `fonts`의 `present`와 `fileSha256`, `printers.default`를 확인한다. 한글 2024가 맞는데 판정이 `false`이면 `-RequireHangul2024`를 빼고 실행한 뒤 판본 문자열을 결과 노트에 적는다. COM 자동화가 켜지는지만 따로 보려면 `-ProbeCom`을 붙인다.

일괄 검수를 실행한다. 한글 창을 보면서 진행하려면 `-Visible`을 붙인다.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\hancom-audit\Invoke-HancomCorpusAudit.ps1 -BundleDirectory .\bundle -OutputDirectory .\hancom-run -Visible
```

문서마다 하는 일은 다음과 같다.

1. 묶음 원본의 SHA-256을 확인하고 `hancom-run/work`에 복사한다. 한글은 이 사본만 연다.
2. 사본을 열어 쪽 수와 본문 텍스트 지문을 기록한다.
3. 문서 끝에 새 문단을 만들고 `corpus.json`의 `endMarker`를 넣는다.
4. 같은 형식으로 `hancom-run/saved/<사례>.<형식>`에 저장하고 파일 서명을 확인한다.
5. 편집한 문서를 `hancom-run/pdf/<사례>-<형식>.pdf`로 내보낸다.
6. 문서를 닫고 저장한 파일을 다시 열어 쪽 수와 표식을 확인한다.

한 문서가 실패해도 다음 문서로 넘어간다. 끝나면 묶음의 모든 파일을 다시 해시해 입력이 바뀌지 않았는지 확인하고 `hancom-run/hancom-results.json`을 쓴다. 한 건이라도 통과하지 못하면 결과를 쓴 뒤 오류로 끝난다. 일부만 다시 돌리려면 새 출력 폴더와 `-CaseId body-table-header,blank`를 쓴다. 문서마다 한글을 새로 띄우려면 `-KeepSessionPerCase`, PDF를 인쇄 경로로 만들려면 `-PdfMethod PrintToPdf -PrinterName "Hancom PDF"`를 붙인다.

### 보안 승인

한글 자동화는 파일을 열거나 저장할 때 접근 허용 창을 띄운다. 창이 뜨면 허용을 누른다. 한글과컴퓨터가 배포하는 파일 경로 검사 모듈을 `HKCU\Software\HNC\HwpAutomation\Modules`에 등록해 두면 창이 뜨지 않는다. 스크립트는 `RegisterModule('FilePathCheckDLL', 'FilePathCheckerModule')`을 시도하고 결과를 `hancom.securityModuleRegistered`에 남긴다. 등록 이름이 다르면 `-SecurityModuleName`으로 지정한다. 스크립트는 레지스트리를 바꾸지 않는다.

모듈이 없는 PC에서 사람 없이 돌리려면 검수 전에 `Watch-HancomAccessDialog.ps1`을 띄운다. 이 스크립트는 `-AllowedFolder` 안의 파일을 적은 한글 접근 창에만 **모두 허용**(ALT+N)을 보낸다. 한 세션으로 실행하고 `-KeepSessionPerCase`는 쓰지 않는다.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -STA -File .\hancom-audit\Watch-HancomAccessDialog.ps1 -LogPath .\watch.log -AllowedFolder . -StopFile .\watch.run
```

### 수동 모드

자동화 호출이 실패하거나 COM을 쓸 수 없으면 사람이 한글 화면에서 같은 절차를 수행한다.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\hancom-audit\Invoke-HancomCorpusAudit.ps1 -BundleDirectory .\bundle -OutputDirectory .\hancom-run-manual -Mode Manual
```

스크립트가 문서마다 작업 사본 경로, 표식이 든 텍스트 파일 경로, 저장할 경로, PDF 경로를 화면에 보여 준다. 다음 순서로 작업하고 Enter를 누른다.

1. 안내된 작업 사본을 한글 2024에서 연다. 손상·복구 안내가 나오면 기억해 둔다.
2. 상태 표시줄의 쪽 수를 적는다.
3. `Ctrl+PageDown`으로 문서 끝으로 가서 Enter로 새 문단을 만들고, 안내된 `*-marker.txt`의 한 줄을 붙여 넣는다.
4. **다른 이름으로 저장**에서 같은 형식을 골라 안내된 `saved` 경로에 저장한다.
5. **PDF로 저장하기** 또는 PDF 프린터로 안내된 `pdf` 경로에 내보낸다.
6. 문서를 닫고 방금 저장한 파일을 다시 열어 쪽 수와 마지막 문단의 표식을 확인한다.
7. 저장하지 않고 닫는다.

이어서 스크립트가 묻는 네 가지(정상 열림, 편집 전 쪽 수, 다시 연 쪽 수, 표식 확인)에 답한다. 스크립트는 저장 파일과 PDF의 존재·서명·SHA-256만 직접 검증한다. 수동 모드 결과에는 `mode`가 `Manual`로 남고 본문 텍스트 지문은 비어 있다.

## 3단계 · Jueony로 다시 열어 비교

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/hancom-audit/Compare-HancomRoundTrip.ps1 -BundleDirectory build/hancom-audit/bundle -HancomRunDirectory build/hancom-audit/hancom-run -JueonyCli build/rhwp-wrap/Jueony-0.1.0-win-x64/jueony-doc.exe -PdfToText $pdfToText -OutputDirectory build/hancom-audit/comparison
```

`jueony-doc.exe`의 SHA-256이 묶음에 봉인한 값과 다르거나, 한글 실행 기록의 엔진 지문·패키지 지문이 묶음과 다르면 시작하지 않는다. `-AllowDifferentCli`로 다른 CLI를 쓰면 모든 사례에 `CLI_MISMATCH`가 붙어 통과할 수 없다. 한글이 저장한 파일마다 `inspect`, `audit`, `export-pdf`를 실행하고 차이를 분류한다.

| 차이 종류 | 판정 | 뜻 |
| --- | --- | --- |
| `HANCOM_STEP_FAILED` | FAIL | 한글 단계(열기·편집·저장·PDF·재열기)가 실패했다 |
| `SOURCE_CHANGED` | FAIL | 묶음 원본이나 한글 저장 파일의 SHA-256이 기록과 다르다 |
| `REOPEN_FAILED` | FAIL | Jueony가 한글 저장 파일을 열거나 PDF로 내보내지 못했다 |
| `FORMAT_CHANGED` | FAIL | 저장 형식이 원래 형식과 다르다 |
| `MARKER_MISSING` | FAIL | 한글에서 넣은 표식이 Jueony PDF 텍스트에 없다 |
| `ORIGINAL_TEXT_MISSING` | FAIL | `textMarkers`의 원문이 Jueony PDF 텍스트에 없다 |
| `PAGE_COUNT` | DIFF | Jueony 기준 쪽 수와 한글 저장 파일의 쪽 수가 다르다. 표식 문단이 새 쪽으로 넘어간 경우도 그대로 보고한다 |
| `TABLE_COUNT`, `CELL_COUNT` | DIFF | 쪽별 표·셀 수가 기준과 다르다 |
| `LAYOUT_AUDIT_REGRESSION` | DIFF | `audit` 관측 수가 기준보다 늘었다 |
| `HANCOM_REOPEN_MISMATCH` | DIFF | 같은 파일의 쪽 수를 한글과 Jueony가 다르게 센다 |
| `TEXT_CHECK_NOT_RUN` | DIFF | `pdftotext`가 없거나 실패해 표식·원문 대조를 하지 못했다 |
| `CLI_MISMATCH` | DIFF | 묶음과 다른 `jueony-doc.exe`를 썼다 |

DIFF는 자동으로 허용하지 않는다. 사람이 원인을 확인해 결과 노트에 허용 사유를 적거나 결함으로 등록한다.

## 결과 파일과 상태 값

| 파일 | 내용 |
| --- | --- |
| `hancom-run/hancom-results.json` | 한글 단계 기록. `status`는 `HANCOM_RUN_COMPLETE`, `HANCOM_RUN_INCOMPLETE`, `NOT_RUN` |
| `hancom-run/cases/*.json` | 문서별 기록 (실행 도중에도 남는다) |
| `hancom-run/saved`, `hancom-run/pdf` | 한글이 저장한 문서와 PDF. PDF는 N042 비교에도 쓴다 |
| `comparison/comparison.json` | 최종 판정. `kind`는 `n041-roundtrip` |
| `comparison/comparison.md` | 사람이 읽는 요약 표 |
| `comparison/jueony-reopen-pdf`, `comparison/text` | 한글 저장 파일을 Jueony가 내보낸 PDF와 추출 텍스트 |

`comparison.json`의 `status`는 다음 넷 중 하나다.

- `HANCOM_AUDIT_PASS`: 코퍼스의 모든 문서가 한글 단계와 Jueony 재열기 검사를 통과했다.
- `HANCOM_AUDIT_DIFF`: 실패는 없고 검토할 차이가 있거나, 일부 문서가 `NOT_RUN`이다(`incomplete`가 `true`).
- `HANCOM_AUDIT_FAIL`: 한 건 이상 실패했다. 스크립트도 오류로 끝난다.
- `NOT_RUN`: 한글 단계를 실행한 문서가 없다.

검수 기록에는 `comparison.json`의 SHA-256, `engineFingerprintId`, `package.manifestSha256`, `hancom.version`·`executableSha256`, `fonts`를 함께 적는다.

## 미검증 가정

아래 호출과 판정은 한글 설치본 없이 작성했다. 첫 실행 때 `-CaseId blank -Visible`로 한 문서만 돌려 확인하고, 다르면 `HancomAutomation.psm1`의 해당 함수만 고친다. 각 함수는 반환값만 믿지 않고 파일 존재·서명·재열기로 결과를 다시 확인한다.

| 항목 | 가정한 내용 |
| --- | --- |
| COM 클래스 | `HWPFrame.HwpObject`를 `New-Object -ComObject`로 만들 수 있다 |
| 보안 모듈 | `RegisterModule('FilePathCheckDLL', 이름)`이 등록 성공 시 참을 돌려준다 |
| 창 표시 | `XHwpWindows.Item(0).Visible = $true` |
| 판본 | `Version` 속성이 문자열 또는 숫자 배열이다 |
| 열기 | `Open(경로, 'HWP' 또는 'HWPX', 'forceopen:true')`가 성공 시 참을 돌려준다. 실패하면 형식을 빈 문자열로 한 번 더 시도한다 |
| 쪽 수 | `PageCount` 속성 |
| 본문 텍스트 | `GetTextFile('UNICODE', '')`, 실패하면 `GetTextFile('TEXT', '')` |
| 표식 입력 | `HAction.Run('MoveDocEnd')`, `HAction.Run('BreakPara')`, `HAction.GetDefault('InsertText', HParameterSet.HInsertText.HSet)`, `HInsertText.Text`, `HAction.Execute('InsertText', …)` |
| 저장 | `SaveAs(경로, 'HWP' 또는 'HWPX', '')` |
| PDF | `SaveAs(경로, 'PDF', '')`. `PrintToPdf`는 `CreateAction('Print')`의 매개변수 집합에 `PrintMethod=0`, `PrinterName`, `FileName`을 넣어 실행한다. `FileName` 항목 이름과 프린터가 저장 창 없이 파일을 쓰는지는 특히 불확실하다 |
| 닫기 | `Clear(1)`이 저장하지 않고 문서를 버리고 `Quit()`이 프로세스를 끝낸다 |
| 대화상자 | 글꼴 없음·판본 경고 같은 안내 창은 사람이 닫는다. `SetMessageBoxMode`는 기본으로 호출하지 않는다 |
| 한글 2024 판정 | `Hwp.exe`의 제품 이름에 2024가 있거나, 경로에 `Office 2024` 또는 `HOffice130`이 있거나, 파일 주 판본이 13이다 |
| 글꼴 지문 | 함초롬바탕·함초롬돋움·D2Coding의 레지스트리 이름과 파일 이름(`HANBatang.ttf` 등)은 추정이다. 찾지 못하면 `present`가 `false`로 나오므로 `corpus.json`의 `registryNamePrefixes`, `fileNameHints`를 실제 값으로 고친다 |
| `jueony-doc convert` | HWPX를 HWP로 바꿀 때 엔진이 저장을 거절하면 묶음 생성이 실패한다. 해당 형식 파일을 직접 넣어야 한다 |

## 이 PC의 한글 2024 조회 결과 (2026-12-01)

키트를 작성한 PC에는 한글 2024가 없다. 읽기 전용으로 조회한 항목은 다음과 같고 모두 없었다.

- 레지스트리: `HKLM\SOFTWARE\HNC`, `HKLM\SOFTWARE\WOW6432Node\HNC`, `HKCU\SOFTWARE\HNC`, `HKCR\HWPFrame.HwpObject`, `HKLM`·`HKCU`의 `SOFTWARE\Classes\HWPFrame.HwpObject`(WOW6432Node 포함), `HKCR\Hwp.Document`, `HKCR\.hwp`, `HKCR\.hwpx`, 두 보기의 `App Paths\Hwp.exe`
- 제거 목록: `HKLM`·`HKCU` Uninstall의 Hancom, HNC, Hwp, 한글, 한컴 항목
- 폴더: `C:\Program Files\HNC`, `C:\Program Files (x86)\HNC`, `%LOCALAPPDATA%\HNC`, `%APPDATA%\HNC`, `C:\ProgramData\HNC`
- AppX 패키지: Hancom, Hnc, Hwp 이름 없음

`.hwp`와 `.hwpx`의 탐색기 연결 기록에는 `jueony-editor.exe`만 있었다. 이 PC에는 PowerShell 7도 없어 스크립트 문법은 Windows PowerShell 5.1.26100 파서로만 확인했다. 어떤 스크립트도 실행하지 않았다.

## 완료 판정 기준

N041은 다음을 모두 만족해야 완료다.

1. `Get-HancomEnvironment.ps1`이 한글 2024를 확인하고 판본·실행 파일 SHA-256·글꼴 지문을 남겼다.
2. 코퍼스 열 사례의 HWP·HWPX 스무 문서가 묶음에 들어갔고, 세 구조 측정 사례의 `syntheticStructure`가 두 형식에 모두 기록됐다.
3. `comparison.json`의 `status`가 `HANCOM_AUDIT_PASS`이거나, `HANCOM_AUDIT_DIFF`의 모든 차이에 허용 사유 또는 결함 번호가 붙었다.
4. `engineFingerprintId`와 패키지 매니페스트 SHA-256이 같은 통합 빌드의 래퍼·앱 검수 기록과 일치한다.

그 전까지 상태는 **키트 준비, 외부 환경 필요**다.
