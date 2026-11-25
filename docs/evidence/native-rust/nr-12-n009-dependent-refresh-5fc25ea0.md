# N009 저장 SUM의 의존 수식과 분할 표 보호

기준은 `5fc25ea0a6cd18f0a3526c350234d4faf8925bfa`다. 기존 계산 창이 호출하는 `Jueony` 미리보기·승인·저장 서비스에 합성 HWPX 회귀 두 건을 추가했다. 기존 엔진의 `sum_refresh_plan`은 페이지가 하나를 넘거나 `dependentChanges`가 비어 있지 않으면 갱신 후보를 만들지 않는다.

- 한 쪽 표에서 B1의 `=SUM(A1:A2)`와 C1의 `=SUM(B1:B1)`이 각각 3으로 저장된다. A2를 2에서 20으로 수정하면 일반 계산은 21을 반환한다. C1만 독립식 `=SUM(A1:A1)`으로 바꾼 대조군에서는 B1의 저장 3 → 계산 21 승인을 만들 수 있다. 의존 시료에서는 새 미리보기가 `Unsupported`, 편집 전 토큰으로 승인하면 `StaleVersion`이다. 쓰기 전 거절하므로 원복할 중간 변경이 생기지 않는다. 거절 전후 직렬화 바이트와 전체 페이지 조판이 일치하고 사본 재열기에서 두 수식과 저장값 3, A2 값 20이 유지된다. Undo 한 번은 A2를 2로 복원하며 추가 Undo 항목이 없다.
- 12행 표는 분할 전 한 쪽에서 승인 미리보기가 가능하다. 본문을 추가하고 재열면 같은 표 주소의 3번째 행과 12번째 행이 각각 첫째·둘째 쪽에 조판된다. 분할 후에는 미리보기가 `Unsupported`이며 거절 전후 직렬화 바이트와 조판이 일치한다. 사본 재열기에서도 두 저장식, 값 3, 두 쪽 조판이 유지되며 Undo 이력이 없다.

공식 입력 `14adbbf83c779371`의 255패치 Windows GNU 엔진 캐시를 사용했다. 기준과 공식 엔진 입력 검증 커밋 `04488c73` 사이의 패치 및 준비 스크립트 차이는 없다. 준비 매니페스트 SHA-256은 `6a05192acc56c0fcdec2d5bcdb51fef90b3da093968852c1cf4dd8c486b21b23`이다.

기존 N009 앱 서비스 하니스와 같은 캐시로 `apps/editor-native/src/lib.rs`를 `rustc --edition 2024 --test --cfg 'feature="native-isolated-desktop-tests"'`로 링크하고 다음 필터를 실행했다. 최종 링크 전 가용 메모리는 4,972,908 KiB였다.

```powershell
$d = 'build/rhwp-wrap/nr12-n009-dependent'
& "$d/run-read.ps1"
& "$d/read-tests.exe" --test-threads=1 --nocapture n009_formula_read
```

기존 HWP/HWPX 동작을 포함해 3건 통과. 로그 `build/rhwp-wrap/nr12-n009-dependent/service.log` SHA-256은 `63ecd2d1d0b3d91a0fd45820b535688ce3f7fc7df4af6db293b24dd4f34b35dd`다. 이 서비스 하니스에서 별도 HWND 필터는 0건을 선택했다. 신규 시료의 실제 모달 표시, 전체 Cargo, 일반 릴리스 및 외부 연동은 검증하지 않았다.
