# NR-22 / G126 선택형 OCR의 참고 자료 경계

기준 로컬 main `2606f15d54b438829a73b5e50cf9a5cd1b3c0d12`. 디지털 PDF, DOCX 본문·표, XLSX 보이는 시트의 저장 값 검증은 [NR-22 추출·인용 근거](nr-22-targeted-validation.md)와 [혼합 인용 승인 근거](nr-20-hyperclova-mixed-citations.md)를 재사용한다.

- G129의 `pdf_ocr_copy.rs`는 WinRT로 사용자가 지정한 PDF 한 쪽을 래스터화하고, Windows에 설치된 인식 언어로 OCR을 실행한다. 검토 계획은 원본 SHA-256, 쪽, 언어와 인식 텍스트 SHA-256을 묶는다. `pdf_ocr_copy_dialog.rs`는 자식 CLI를 사용하며 취소 시 사본 쓰기 단계로 진입하지 않는다. 승인하면 계획을 다시 대조해 별도 HWPX 파일을 만든다. Win32 취소와 대상 선점 검사는 [기존 설치 검수](nr-17-g129-installed-ocr-26b3b61d.md)를 재사용한다.
- 참고 자료의 `reference_office_selection.rs` → `TemporaryReferences::attach_linked_pdf` → `PopplerPdfExtractor`는 디지털 텍스트를 색인한다. `read_mixed`는 업무·채팅 세션과 현재 PDF 바이트를 확인한다. `capture_pdf_review`와 `consume_pdf_approval`은 선택한 문구의 파일명·쪽·바이트 범위와 모델·목적지를 확인한다. 이 경로에 사용자가 OCR을 선택하는 진입점이나 OCR 검토 계획을 받는 포트는 없다.
- G129가 만든 HWPX를 일반 문서로 읽더라도 인용은 HWPX의 주소를 사용한다. 기존 PDF 인용에는 추출 방식이나 OCR 검토 결과를 표시하는 필드가 없어 OCR 텍스트를 이 색인에 그대로 넣으면 디지털 추출과 같은 출처로 표시된다. G126에는 명시적 파일·쪽·언어 선택, 원본 파일 ID·SHA-256과 OCR 계획을 묶은 세션 첨부, OCR 추정임을 표시하는 인용·승인 화면이 필요하다. 검토 취소, 빈 인식, 원본 교체, 업무·채팅·모델·목적지 변경에서 첨부 또는 전송 승인을 거절해야 한다. 이 범위는 현재 승인 UI와 출처 모델을 함께 변경하므로 이번에는 경계와 회귀 증거를 기록했다.

## 실제 Windows 검증

WinRT의 `AvailableRecognizerLanguages`에서 `ko` 한 개를 확인했다. 이전 G129 검수의 고정 CLI와 합성 스캔·빈 PDF를 재사용했다. CLI SHA-256은 `4b099acfa1521e1d9390b5566de613520f917910df543cad85014fab8fbc7472`다. `2606f15d`에서 새 빌드나 설치 UI 실행은 하지 않았다.

```powershell
$d = 'build/nr22-g126-ocr-2606'
$cli = 'C:/Users/jjome/.codex/worktrees/bd6e/jueony/build/rhwp-wrap/nr17-g129-ocr/jueony-doc.exe'
$review = & $cli review-pdf-ocr "$d/scan.pdf" 1 ko | ConvertFrom-Json
& $cli review-pdf-ocr "$d/scan.pdf" 1 zz-ZZ
& $cli review-pdf-ocr "$d/scan.pdf" 2 ko
& $cli review-pdf-ocr "$d/blank.pdf" 1 ko
& $cli import-pdf-ocr --accept-ocr-loss "$d/changed.pdf" "$d/new-stale.hwpx" 1 ko $review.plan_sha256
& $cli import-pdf-ocr --accept-ocr-loss "$d/scan.pdf" "$d/new-approved.hwpx" 1 ko $review.plan_sha256
```

산출물 `changed.pdf`는 합성 스캔의 끝에 버전 식별용 PDF 주석을 추가해 동일 영상과 다른 원본 지문을 만들었다. 검토는 1쪽 `ko`에서 **대한민국 한글 문서**를 인식했고 사본을 쓰지 않았다. 미설치 언어, 범위 밖 쪽, 빈 이미지와 이전 승인으로 바뀐 PDF 저장은 모두 종료 코드 1이었다. 정상 승인은 종료 코드 0이었다. 저장된 HWPX의 섹션 XML에서 인식 문구를 확인했고 원본 SHA-256이 유지됐다.

- `build/nr22-g126-ocr-2606/scan.pdf` SHA-256 `6a68830a17786502e4c6e9ca2d326462121b101d508abf539b457c854e04dcea`
- `build/nr22-g126-ocr-2606/review.log` SHA-256 `b74cfb683b5ff559c5bc34909e1fcd883e228d0a07721c9411d3d6ab4a481360`
- `build/nr22-g126-ocr-2606/stale.log` SHA-256 `9ff9bff0903c8868ddcc51bc0dcb62778375aa5536d3dd29824b5e0d91f388b0`
- `build/nr22-g126-ocr-2606/result.hwpx` SHA-256 `be9e5e31dcac59007e22cac41a4099d1b2004019eb2f63d745079773e17b79d5`
