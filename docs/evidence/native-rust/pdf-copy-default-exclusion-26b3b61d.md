# PDF 가져오기 기본 제외 시험 · 26b3b61d

근거 기준 `e84c270b13d8f8a50e7ba3ed0b76e52511447b60`, 실행 기준 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`. 기존 라이브러리 하니스 `jueony_editor_native-463aed2e32cd5052.exe`에서 `pdf_copy::tests::approved_readonly_pdf_import_preserves_source_and_occupied_target --exact --ignored --nocapture --test-threads=1`을 폐기 프로필로 실행했다. 1건 통과, 종료 0, 0.36초. 승인 PDF 가져오기가 읽기 전용 원본과 선점된 대상을 보존하는 단언이 통과했다.

전후 SHA-256이 일치했다.

- 라이브러리 하니스 `935b693234e5b53d1e7f1b8be33b6e002416275f1c2152a06c140e04b081917a`
- 로컬 `pdftotext.exe` `1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f`
- 기존 합성 `hwpx-1-2.pdf` `bc4818624c12f1a6bfdea877dae9a22b83d000fd0601fbb5c603ac02b5be97f0`

로그와 지문은 `build/rhwp-wrap/validation-pdf-copy-lib-26b3b61d`에 있다. 새 빌드, 제품 변경, 외부 요청은 없었다.
