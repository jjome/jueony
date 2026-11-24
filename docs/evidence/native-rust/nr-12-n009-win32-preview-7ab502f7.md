# N009 정규 표 계산 미리보기

기준 `7ab502f7`, 전용 브랜치 `codex/nr12-n009-preview-7ab502f7`. 읽기 후보 `e172f5da8ec6ae76e5a8f360aa90bca5c3168c5e`를 적용한 뒤 기존 Win32 표 계산 미리보기에 연결했다. 기존 엔진과 준비 스크립트가 검증 입력과 일치했고, 정식 ID `14adbbf83c779371`의 255패치 Windows GNU 캐시를 그대로 사용했다.

기존 계산 미리보기가 성공하고 한 쪽의 안전한 SUM 범위에서 읽기 계약이 같은 식과 결과를 확인하면 결과 옆에 저장값과의 일치 여부를 표시한다. 읽기 계약의 범위 밖에서는 기존 결과 표시를 사용한다. 표시용 문구는 승인에 전달하는 계산값에 포함되지 않는다. 계산 적용, 채우기, 메뉴 연결과 외부 공급자 계약은 변경하지 않았다.

```powershell
$o = 'build/rhwp-wrap/nr12-n009-preview'
& "$o/build-wrapper.ps1"
& "$o/build-harness.ps1"
$profile = (New-Item -ItemType Directory -Force "$o/profile").FullName
$env:APPDATA = $env:LOCALAPPDATA = $env:USERPROFILE = $env:TEMP = $env:TMP = $profile
& "$o/harness.exe" --include-ignored --test-threads=1 --nocapture native_table_overflow_keeps_calculation native_table_calculation_modal native_formula_fill_menu
& "$o/run-read.ps1"
```

스크립트는 작업트리의 무시 경로에 있다. 링크 단계에서 현재 기준의 `pdf_writer`, `miniz_oxide` 의존성을 기존 캐시에서 지정했다. 전체 Cargo와 일반 릴리스는 검증 범위에 포함하지 않았다.

격리 Win32 표적 3건과 내부 읽기 표적 1건이 통과했다. HWP/HWPX에서 실제 계산 창이 SUM의 같은 값과 다른 값에 각각 맞는 문구를 표시했다. 같은 값 승인 뒤 버전과 원본 바이트가 유지됐고, 기존 계산 저장·재열기와 수식 채우기도 통과했다. 내부 표적은 양형식의 보호·중첩·역순·범위 거절과 재인코딩·Undo 이력 불변을 확인했다.

| 로그 | SHA-256 |
| --- | --- |
| `win32.log` | `e67ecee365318554d4bd10cf7ab900bd578b9984b9ce77aa06bf9c2501b0fc25` |
| `read.log` | `f7c59f813356adac64e49c015c662e5fd39fb7c0714d88813464ac98329fa57d` |
