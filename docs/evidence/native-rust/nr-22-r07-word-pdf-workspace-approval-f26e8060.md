# R07 Word·PDF 인용 승인과 업무 왕복

기준 `f26e8060c78dee5d23a33dca71ea8f04863e03a6`. 공식 257패치의 기존 제품 RLIB를 사용해 임시 DOCX와 PDF 승인 토큰을 만든 뒤, 다른 저장 핸들로 업무 A→B→A를 실행했다. 다른 업무에서는 조회가 거절됐지만, 복귀 뒤 두 형식의 오래된 승인이 모두 인용 데이터로 소비됐다. 이 결함을 확인하는 소형 Windows 표적은 1건 통과(0.17초)했다. 비교한 `7942101f` 기준과 후보 기준의 Word·PDF 승인/자료 및 업무 저장 소스에는 차이가 없다. RLIB SHA-256 `e6641e5aaf74b651b757bfd7982e7f89330f2dbd594e3b5b52976cb03aa6ef25`다.

두 포트는 검토 시점의 업무 저장 개정을 승인 토큰에 추가한다. 검토 자료를 준비할 때와 승인 자료를 검증할 때 `checked_index` → `check_chat` → `active_chat` → `store.refresh()`를 재사용해 개정을 비교한다. 검토 뒤 업무가 돌아와도 오래된 승인을 `WrongChat`으로 거절한다. 모델·목적지·본문·자료 SHA 검증과 승인 토큰 요구는 유지한다. 일반 Word/PDF의 동일 바이트 교체는 기존 해시 계약을 따르며, 등록 OCR PDF가 가진 물리 파일 식별 검사는 그대로다.

변경된 단위 표적 두 건은 업무 왕복 뒤 오래된 토큰 거절과 새 토큰 성공을 추가한다. 자료·원본 바이트, 빈 선택 및 다른 모델 검사와 정확한 인용 패킷은 기존 회귀와 함께 확인한다. 수정 전 33차 라이브러리 EXE(지문 `962efb8ca210d90fdb9058abb2633b7f4fd9060f716cd290f7e5748f305e46b8`)에서 기존 Word/PDF 단언은 각각 1건 통과(0.11초, 0.23초)했다. PDF 도구는 기존 합성 경로의 `pdftotext.exe` SHA-256 `1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f`를 검증해 사용했다.

수정 후 Windows GNU 라이브러리 시험 소스는 `rustc --test --emit=metadata`에서 종료 0, 경고 7건이었다. 재현과 로그는 `build/rhwp-wrap/r07-word-pdf-f26e8060`의 `run-baseline.ps1`, `baseline.log`, `controls.log`, `check.ps1`, `typecheck.log`에 있다. 새 전체 링크와 외부 전송은 없었다. 수정 후 Windows 라이브러리 실행의 정확한 표적은 아래와 같다. PDF의 `JUEONY_PDFTOTEXT`는 검증된 로컬 도구로 설정한다.

```powershell
& $libTests --exact model_runtime::reference_data::word_tests::word_reference_approval_serializes_only_the_exact_selected_paragraph_excerpt --nocapture --test-threads=1
& $libTests --exact model_runtime::reference_data::pdf_tests::pdf_only_explicitly_approved_text_crosses_the_sender_contract --include-ignored --nocapture --test-threads=1
```
