# NR-12 N009 열린 HWP 원본과 SUM 사전 검사 파일 결속

기준 `4f905d1178e0cac451f92b9e43f467ea338664b3`. 53차의 단일 평면 표 `SUM(A1:A2)` 3→9 합성 시료를 재사용한다. 래퍼 생성 표적은 기존 무편집 CFB 스트림 대조, 갱신본의 두 값 바이트 이외 원시 레코드 보존, 동일 형식 재열기를 먼저 완료한다. 모두 통과한 경우에만 폐기 위치에 원본·갱신 사본과 두 전체 파일의 SHA-256을 새 파일로 기록한다.

앱 표적은 시료를 새 폐기 경로에 복사해 파일 바인딩으로 연다. `FileBinding::verified_history_source`의 경로·형식·개정 및 실제 바이트를 확인한다. 바인딩이 반환한 원본과 무편집 인코딩의 전체 CFB 바이트가 같은 조건은 53차의 스트림 단위 대조와 별도로 단언한다. CFB 비교를 통과한 갱신 사본의 바이트는 먼저 SHA-256으로 결속하고, 읽어서 수식 캐시 9와 참조·이웃 보존을 확인한다. 원래 파일을 갱신본으로 교체하는 코드는 없다.

원본을 같은 폴더로 옮겨 복사한 뒤 기존 경로에 같은 바이트와 새 FileId가 있는지 확인한다. 기존 FileId는 옮긴 파일에 남아야 하며, 이전 바인딩의 재인증과 `view_source`는 거절돼야 한다. HWP 제품 갱신과 Undo 이력은 그대로 막혀 있어야 한다. HWPX 제품 코드에는 변경이 없다.

Rust 구문 검사 및 `git diff --check`를 수행했다. Cargo·링크·시험·HWND는 이번에 실행하지 않았다. 아래 실행에서 전체 무편집 바이트 비교가 실패하면 스트림 보존을 근거로 전체 파일 동일성을 주장하지 않는다.

```powershell
$env:JUEONY_N009_BOUND_SUM_PROOF = (New-Item -ItemType Directory -Path $disposableProofFolder).FullName
& $wrapperTests --exact rhwp::table_formula_fill::stored_sum_probe::n009_hwp_sum_write_bound_source_proof --ignored --nocapture --test-threads=1
& $appLibTests --exact n009_formula_read_test::n009_bound_hwp_sum_checks_raw_proof_and_same_byte_replacement --ignored --nocapture --test-threads=1
```
