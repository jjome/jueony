# NR-22 / G126 직접 연결한 PDF 한 쪽의 OCR 인용

기준 `6d8d408b4b80b7ffb3278355e650d0d8ff8b3f0a`. 참고 자료 선택창에서 현재 업무에 직접 연결한 PDF 한 개를 선택하면 쪽 번호와 설치된 OCR 언어를 입력한다. 동봉 CLI의 기존 G129 검토 창에서 인식 텍스트와 원본·쪽·언어·검토 지문을 확인한 뒤 수락하면 해당 쪽을 현재 채팅의 세션 자료에서 검색할 수 있다.

원본 PDF의 작업 사본은 검증한 바이트로 폐기 경로에 만들고 OCR 작업자가 종료되면 제거한다. HWPX 사본이나 영속 OCR 색인은 생성하지 않는다. 수락 뒤 등록 ID, Windows 파일 ID, 업무 개정과 원본 바이트를 다시 확인한 상태에서 OCR 계획의 SHA-256을 대조한다. 발췌 조회와 기존 모델 전송 승인에서도 현재 업무·채팅과 원본을 다시 검사한다.

발췌와 모델 전송 검토에는 `[OCR ko] 스캔 자료 (scan.pdf)`와 같이 추출 방식, 언어, 등록 이름과 원본 파일명을 표시한다. 쪽은 원본 PDF 쪽 번호이며 바이트 범위는 OCR로 인식한 텍스트의 UTF-8 주소다. 전송은 기존 PDF 인용의 모델·목적지별 별도 승인을 사용한다. 연결 폴더의 디지털 PDF는 기존 Poppler 경로를 사용한다.

## 재현

합성 이미지 전용 한국어 PDF와 기존 검증된 CLI는 [G126 경계 검수](nr-22-g126-ocr-boundary-2606.md)를 재사용한다. 테스트 실행 파일 옆에 동일 지문의 `jueony-doc.exe`를 두고 `JUEONY_OCR_TEST_PDF`에 합성 PDF를 지정한다. 기존 Windows OCR 언어 `ko`가 필요하다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native linked_korean_pdf_ocr_requires_review_and_separate_transfer_approval -- --test-threads=1
cargo test --locked --offline --jobs 1 --manifest-path build/nr22-ocr-6d8d/Cargo.toml --target x86_64-pc-windows-gnu --test nr22_ocr -- --nocapture --test-threads=1 --skip office_batch_rejects_duplicate_sources_and_duplicate_approved_citations --skip office_ranked_corpus_checks_exact_ranges_and_rejects_old_batch_hits
```

## Windows 검증 결과

두 번째 명령을 Windows GNU Rust 1.93.1과 256패치 엔진으로 실행했다. 엔진 준비 매니페스트 SHA-256은 `2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611`이다. 고정 G129 CLI의 SHA-256은 `4b099acfa1521e1d9390b5566de613520f917910df543cad85014fab8fbc7472`다. 합성 PDF는 `6a68830a17786502e4c6e9ca2d326462121b101d508abf539b457c854e04dcea`다.

격리 Win32 소유 창에서 실제 OCR 텍스트와 별도 전송 승인 안내를 확인했다. 취소 뒤 세션에 추가된 자료가 없었다. 수락한 1쪽에서 **대한민국**을 검색해 표시 이름·파일명·언어·쪽·UTF-8 발췌 범위를 대조했다. 전송 승인 소비는 동일 모델에서만 성공했다. 검토 뒤 원본 바이트 변경, 별도 전송 승인 뒤 동일 바이트의 새 파일로 교체, 채팅 전환 뒤 이전 인용 조회, 업무 전환 뒤 OCR 첨부를 모두 거절했다. 합성 원본 PDF 바이트는 유지됐고 HWPX 사본은 없었다.

OCR 표적은 두 실행에서 통과했다. 첫 전체 하니스에는 기존 두 파일 자동 갱신 시험의 업무 전환에서 Win32 공유 위반 32가 한 번 발생했다. 코드를 바꾸지 않고 같은 하니스를 재실행해 **39건 통과, 0건 실패, 2건 필터링**을 확인했다. 정규 설치 메뉴 전체와 실제 모델 전송은 실행하지 않았다.

- build/nr22-ocr-6d8d/tests.log SHA-256 315ff9d2fcf8ef53414406e6b9fd94cdb585fba5db55b550077c85036107e007
- build/nr22-ocr-6d8d/tests-repeat.log SHA-256 eee2d1a62555b462d6cb29acfeba64288e20e1b9a3805927d4682bfea7b9287a
