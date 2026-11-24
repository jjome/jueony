# N009 계산 창의 저장 SUM 갱신 승인

기준 `f3117723`, 전용 브랜치 `codex/nr12-n009-refresh-dialog-f3117723`. 엔진 패치와 준비 스크립트가 기존 정식 준비 입력 `14adbbf83c779371`의 255패치 캐시와 일치했다. 공용 메뉴 등록 파일은 수정하지 않았다.

기존 표 계산 창은 선택 셀 왼쪽의 SUM에 대해 서비스 미리보기가 성공했을 때만 별도 갱신 영역을 표시한다. 이 영역은 원래 셀의 행·열, 필드 ID, 저장식·기존값·계산값을 표시한다. 별도 갱신 버튼은 실행 시 다시 현재 선택을 대조하고 처음 검토한 토큰을 기존 서비스에 넘긴다. 위쪽 수식 입력과 일반 적용은 선택된 값 셀의 기존 경로를 사용한다. HWP 저장식은 서비스의 거절에 따라 갱신 버튼이 제공되지 않는다.

```powershell
$o = 'build/rhwp-wrap/nr12-n009-refresh-dialog'
& "$o/build-wrapper.ps1"
& "$o/build-harness.ps1"
$profile = (New-Item -ItemType Directory -Force "$o/profile").FullName
$env:APPDATA = $env:LOCALAPPDATA = $env:USERPROFILE = $env:TEMP = $env:TMP = $profile
& "$o/harness.exe" --include-ignored --test-threads=1 --nocapture native_table_overflow_keeps_calculation native_formula_fill_menu
```

링크 전에 가용 메모리 2GiB 이상인지 확인한다. 전체 Cargo, 일반 릴리스 및 외부 공급자는 검증 범위에 포함하지 않았다.

격리 실제 Win32 표적 2건 통과. HWPX에서 원본 숫자를 2에서 20으로 편집한 뒤 계산 창은 B1의 위치, 식, 저장 3과 계산 21을 표시했다. 취소와 열린 창에서 선택을 바꾼 뒤의 승인 시도는 버전을 유지했다. 별도 버튼의 정상 승인은 정확히 한 리비전을 만들었다. 같은 형식 사본에서 저장값 21과 원래 식, 인접 일반 셀 값 3.0을 확인했다. Undo 한 번 뒤 별도 사본에는 같은 필드 ID와 이전 저장값 3, 입력값 20이 있었다. HWP에서는 별도 버튼과 검토 영역이 제공되지 않았고, 강제 메시지 뒤에도 문서 버전이 유지됐다. 기존 일반 계산과 수식 채우기 회귀도 통과했다.

`win32.log` SHA-256 `035079c5d0db5b412af423251c96cf575eeff21b90b78b33988dad5f45a65ea2`.
