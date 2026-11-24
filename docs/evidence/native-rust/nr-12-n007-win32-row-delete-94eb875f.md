# N007 반복 제목 표의 Win32 행 삭제

기준 `94eb875f8a6369c415cccccee62f87e9c9fe0ec3`, 브랜치 `codex/nr12-n007-win32-94eb875f`. 엔진 ID `14adbbf83c779371`, 패치 255개를 확인했다. 패치와 준비 스크립트가 기존 정식 검증의 입력과 일치해 검증된 Windows GNU 엔진 캐시를 재사용했다.

기존 G098 메뉴는 현재 메뉴 상태와 실행 시점 모두 같은 구조 판단 경로를 사용한다. 실제 HWND를 격리 데스크톱에 열어 셀을 마우스 메시지로 선택하고, `WM_INITMENUPOPUP` 후 메뉴 활성 상태를 읽었으며, `WM_COMMAND`로 행 삭제·Undo·Redo를 실행했다. 검증에 필요한 변경은 테스트 코드에만 있다.

- 합성 HWP/HWPX의 4×2 표에서 첫 제목행이나 첫 본문행을 별도로 삭제했다. 제목 구분, 생존 셀 내용, 정확히 한 번 Undo/Redo, 같은 형식 사본 재열기 후의 조판, 원본 파일 바이트를 확인했다.
- 두 번째 제목행과 삭제 뒤 유일하게 남은 제목행, 가로 병합과 제목·본문 경계를 가로지르는 세로 병합 사례에서 메뉴가 비활성이고 강제 `WM_COMMAND`도 문서 버전과 조판을 유지했다.
- 두 표가 있는 문서에서 첫 제목행은 거절됐다. 삭제 가능한 첫 본문행을 선택한 직후 다른 1행 표를 선택하면 메뉴가 비활성으로 갱신됐고, 강제 실행으로 어느 표도 바뀌지 않았다.

```powershell
$o = 'build/rhwp-wrap/nr12-n007-win32'
& "$o/build-wrapper.ps1"
& "$o/build-harness.ps1"
$profile = (New-Item -ItemType Directory -Force "$o/profile").FullName
$env:APPDATA = $env:LOCALAPPDATA = $env:USERPROFILE = $env:TEMP = $env:TMP = $profile
& "$o/harness.exe" --test-threads=1 --nocapture native_n007_repeated_row_menu native_delete_table_strips_preserves_survivors
```

표적 2건 통과, 실패 0건. `win32.log` SHA-256은 `5d5da070fc4b1d647082749a92d665de6368cdad7eccf8c89d7d3409e5a1bbcb`다. 전체 Cargo, 정규 릴리스 재빌드, 공급자 경로는 이 검증 범위 밖이다.
