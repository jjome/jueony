# N007 반복 제목 표의 첫 본문 행 삭제

기준 `224253fd3294c15a5c3e3b136e563230803a50c9`, 브랜치 `codex/nr12-n007-delete-224253fd`. 공식 준비 입력 `14adbbf83c779371`의 패치 255개와 소스 파일 2,117개를 공식 스크립트로 대조했다. 기준의 엔진 패치와 준비 스크립트가 검증된 오프라인 릴리스 캐시의 입력과 일치함을 확인한 뒤 같은 Windows GNU 엔진 rlib를 사용했다.

기존 G098 행 삭제의 원자 변경, 원시 구역·다른 구역·리소스 대조, 실제 페이지 격자 확인을 재사용한다. 한 쪽에서 온전히 렌더되는 평면 반복 제목 표에서 연속 제목 구간 뒤의 첫 본문 행을 삭제하며, 삭제 후 본문 행을 최소 하나 남긴다. 기존 G098 수동 명령도 같은 조건을 사용한다. 내부 Agent의 삭제 제안과 승인은 각각 별도 타입을 갖는다. 문서와 선택을 묶고, 승인 전에 같은 형식의 합성 사본을 편집·저장·재열기한다. 메뉴나 공급자 쪽 Agent 라우팅은 추가하지 않았다.

- `table_pagination` 4건 통과. 두 형식에서 4×2 표가 3×2가 됐고 제목 2행, 남은 본문 값, 1쪽 배치가 유지됐다. 제목, 이후 본문, 열, 유일하게 남은 본문 행의 삭제는 거절했다.
- `table_rows::tests` 9건 통과. 첫 본문과 제목을 가로지르는 세로 span 및 첫 본문의 가로 span을 실제로 가진 3×2 시료에서 양형식 삽입·삭제가 차단됐다. 거절 전후 동일 형식 인코딩 바이트가 일치했다. 기존 G098과 A048/A049 회귀도 통과했다.
- 전체 Windows 에디터 테스트 바이너리의 N007 표적 2건 통과. 삭제와 기존 삽입을 HWP/HWPX 각각에서 실행했다. 삭제 제안 취소와 빈 배치, 변경된 선택, 오래된 버전은 기록을 만들지 않았다. 정상 삭제 후 여섯 비병합 셀, 제목 분류와 남은 텍스트, 한 번의 Undo/Redo, 같은 형식 사본의 재열기 조판 및 입력 파일 바이트를 확인했다. 전체 테스트 스위트와 HWND 메뉴는 실행 범위에 포함하지 않았다.

```powershell
$o = 'build/rhwp-wrap/nr12-n007-delete'
./scripts/Test-NativePreparedEngine.ps1 -PreparedEngine build/rhwp-wrap/pinned-rhwp -ReferenceEngine build/rhwp-engine/source-14adbbf83c779371
& "$o/run-wrapper.ps1"
& "$o/run-wrapper-unit.ps1"
& "$o/build-agent.ps1"
& "$o/harness.exe" --test-threads=1 --nocapture n007_approved_body_row
```

래퍼·에디터 라이브러리·에디터 테스트 바이너리는 고정 Rust 1.93.1 Windows GNU 도구로 빌드한다. Agent 실행의 `APPDATA`, `LOCALAPPDATA`, `USERPROFILE`, `TEMP`, `TMP`는 전용 폐기용 프로필을 사용한다.

| 로그 | SHA-256 |
| --- | --- |
| `manifest.log` | `56634df3a01995cccf5014e2bc42e919212cfd8f171b62f722aa439b30bab4b0` |
| `wrapper.log` | `4490b1a3fe3c867e91efe0b34fe79350d8a6526db76a40fd77d95329b6fae791` |
| `wrapper-unit.log` | `064fb75e3beff1b2381daf7bc278df46636f91f32dcc7500a460bf7b96e143b5` |
| `agent.log` | `998391bd91de748d6a0187f2b0f71683b5271f86cbeb26414d310a589b5f90d6` |
