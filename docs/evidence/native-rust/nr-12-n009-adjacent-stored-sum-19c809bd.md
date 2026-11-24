# N009 인접 셀의 저장된 SUM 식 읽기

기준 `19c809bd`, 전용 브랜치 `codex/nr12-n009-stored-19c809bd`. 기존 Windows GNU 캐시와 일치하는 정식 준비 입력 `14adbbf83c779371`, 패치 255개를 확인했다.

한 쪽 비병합 표에서 선택 셀의 바로 왼쪽에 단일 계산 필드로 저장된 정방향 `=SUM(A1:A2)` 형태의 식이 있으면 기존 표 계산 창의 입력란에 그 식을 넣는다. 래퍼는 셀·필드 주소와 명령의 저장값을 확인하고 엔진의 읽기 전용 필드 검사에 통과한 식만 돌려준다. 현재 선택 셀에서도 기존 N009 미리보기 검사를 거친다. 결과란은 사용자 미리보기 동작으로 계산되며, 자동 적용이나 필드 수정은 없다.

```powershell
$o = 'build/rhwp-wrap/nr12-n009-stored'
& "$o/build-wrapper.ps1"
& "$o/run-read.ps1"
& "$o/build-harness.ps1"
$profile = (New-Item -ItemType Directory -Force "$o/final-profile").FullName
$env:APPDATA = $env:LOCALAPPDATA = $env:USERPROFILE = $env:TEMP = $env:TMP = $profile
& "$o/harness.exe" --include-ignored --test-threads=1 --nocapture native_table_overflow_keeps_calculation native_formula_fill_menu
```

전체 Cargo 및 일반 릴리스는 수행하지 않았다.

격리 Win32 표적 2건과 내부 읽기 표적 1건이 통과했다. HWP/HWPX 재열기 뒤 실제 표 계산 창에서 저장식이 입력란에 나타났고, 다른 식으로 미리보기한 계산값은 결과란에서 별도로 표시됐다. 기존 수식 채우기, 같은 값 승인 시 무변경, 이전 입력에 대한 Undo 및 원본 파일 바이트도 확인했다. 내부 표적은 양형식의 주소 실패·중첩·기존 보호/역순 선택 차단을 확인했다. 저장식을 포함한 별도 보호 대상과 역순 식 시료는 HWPX에서 자동 입력을 거절했다. 두 복합 시료는 손실 방지 검사에서 HWP 변환을 거절했고 원래 HWPX 바이트를 유지했다.

| 로그 | SHA-256 |
| --- | --- |
| `read-final.log` | `8c13c7a13b9dd557e727258095d67c4d013671ea7567393527d4a428fd5abed6` |
| `win32-final.log` | `d519b2865dd2517d9f7dd339022adf747d648f6449b98b63366656076e5e9083` |
