# NR-25 ff477bdc 정규 설치 HWP 편집 동작

작업 17 · 2026-11-25 · Windows x64

제품 `ff477bdc65f9fa9b0dd056b67cb1cdee18892417`, 준비 엔진 `14adbbf83c779371`(255패치), 포터블 패키지 매니페스트 SHA-256 `7f7fe2301a3eb88e92659d8743297fecf231b159bf31548438c4b252fa5120b7`을 사용했다. 각 검수는 별도 빈 폐기 Known Folder에서 실행하며 설치 GUI `a462dd0ff13eb254fe94cd9f779de105d940a8dc0ef4ad96203ac8273a0eb0f7`와 CLI `9f0d7de472f5c24b9f5d01432f84ef8e6c4d023c3e0a7a64ef3c8239247dfd36`을 검증했다. 새 빌드를 시작하지 않았다. [기존 설치와 HWPX 증거](nr-25-ff477bdc-installed-edit-activation.md)

| 검수 | HWP 실제 설치본 결과 |
| --- | --- |
| 본문 PNG `1625/1626` | 그림을 첫 문단 끝에 넣고 같은 탭의 둘째 문단에 붙여넣었다. 취소 사본은 그림 한 장을 유지했다. 승인 사본에서 각 문단의 그림 바이트와 크기가 일치했다. Undo 한 번으로 원래 본문과 그림 한 장이 복원됐다. 취소·Undo 사본은 삽입 직후 HWP와 바이트가 같았다. |
| N013 `1637` | 합성 문단 스타일의 `Ctrl+2` 배정 확인 창에서 취소한 뒤 저장한 HWP의 스타일과 본문이 그대로였다. 다시 배정을 승인하고 대상 정규 창의 입력 큐에 합성 Ctrl과 숫자 키를 전달했다. 승인 사본의 문단 스타일 ID는 `22`였다. Undo 한 번으로 초기 스타일과 본문을 복원했다. 취소·Undo 사본은 스타일 생성 직후 HWP와 바이트가 같았다. |

두 항목의 승인·취소·Undo 사본을 각각 정규 GUI에서 다시 열고 종료했으며 재열기 전후의 해시가 같았다. PNG의 합성 입력 HWP SHA-256은 `426f2083b4d3ad6f2c66ce9e06664f8410aa6248b19e4c9eae5dd5f8681dcefe`, N013 입력 HWP SHA-256은 `b749862bbb2f58f307e23126cc7fdeed838342c316e0731d4afc7f1aadaf4d5d`였다. 두 입력과 합성 업무 파일은 유지됐다. GUI 입출력은 HWP였다. CLI는 HWP 형식을 확인하고 구조 비교에 필요한 별도 HWPX 사본만 생성했다. 새 문서의 기본 저장 필터는 HWPX여서 PNG의 빈 합성 문서는 먼저 HWPX로 저장하고 CLI로 HWP 입력을 만든 뒤 검수했다. 기존 HWPX 편집 검수는 다시 실행하지 않았다.

```powershell
$run = 'build/task17/ff477bdc'
$files = (Get-Content "$run/n045.json" -Raw | ConvertFrom-Json).binaries
$editor = $files | Where-Object name -eq 'jueony-editor-native.exe'
$cli = $files | Where-Object name -eq 'jueony-doc.exe'
& ./scripts/Verify-NativeInstalledEdits.ps1 -Probe $probe -Hwp `
    -SourceRoot "$run/source" -InstallDirectory (Split-Path $editor.installed) `
    -EditorSha256 $editor.sha256 -CliSha256 $cli.sha256 -ScratchDirectory $scratch
```

별도 폐기 프로필에서 `Png`와 `Style`을 각각 실행한다. 두 실행의 종료 코드는 `0`이었다. 로그는 `build/task17/ff477bdc/`에 보존했다.

| 로그 | SHA-256 |
| --- | --- |
| `hwp-png2.log` | `ec7ca535cc78374d741e212669f6e14aca384fc4aac688c4d52fa3860b533040` |
| `hwp-style1.log` | `66d5a1c7595c080a602e9e864c4fdfbbb0d9f66ce82c195c39b4b9f974069492` |

실제 물리 키보드·IME, 한글 2024, 클린 Windows, 운영 계정·기관망·실제 인쇄는 `NOT_RUN`이다.
