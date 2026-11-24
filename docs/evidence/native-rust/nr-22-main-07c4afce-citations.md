# NR-22 07c4afce 혼합 인용과 근거 부족 회귀

검증 소스는 07c4afce3e0069bf94016f0e77b69a11d48d1234다. 같은 Windows GNU rustc --test 바이너리, 격리 데스크톱과 로컬 Poppler를 사용했다. native_ranked_office_reference_dispatch, native_version_conflict_and_insufficient_evidence, office_ranked_corpus_checks_exact_ranges_and_rejects_old_batch_hits, office_batch_rejects_duplicate_sources_and_duplicate_approved_citations를 --include-ignored --test-threads=1로 실행했다. 4개 통과, 0개 실패. 정확한 발췌와 위치의 로컬 요청, 근거 부족 시 전송 차단, 중복과 만료된 인용 거절을 확인했다.

로그 build/rhwp-wrap/nr20-07c4afce-citations.log, SHA-256 20a072834a6ef444a26d9aa0195dee794c8cc8142b6ae20fdcd9395fe1c8d187. OCR, 외부 호출, 자료 형식별 단독 Win32 회귀는 별도 범위다.
