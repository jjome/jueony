# NR-12 A048/N008 내부 행 경계 나누기

기준 `4fbd861723c3acc890572348ffdd9d633e4a2b46`. 생산 래퍼, 메뉴 및 엔진 패치에는 변경이 없다.

- 한 쪽 2×2 합성 표에서 행 경계 1로 분리한 HWPX를 저장·재열었다. 앞·뒤 1×2 표는 비어 있는 문단 하나로 구분되며, 앞 표 ID 유지와 뒤 표 새 ID, 각 표의 너비·높이, 셀 좌표·너비·높이·텍스트, 한글 및 보조 평면 문자, 후속 본문과 한 쪽 배치를 확인했다. 재열기한 뒤 표의 셀 문단에서는 `raw_header_extra[6..10]`만 달랐다. 고정 파서에서 이 구간은 HWPX `hp:p/@id`의 모델 표현이며 뒤 행의 문단 ID는 2→4, 3→5였다. 이 네 바이트만 보정한 셀 모델 비교는 일치했다.
- 동일한 HWP는 공개 래퍼에서 `UnsupportedContent`로 거절됐고 원래 인코딩이 유지됐다. 합성 대조에서 엔진 내부 함수를 사용해 동일 형식 저장·재열기를 진행하자 표와 셀 모델, 후속 본문과 한 쪽 배치가 유지됐다. 래퍼 체크포인트 복원은 두 형식에서 원래 인코딩 전체를 복원했다.
- 캡션, 경계를 가로지르는 세로 병합, 후속 본문이 명시적인 쪽 나눔으로 둘째 쪽에 있는 시료는 두 형식에서 거절됐다. 원본 인코딩과 쪽 조판이 유지됐다. 행 0과 행 끝도 격자 변경 없이 `InvalidRange`였다.
- 기존 격리 Win32 승인 창에서 취소·오래된 대상 거절, 정상 승인 후 HWPX 사본 재열기, 한 번 Undo, 두 번째 Undo의 버전 불변, 디스크 원본 바이트와 양형식 병합 시료의 메뉴 차단을 확인했다.

Windows GNU에서 공식 255패치 `14adbbf83c779371` 캐시를 재사용했다. 고정 기준과 `04488c73`의 엔진 패치 및 준비 스크립트에 차이가 없었다. 새 링크는 가용 물리 메모리 2 GiB 이상을 확인한 뒤 실행했다.

```powershell
$d = (Resolve-Path 'build/rhwp-wrap/nr12-n008-split').Path
& "$d/wrapper-unit.exe" --test-threads=1 --nocapture table_rows::tests
$p = (New-Item -ItemType Directory -Force "$d/profile").FullName
$env:APPDATA = $env:LOCALAPPDATA = $env:USERPROFILE = $env:TEMP = $env:TMP = $p
& "$d/harness.exe" --include-ignored --test-threads=1 --nocapture native_a048_menu_confirms_cancels_and_reopens
```

빌드 스크립트는 위 격리 폴더의 `run.ps1`, `build-wrapper.ps1`, `build-harness.ps1`이다. 범위는 합성 문서다. 실제 외부 HWP와 이동한 HWPX 문단 ID를 참조하는 개체는 검증하지 않았으므로 HWP 차단 및 복합 구조 거절을 유지한다.

최종 래퍼 10건과 격리 Win32 1건 통과. wrapper.log SHA-256 f96523f56bc74eb03c026278b7f93dd1c4a23f8838c38c5ea267738be0927111. win32.log SHA-256 9498e64819c1191880e28115e30db09da98621ebbd8425974ab9341ee3e8ae1a.
