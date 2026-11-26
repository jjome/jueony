# NR-12 / NR-21 N005 4행·열 격자 분할

36차 고정 후보 `5ec0b6e1b37659a5ebeb6e6b8f0d92e424106c77`에서 분기했다. 새 치수는 HWP·HWPX의 1×4, 4×1, 4×3, 3×4, 4×4다. 2×4 및 5행 이상은 기존 거절 범위다. 기존 단일 구역·단일 쪽 평면 비병합 셀을 전제로 하며, 분할 축의 너비와 높이가 정확히 나뉘어야 한다. 기존 네 트랙 공용 격자 및 HWPX 재열기 증명을 새 치수에 재사용했다. 렌더 경계의 기존 허용치, HWP 구조 및 원시 레코드 검사, 병합·쪽 손실 거절은 그대로다.

수동 분할과 Agent 1831은 같은 검증을 사용한다. 승인 치수·소유자·업무·원본 확인 경로는 기존 경로를 유지한다. 새 HWND 실행은 수행하지 않았다. 기존 메뉴 시험의 범위 밖 입력은 5×3으로 옮겼다.

Windows GNU Rust 1.93.1과 공식 257패치 `ccf528d99a449241`의 18차 읽기 전용 캐시로 독립 래퍼 시험기만 링크했다. 앱 전체 링크는 하지 않았다.

```powershell
pwsh -NoProfile -File build/n005-grid-four/check.ps1 -Link
$exe = 'build/n005-grid-four/subdivision.exe'
& $exe --exact rhwp::cell_subdivision::tests::new_four_track_dimensions_round_trip_in_both_formats --test-threads=1 --nocapture
& $exe 'rhwp::cell_subdivision::tests::' --test-threads=1
```

exact 1건 안에서 5개 치수 × 2형식의 양성 사례와 각 분할 축의 나머지 음성 사례를 확인했다. 동형식 저장·재열기에서 모든 새 칸, 첫 칸 원문·직접 굵게 서식, 이웃 셀, 전체 프레임을 대조했다. HWP의 행 높이와 표 밖 원시 데이터, HWPX의 재열기 행 높이 및 페이지 투영을 검사했다. 정상 적용 뒤 체크포인트 복원과 치수 거절 모두 이전 바이트와 페이지를 재현했다. exact와 이를 포함한 래퍼 회귀 13건의 종료 코드는 각각 0이다.

`build/n005-grid-four/exact.log` SHA-256 `01a9db40c8afea2054c0c8051019890439bfbcfc5bb78ac5bfd82716c917d13a`, `tests.log` SHA-256 `f9c81c8d30bb231b6d13a7fb3f6f785ed0bcb7d1f49af3de2df2b934da9ee27e`.
