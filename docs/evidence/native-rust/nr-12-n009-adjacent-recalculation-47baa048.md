# N009 저장식으로 인접 값 셀 다시 계산

기준 `47baa048922e73b448acf3af8d35a5b032a16133`, 전용 브랜치 `codex/nr12-n009-recalculate-47baa048`. 정식 엔진 `14adbbf83c779371`의 255패치 준비 입력이 이전 검증과 일치해 같은 Windows GNU 오프라인 캐시를 사용했다.

검증 경로는 기존 표 계산 창이다. B1에 저장된 정방향 `=SUM(A1:A2)`를 오른쪽 C1 입력란에 불러오고, A2 편집 후 현재 입력으로 계산한 값을 명시 승인한다. 승인은 C1의 값에 적용되며 B1에 저장된 식의 갱신은 이 경로의 범위 밖이다. 제품 동작을 다시 구현하는 대신 실제 창의 회귀를 추가했다.

```powershell
$o = 'build/rhwp-wrap/nr12-n009-recalculate'
& "$o/build-wrapper.ps1"
& "$o/build-harness.ps1"
$profile = (New-Item -ItemType Directory -Force "$o/profile").FullName
$env:APPDATA = $env:LOCALAPPDATA = $env:USERPROFILE = $env:TEMP = $env:TMP = $profile
& "$o/harness.exe" --include-ignored --test-threads=1 --nocapture native_table_overflow_keeps_calculation native_formula_fill_menu native_table_calculation_modal
& "$o/run-read.ps1"
```

전체 Cargo, 일반 릴리스 및 외부 공급자 검사는 범위 밖이다.

Win32 표적 3건과 내부 읽기 표적 1건이 통과했다. HWP/HWPX에서 A2를 2에서 20으로 편집하고 오래된 3.00 승인을 거절했으며 문서 버전이 유지됐다. 실제 계산 창은 저장식 그대로 미리보기 21.00을 표시했고, 명시 승인 뒤 C1만 한 리비전 변경됐다. 같은 형식 사본에서 21.00, A2의 20, B1 저장식을 재열기로 확인했다. Undo 한 번은 C1만 3.0으로 되돌리고 A2의 20을 유지했다. 입력 파일 바이트는 동일했다.

기존 계산·채우기와 읽기 제한을 함께 검사했다. 중첩, 잘못된 주소, 보호·역순 선택을 양형식에서 거절했다. 저장식을 포함한 보호 대상과 역순 식 시료는 HWPX에서 자동 입력을 차단했다. 이 두 복합 시료는 HWP 변환에서 `ContentLoss`를 반환해 HWP 재열기는 수행할 수 없었고 HWPX 입력 바이트가 유지됐다.

| 로그 | SHA-256 |
| --- | --- |
| `win32.log` | `44f620c39375bc3d257da6a57188e052c0a8e63633708e7f96fb1a3098fd1c29` |
| `read.log` | `ee4e0c77a856178ed8991a2008df5e38f058c813e64d03304321c0d218aafc69` |
