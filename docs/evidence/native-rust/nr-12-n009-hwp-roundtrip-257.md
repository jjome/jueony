# NR-12 N009 HWP 저장 SUM 원시 레코드 대조

기준은 `1bd49fd62f997b6c4a0a3c724d744eec93e86a2a`, 공식 엔진은 257패치 `ccf528d99a449241`이다. 캐시의 준비 매니페스트 SHA-256은 `51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390`이다.

제품의 수식 읽기는 HWP에도 허용한다. 저장값 갱신의 `sum_refresh_plan`은 HWPX만 허용한다. 이전 255패치 점검에서는 적격 기존 HWP 필드를 찾지 못했고, 합성 필드의 모델 속성 비교만 실행했다. HWP 직렬화는 필드 제어 레코드와 종료 마커를 재구성하므로 먼저 원시 레코드를 대조해야 한다.

확장한 래퍼 표적은 HWP/HWPX 2×3의 `=SUM(A1:A2)`와 저장된 값 3을 출발점으로 삼는다. 참조 셀만 20으로 바꾼 파일을 열어 별도 사본의 21을 대조한다. HWP에서는 합성 원본·무편집 사본·갱신 사본의 CTRL_HEADER에서 명령 길이와 명령 본문을 제외한 바이트, PARA_TEXT에서 표시값을 제외한 바이트 및 필드 시작·종료 슬롯을 비교한다. 공개 HWP 미리보기·적용 거절과 동일 재인코딩, 오래된 수식 명령 거절, 이웃 셀·쪽 격자·체크포인트 복원도 단언한다. 합성 필드 한 개에서 통과해도 기존 작성 도구가 만든 필드의 추가 레코드나 마커가 보존된다는 증거는 별도로 필요하다.

공식 캐시로 Windows GNU의 `rustc --test --emit=metadata`가 종료 코드 0이었다. 링크와 실행은 병행 Windows Cargo 작업 때문에 대기했다. 아래 필터는 정확한 후속 실행 대상이다.

```powershell
& "$out/wrapper-unit.exe" --exact rhwp::table_formula_fill::stored_sum_probe::n009_refresh_stored_sum_witness --nocapture --test-threads=1
& "$out/wrapper-unit.exe" --exact rhwp::table_formula_fill::stored_sum_probe::n009_stored_sum_accepts_one_direct_cell_without_widening_the_grammar --test-threads=1
& "$guiTests" --ignored --test-threads=1 --nocapture native_openai_n009_stored_sum_refresh_uses_a_local_plan
```

Win32 필터는 HWPX의 정순 범위/직접 셀 SUM, HWP의 전송 전 거절, `readonly`·`late-source`·`late-protection`·`late-lock`을 포함한다. 격리 HWND·파일 잠금/교체·외부 작성 HWP는 이 회차에 실행하지 않았다.
