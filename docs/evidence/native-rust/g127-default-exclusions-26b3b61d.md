# G127 기본 제외 표적 · 26b3b61d

근거 기준 `e3661d5f`, 제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`. 기존 스위트의 메인 하니스 `jueony_editor_native-a818401e3ff8384b.exe` SHA-256 `d240dbbb35abe4c02032686d3b26ad66962c273070f7e00b13eb149a87d0b76c`.

폐기 프로필과 같은 새 `JUEONY_G127_OUTPUT`에서 두 표적을 순차적으로 `--exact --ignored --nocapture --test-threads=1`로 실행했다. `print_sink::tests::native_g127_sources_and_memory_sheets`는 합성 5쪽 HWP/HWPX를 만들고 2/4쪽 메모리 시트를 검증했다 (1건 통과, 종료 0, 5.37초). 이어 `print_preview::pdf_copy::imposed_pdf_preserves_order_stock_and_blank_slots`는 PDF 쪽 순서, 용지 규격, 빈 칸과 선점 대상 보존을 검증했다 (1건 통과, 종료 0, 13.08초). 합성 원본 8개의 SHA-256은 PDF 실행 전후 일치했다.

원시 로그와 지문은 전용 작업트리의 `build/rhwp-wrap/validation-g127-26b3b61d`에 있다. 새 빌드, 사설 데스크톱, 물리 인쇄·스풀러, 74쪽 벤치는 실행하지 않았다.
