# NR-12 날짜 계열 채우기

G121과 N010의 날짜 범위다. 평면 표의 `YYYY-MM-DD` 시드에서 한 행 또는 열을 따라 일·월·년 간격을 적용한다. 월과 년은 원래 시드의 일자를 기준으로 대상 달의 말일에 맞춘다. 잘못된 날짜나 지원 연도 범위를 벗어나는 계열은 편집 전에 거절한다. 모든 대상은 하나의 롤백 경계 안에서 갱신된다.

Windows 표적 검사 3건 통과. 일·월·년 간격, 윤일, 월말, 음의 년 간격을 HWP와 HWPX에서 다시 열어 확인했다. 채우기 전 체크포인트로 복원한 뒤 두 형식의 바이트가 같았다. 마지막 대상이 병합 셀이어서 실패한 경우 앞쪽 두 셀 변경도 롤백됐다.

```powershell
cargo test --locked --offline --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/table-spans-qa --test table_dates
```

캐시 검사 명령과 출력은 `build/rhwp-wrap/table-spans-cached/VerifyDates.ps1`과 `build/rhwp-wrap/table-spans-cached/table-dates.log`에 있다. 간격을 명시하는 래퍼 API를 검증했다. 간격 자동 감지, 수식 채우기, UI·Agent 및 한글 비교가 남아 있다.
