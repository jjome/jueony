# NR-25 ff477bdc 정규 설치 편집 동작 검수

작업 17 · 2026-11-25 · Windows x64

제품 기준 `ff477bdc65f9fa9b0dd056b67cb1cdee18892417`과 준비 엔진 `14adbbf83c779371`(255패치)을 사용했다. 작업 17의 기존 포터블 패키지 매니페스트 SHA-256은 `7f7fe2301a3eb88e92659d8743297fecf231b159bf31548438c4b252fa5120b7`이며 GUI SHA-256은 `a462dd0ff13eb254fe94cd9f779de105d940a8dc0ef4ad96203ac8273a0eb0f7`이다. 세 검수는 각각 빈 폐기 Known Folder에서 이 정규 GUI의 지문을 확인한 뒤 시작했다. 기존 빌드·설치 출처와 메뉴 등록 결과는 이전 근거에 있다. [정규 설치와 등록 검수](nr-26-ff477bdc-installed-menu-recheck.md)

| 항목 | 정규 설치본 실행 결과 |
| --- | --- |
| A049 `1782` | 합성 HWPX 두 행 표를 정규 나누기 메뉴로 호환되는 한 행 표 두 개로 만들었다. 취소 후 내보낸 사본은 두 표, 승인 후 저장 사본은 두 행 한 표였다. Undo 한 번으로 두 표가 복원됐다. 뒤쪽 셀과 인접 본문 보존, 정규 GUI 재열기, 입력 해시 보존을 확인했다. 취소와 Undo 사본은 바이트까지 일치했다. |
| 본문 PNG `1625/1626` | 두 본문 문단과 쪽 나누기를 정규 창에서 만들고, 첫 문단 끝에 합성 PNG를 일반 파일 선택기로 넣었다. 앱 전용 복사 후 같은 탭의 둘째 문단에서 취소한 뒤 승인했다. HWPX에 문단별 한 장씩 저장됐고 두 그림 크기와 PNG 바이트가 일치했다. 정규 GUI 재열기와 사본 보존을 확인했다. |
| N013 `1637` | 합성 업무의 HWPX에서 새 문단 스타일을 생성한 뒤 `Ctrl+2`에 배정했다. 승인 창에서 이름과 번호를 확인했다. 대상 정규 창이 포그라운드이면서 포커스를 가졌을 때만 입력 큐의 Ctrl 상태를 설정해 키를 전달하고 복원했다. 저장 문단의 스타일 ID가 `22`로 바뀌었고 본문, 업무 파일, 원본 해시를 보존했다. 정규 GUI 재열기도 확인했다. |

## 재현과 로그

별도 폐기 Known Folder 프로세스에서 아래 명령을 `Table`, `Png`, `Style`마다 한 번씩 실행한다. 각 `$scratch`는 새 경로다.

```powershell
$run = 'build/task17/ff477bdc'
$receipt = Get-Content "$run/n045.json" -Raw | ConvertFrom-Json
$editor = $receipt.binaries | Where-Object name -eq 'jueony-editor-native.exe'
& ./scripts/Verify-NativeInstalledEdits.ps1 -Probe $probe -SourceRoot "$run/source" `
  -InstallDirectory (Split-Path $editor.installed) -EditorSha256 $editor.sha256 `
  -ScratchDirectory $scratch
```

세 실행 종료 코드는 `0`이다. 로그는 `build/task17/ff477bdc/`에 보존했다.

| 로그 | SHA-256 |
| --- | --- |
| `applied-table.log` | `c518b66e5f8c9b7bb40ed95f34ab88f559c2c1fb40111d274f3d55d2b6f28a7b` |
| `applied-png-final.log` | `f2304306dcf89d78c50deb8fbcd35a882044cd181ced979b8be212e8973d8403` |
| `applied-style.log` | `5a5df9c3976f3a3d8332141675367d0cfc7fd7b6615e5270be7a347b80d47356` |

초기 PNG 입력은 그림의 문단 내 위치 또는 원본 쪽의 다른 개체 때문에 복사 조건을 만족하지 못했다. 진단 로그를 보존했고 최종 검수에서는 정규 메뉴로 문단을 다른 쪽에 둔 합성 파일과 원본 문단 끝 그림을 사용했다. 이번 실행은 실제 적용을 HWPX에서 확인했다. HWP의 PNG·N013 실제 적용, 클린 Windows, 실제 물리 입력 및 IME, 한글 2024, 외부 계정·기관망·인쇄는 `NOT_RUN`이다.
