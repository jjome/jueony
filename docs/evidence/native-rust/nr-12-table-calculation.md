# NR-12 표 계산 결과와 자릿수

G122의 래퍼 범위다. rhwp 수식 평가기를 사용하고 병합된 격자의 셀 주소를 실제 행·열로 조회한다. 정수·소수 1자리·소수 2자리와 천 단위 쉼표를 독립적으로 적용한다. 숫자 평가와 서식 적용을 마친 다음에만 대상 셀 원문을 한 번 교체한다.

Windows 표적 검사 1건 통과. 병합 셀이 앞에 있어 배열 인덱스가 달라진 표에서 `A1`, `A2`, `B2` 주소를 검증했다. 0으로 나누면 두 형식의 저장 바이트가 일치했다. HWP와 HWPX를 다시 열어 계산 결과 `1,234.50`과 원래 입력 셀을 확인했다.

```powershell
cargo test --locked --offline --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/table-spans-qa --test table_calculation
```

캐시 검사 명령과 출력은 `build/rhwp-wrap/table-spans-cached/VerifyCalculation.ps1`과 `build/rhwp-wrap/table-spans-cached/table-calculation.log`에 있다. 결과는 셀 텍스트로 저장한다. 저장 수식 필드와 의존성 재계산, 편집기 계산창 및 한글 비교는 후속 범위다.
