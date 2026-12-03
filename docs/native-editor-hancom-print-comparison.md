# 한글·Jueony 인쇄/PDF 조판 비교 키트 (N042)

[NR-07 작업 계획](149-native-rust-work-plan.md) · [검수 스크립트 폴더](../scripts/hancom-audit) · [허용 오차 파일](../scripts/hancom-audit/tolerances.json) · [허용 오차 기록 양식](../scripts/hancom-audit/tolerance-record.template.md) · [물리 인쇄 기록 양식](../scripts/hancom-audit/physical-print-record.template.md) · [한글 2024 코퍼스 검수 (N041)](native-editor-hancom-audit.md) · [통합 회귀 (R15)](native-editor-change-impact.md)

같은 문서를 한글 2024와 Jueony(rhwp-wrap 조판)가 각각 PDF로 만든 결과를 비교한다. 쪽 수, 용지 치수와 방향, 추출 텍스트, 글줄 나눔, 쪽 나눔 위치, 표·개체 위치(코퍼스 표식 단어의 좌표), 글꼴, PDF 생산자를 확인하고 결과에 엔진 지문, 패키지 매니페스트, 한글 판본, 글꼴 지문을 붙인다.

**현재 상태: MVP에서 빼 추후 개발로 넘김.** 2026-12-04에 한글 2024 PC에서 20문서를 비교했다. 쪽 수·쪽 나눔·글꼴·생산자는 모두 맞고, 정수 pt 용지·이모지 텍스트·앵커 문단 높이(#2019) 차이가 남았다. 개발 PC에 물리 프린터가 없어 허용값 승인과 물리 인쇄 기록은 추후 개발에서 한다([결정](evidence/native-rust/n042-deferred-20261204.md)). [실행 기록](evidence/native-rust/nr-26-n041-n042-hancom2024-20261204.md)

## 준비물

| 위치 | 필요한 것 |
| --- | --- |
| 빌드 PC | N041과 같은 묶음([묶음 만들기](native-editor-hancom-audit.md#1단계--묶음-만들기-빌드-pc)). 묶음의 `jueony-pdf/`가 편집 전 문서의 Jueony 조판 기준이다 |
| 한글 PC | 한글 2024, Windows PowerShell 5.1 이상, 묶음 폴더와 `scripts/hancom-audit` 폴더 사본. 인쇄 경로까지 볼 때는 PDF 프린터(`Hancom PDF` 또는 `Microsoft Print to PDF`)와 물리 프린터 |
| 비교 PC | 묶음, 한글 PC의 결과 폴더, Poppler `pdfinfo.exe`·`pdftotext.exe`·`pdffonts.exe`, 선택으로 `pdftoppm.exe` |

## 1단계 · 한글 PC에서 PDF 모으기

먼저 환경을 읽기 전용으로 확인한다([환경 확인](native-editor-hancom-audit.md#2단계--한글-pc에서-실행)). 그다음 묶음의 문서마다 사본을 한글에서 편집 없이 열고 PDF로 저장한다.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\hancom-audit\Export-HancomPrintSet.ps1 -BundleDirectory .\bundle -OutputDirectory .\hancom-print -Visible
```

| 선택 | 하는 일 |
| --- | --- |
| `-PrinterName "Hancom PDF"` | 한글의 인쇄 명령으로 PDF 프린터에 한 번 더 출력해 `hancom-print/`에 둔다. 인쇄 경로 비교에 쓴다 |
| `-JueonyCli <jueony-doc.exe>` | 같은 PC의 글꼴로 Jueony PDF를 다시 만든다. 묶음에 봉인한 CLI와 SHA-256이 같아야 한다. 비교 때 `-JueonyBaseline HancomPc`로 쓴다 |
| `-Mode Manual` | 자동화 대신 사람이 한글 화면에서 저장한다. `MANUAL-STEPS.txt`의 경로대로 PDF를 저장하고 `manual-page-counts.txt`에 쪽 수를 적은 뒤 `manual-done.txt`를 만든다 |
| `-HancomExecutable <Hwp.exe>` | 환경 조회가 한글 실행 파일을 찾지 못할 때 지정한다. 한글을 식별하지 못하면 비교에서 모든 사례가 `BLOCKED`다 |
| `-CaseId blank,picture` | 일부 사례만 실행한다 |

인쇄 설정은 문서에 저장된 용지, 배율 100%, 쪽 맞춤 없음, 한 장에 한 쪽, 모아찍기·소책자 없음이다. 스크립트는 문서를 편집하거나 저장하지 않으며, 끝난 뒤 작업 사본과 묶음 원본의 SHA-256이 그대로인지 확인한다. PDF마다 파일 크기가 안정되고 `%PDF-`로 시작하는지 본 뒤에만 기록한다. 결과는 `hancom-print/hancom-print-set.json`이다.

## 2단계 · 비교

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/hancom-audit/Compare-HancomPrintLayout.ps1 -BundleDirectory build/hancom-audit/bundle -HancomPrintDirectory build/hancom-audit/hancom-print -PdfInfo $pdfInfo -PdfToText $pdfToText -PdfFonts $pdfFonts -PdfToPpm $pdfToPpm -OutputDirectory build/hancom-audit/print-comparison
```

인쇄 경로 PDF를 비교할 때는 `-Source PrintPdf`, 한글 PC에서 다시 만든 Jueony PDF를 기준으로 쓸 때는 `-JueonyBaseline HancomPc`를 붙인다. 묶음, 한글 결과, 허용 오차 파일의 엔진 지문·패키지 매니페스트·SHA-256이 서로 맞지 않으면 시작하지 않는다. 비교한 PDF와 두 기록 파일이 실행 중 바뀌면 오류로 끝난다. 결과 보고서에는 문서 본문을 넣지 않는다. 차이 위치의 앞뒤 글자를 보려면 `-IncludeTextContext`를 붙인다.

## 결함 분류

| 종류 | 판정 | 확인 방법 |
| --- | --- | --- |
| `INPUT_MISMATCH` | FAIL | 기준 PDF나 한글 PDF의 SHA-256이 기록과 다르거나, 두 쪽이 같은 바이트이거나, PDF 쪽 수가 봉인한 쪽 수 또는 한글이 보고한 쪽 수와 다르다 |
| `TOOL_ERROR` | FAIL | Poppler 도구가 실패했거나 출력을 읽지 못했다 |
| `PRODUCER_UNVERIFIED` | BLOCKED | 기준 PDF가 Jueony 생산자 규칙에, 한글 PDF가 한글 생산자 규칙에 맞지 않거나 기준 PDF가 한글 규칙에도 맞는다(교차 생산자 확인) |
| `HANCOM_UNIDENTIFIED` | BLOCKED | 한글 판본이 기록되지 않았다 |
| `FONT_SUBSTITUTION` | BLOCKED | `pdffonts`로 읽은 글꼴 계열(부분 글꼴 접두사 제거)이 다르고 승인된 대체가 없다. 위치 비교는 기록하지만 통과할 수 없다 |
| `POSITION_UNMEASURED` | BLOCKED | 표식 단어 위치를 하나도 재지 못했고 승인된 래스터 허용값도 없다 |
| `PAGE_COUNT` | DIFF | 두 PDF의 쪽 수 차이가 허용값을 넘는다 |
| `PAPER_SIZE` | DIFF | 쪽별 MediaBox(회전 반영)가 서로, 묶음의 쪽 정의(DIP × 0.75), 코퍼스의 용지·방향과 다르다 |
| `TEXT_CONTENT` | DIFF | 공백 제거·NFC 정규화 뒤 추출 텍스트가 다르다. 이 경우 글줄·쪽 나눔 분류는 건너뛴다 |
| `TEXT_REFLOW` | DIFF | 텍스트는 같은데 글줄 수나 글줄 경계 위치가 다르다 |
| `PAGE_BREAK_SHIFT` | DIFF | 텍스트는 같은데 쪽이 끝나는 글자 위치가 다르다 |
| `OBJECT_POSITION` | DIFF | 코퍼스 `textMarkers` 단어의 위치가 다른 쪽에 있거나 허용값보다 많이 움직였다. 표와 그림은 그 안이나 옆의 표식 단어로 찾는다 |
| `MARKER_MISSING` | DIFF | 표식 단어의 등장 횟수가 다르거나 없다 |
| `RASTER_DIFF` | DIFF | `pdftoppm` 렌더의 다른 픽셀 비율이 승인된 허용값을 넘는다. 허용값이 없으면 수치만 기록한다 |

사례 판정은 FAIL > BLOCKED > DIFF > PASS 순서로 가장 나쁜 것이다. 전체 `status`는 FAIL이나 BLOCKED가 하나라도 있으면 `HANCOM_AUDIT_FAIL`, DIFF가 있으면 `HANCOM_AUDIT_DIFF`, 고른 사례가 모두 PASS일 때만 `HANCOM_AUDIT_PASS`다. 실행하지 못한 사례가 섞이면 PASS가 되지 않는다.

## 허용 오차

기본값은 [tolerances.json](../scripts/hancom-audit/tolerances.json)의 `defaults`이며 스크립트에 들어 있는 엄격한 기준과 같다(용지 0.05pt, 표식 위치 0.5pt, 쪽 수·글줄 수·글줄 경계·쪽 나눔 차이 0, 래스터 기준 없음). 이보다 느슨한 값은 승인 기록(`approvedBy`, `approvedOn`, `reason`, `evidence`)이 없으면 스크립트가 거절한다. 사례별 예외는 `overrides`, 글꼴 대체는 `approvedFontSubstitutions`에 둔다. 차이를 받아들이는 절차와 옮겨 적는 방법은 [허용 오차 기록 양식](../scripts/hancom-audit/tolerance-record.template.md)에 있다. 사용한 허용값과 승인 기록은 `comparison.json`의 사례별 `tolerances`에 남는다.

## 물리 인쇄

PDF 비교와 별도로 한 프린터에서 두 프로그램의 실물을 출력해 잰다. 묶음 사본을 한글과 Jueony에서 각각 열고 배율 100%, 쪽 맞춤 없음, 단면으로 인쇄한다. [물리 인쇄 기록 양식](../scripts/hancom-audit/physical-print-record.template.md)에 프린터·드라이버, 쪽 수, 네 여백, 머리말 기준선, 표 좌상단을 mm로 적고 판정한다.

## 결과 파일

| 파일 | 내용 |
| --- | --- |
| `hancom-print/hancom-print-set.json` | 한글 단계 기록. `kind`는 `n042-hancom-print-set`, `status`는 `EXPORTED` 또는 `INCOMPLETE` |
| `hancom-print/hancom-pdf/`, `hancom-print/hancom-print/` | 한글의 PDF 저장 결과와 인쇄 경로 결과 |
| `print-comparison/comparison.json` | 최종 판정. `kind`는 `n042-print`. [통합 회귀](native-editor-change-impact.md)에 `-HancomN042Result`로 넘긴다 |
| `print-comparison/comparison.md` | 사례별 쪽 수·용지·글줄·쪽 나눔·표/개체 위치·글꼴·판정 표 |
| `print-comparison/work/<사례>-<형식>/` | bbox HTML과 렌더 PNG |

검수 기록에는 `comparison.json`의 SHA-256, `engineFingerprintId`, `package.manifestSha256`, `hancom.version`·`executableSha256`, `fonts`, `tolerances.fileSha256`을 함께 적는다.

## 미검증 가정

한글 설치본과 실제 PDF 없이 작성했다. 첫 실행 때 `-CaseId blank -Visible`로 한 문서만 돌려 확인한다.

| 항목 | 가정한 내용 |
| --- | --- |
| 한글 PDF 저장 | `SaveAs(경로, 'PDF', '')`가 편집 없이 PDF를 쓴다([N041 가정 표](native-editor-hancom-audit.md#미검증-가정)와 같다) |
| 한글 인쇄 경로 | `CreateAction('Print')`의 매개변수 `PrintMethod`, `PrinterName`, `FileName`으로 PDF 프린터가 저장 창 없이 파일을 쓴다. 가장 불확실하다. 안 되면 `-Mode Manual`로 사람이 인쇄한다 |
| 생산자 규칙 | Jueony PDF의 `Producer`가 `svg2pdf`로 시작하고, 한글 PDF는 `Producer`가 `Hancom PDF `로 시작하거나 `Creator`가 `Hwp 20xx `로 시작한다. 실제 값을 확인하지 못했다. 맞지 않으면 사례가 `BLOCKED`로 멈추므로, 첫 실행의 `metrics.producer*`·`creator*`를 보고 `tolerances.json`의 `producers`를 고친 뒤 승인 기록과 함께 다시 실행한다 |
| `pdftotext -bbox-layout` | 출력이 `page`·`line`·`word` 요소와 `xMin`·`yMin`·`xMax`·`yMax` 속성을 가진 XHTML이다. `line`이 없으면 `word`만으로 글줄을 묶는다(기본 2pt) |
| `pdffonts` | 표의 열 순서가 name, type, encoding, emb, sub, uni, object ID다. 다른 형식이면 도구 오류로 멈춘다 |
| 글꼴 이름 | 한국어 글꼴 이름은 PDF 안의 바이트로 비교하므로 두 생산자가 같은 글꼴을 다른 이름으로 넣으면 `FONT_SUBSTITUTION`이 된다. 원인을 확인한 뒤 승인된 대체로 등록한다 |

## 이 PC의 상태 (2026-12-01)

키트를 작성한 PC에는 한글 2024가 없다(조회 항목은 [N041 문서](native-editor-hancom-audit.md#이-pc의-한글-2024-조회-결과-2026-12-01)). PowerShell 7도 없어 문법은 Windows PowerShell 5.1 파서로만 확인했다. 어떤 스크립트도 실행하지 않았다.

## 완료 판정 기준

N042는 다음을 모두 만족해야 완료다.

1. 한글 2024에서 묶음의 모든 사례를 `Export-HancomPrintSet.ps1`로 내보냈고 `hancom-print-set.json`의 `status`가 `EXPORTED`다.
2. `Compare-HancomPrintLayout.ps1`의 `comparison.json` `status`가 `HANCOM_AUDIT_PASS`이거나, `HANCOM_AUDIT_DIFF`의 모든 차이에 승인된 허용 오차 기록 또는 결함 번호가 붙었다. `BLOCKED`는 허용할 수 없다.
3. 같은 프린터의 물리 인쇄 기록이 있다.
4. `engineFingerprintId`와 패키지 매니페스트 SHA-256이 같은 통합 빌드의 래퍼·앱 검수 기록과 일치한다.

그 전까지 상태는 **키트 준비, 외부 환경 필요**다.
