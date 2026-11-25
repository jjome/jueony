# NR-22 / N035 혼합 참고 자료의 제한된 자동 갱신

기준 로컬 main `25330b7b28b03dded75640aa7301bd40ded180df`를 고정했다. 현재 업무에서 이미 수동 검색한 HWP/HWPX 한두 개와 XLSX 한 개가 같은 연결 폴더에 있을 때 기존 자동 관측에 XLSX를 포함한다. XLSX 단독 검색과 두 개 이상의 XLSX 혼합 선택은 수동 검색을 쓴다.

기존 자동 작업자는 서로 같은 두 번의 파일 ID·SHA-256 관측 뒤 검색을 예약한다. 맨 처음 변경을 보거나 XLSX를 열 수 없으면 이전 표시와 원본 바인딩을 비운다. 파일을 다시 열 수 있으면 안정 관측을 새로 시작한다. 검증 중 변경이나 예산 오류로 완료하지 못해 색인을 잃으면 수동 검색으로 재개할 수 있다.

두 자료에는 기존 파일별 32MiB 한도를 적용한다. 세 자료는 관측과 게시 직전 검증 각각에 기존 합산 64MiB 한도를 적용한다. 네이티브 원문 자료가 그대로면 추출을 재사용한다. XLSX의 새 SHA를 확인하면 기존 파서를 실행하며 같은 바이트의 다른 파일이면 셀 값 색인을 재사용하고 인용 세대는 새로 만든다. 작업자가 마지막 읽기에 사용한 원본 핸들을 게시 시까지 보유하고, UI는 기존 요청 세대와 업무·프로필·폴더 개정을 확인한다.

폐기 프로필의 합성 HWP·HWPX·XLSX 검사는 XLSX 변경, 이전 인용 거절, 열린 원본 쓰기 차단, 파일 누락, 동일 바이트 교체, 22MiB 파일 세 개의 합산 한도, 폴더 재연결, 업무 이동, 직전 요청 취소를 대상으로 한다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native mixed_auto_refresh_reindexes_only_changed_workbook_and_expires_old_results -- --test-threads=1
cargo test --locked --offline --jobs 1 --manifest-path build/nr22-auto-2533/Cargo.toml --target x86_64-pc-windows-gnu --test nr22_auto -- --nocapture --test-threads=1 --skip office_batch_rejects_duplicate_sources_and_duplicate_approved_citations --skip office_ranked_corpus_checks_exact_ranges_and_rejects_old_batch_hits
```

두 번째 명령을 Windows GNU Rust 1.93.1과 준비 엔진 256패치로 실행했다. 엔진 매니페스트 SHA-256은 `2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611`이다. 제품 라이브러리와 참고 자료 대화상자 및 작업자 모듈을 링크한 격리 하니스에서 38건 통과, 0건 실패, 범위 밖 2건 필터링을 확인했다. 혼합 자동 갱신 표적과 기존 네이티브 작업자·수동 혼합 검색 회귀를 포함한다. 설치본의 자동 타이머는 실행하지 않았다. 합성 파일과 폐기 프로필만 사용했다.
- build/nr22-auto-2533/tests-final.log SHA-256 1dd5b1f77c0fc35bedb323163a20bdb913d5003fcb172cbb0e6e8557cfb0355c
