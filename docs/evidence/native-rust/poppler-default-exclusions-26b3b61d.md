# 26b3b61d 로컬 Poppler 기본 제외 표적

근거 기준 `539f11baa44acf2afb67e94a6b538de206ab0c12`, 실행 제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`. 기존 기본 스위트 로그가 지정한 라이브러리 하니스 `jueony_editor_native-463aed2e32cd5052.exe`를 사용했다. SHA-256 `935b693234e5b53d1e7f1b8be33b6e002416275f1c2152a06c140e04b081917a`. 로컬 Poppler `pdftotext.exe` SHA-256 `1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f`. 두 파일 지문은 전후 일치했다.

합성 입력과 시험별 폐기 프로필에서 아래 표적을 각각 `--exact --ignored --nocapture --test-threads=1`로 실행했다. 모두 1건 통과, 종료 0이었다.

| 표적 | 시간 |
| --- | --- |
| `pdf_only_explicitly_approved_text_crosses_the_sender_contract` | 0.19초 |
| `poppler_extracts_pages_and_reuses_only_an_unchanged_pdf` | 0.18초 |
| `scoped_pdf_citations_survive_mixed_lookup_but_not_file_or_scope_changes` | 0.15초 |

원시 로그와 전후 지문은 `build/rhwp-wrap/validation-poppler-26b3b61d`에 있다. 외부 서비스, 실제 요청, 새 빌드 및 정책 변경은 없었다.
