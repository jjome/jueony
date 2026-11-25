# N002 공개 편집 코퍼스 표적 · 26b3b61d

근거 기준 `a7d8ec4d40db1005f978ee4e4230b20f67a739d2`. 실행 기준 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`. 기존 기본 스위트 로그의 `native_public_conversion-532ef3d50d3c86f2.exe`를 그대로 사용했다 (SHA-256 `ec303fc83c791edc6babc2ab3e428a9e3f7675426cc8296830c92eb456c7e9df`). 해당 스위트 시간대에 생성된 같은 release 경로의 `jueony-doc.exe`는 Cargo 산출물 `jueony_doc-dfe1e095c6edaacb.exe`와 해시가 일치했다 (SHA-256 `8619fb9fe9c452f2882fda05519193c4066af50ad64998a88493d8258c089b03`).

`edited_public_corpus_preserves_or_refuses_cross_format_saves --exact --ignored --nocapture --test-threads=1` 종료 0, 1건 통과, 0.92초. 공개 편집본 `mcst-bid-2026-edited.hwp`, `python-hwpx-0-edited.hwpx`는 교차 형식 저장 허용, `python-hwpx-1-edited.hwpx`, `python-hwpx-3-edited.hwpx`는 도메인과 CLI에서 모두 `ContentLoss`로 거절됐다. 네 입력의 SHA-256은 픽스처 기대값 및 실행 전후에 일치했다.

원시 근거는 전용 작업트리의 `build/rhwp-wrap/validation-n002-26b3b61d`에 있다. 코퍼스는 읽기 입력으로 사용했고 새 빌드, 캐시 덮어쓰기, 제품 변경은 없었다.
