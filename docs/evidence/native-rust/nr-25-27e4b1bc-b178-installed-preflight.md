# NR-25/26 27e4b1bc B178 정규 설치 검수 준비

작업 17 · 2026-11-25 · 01번 패키지 인계 대기

제품 `27e4b1bc395f93d413b954927884db9b7e19ce8e`, 트리 `1b741abc49abac690e51fd08c284228f7f60a728`를 기준으로 했다. 예정 준비 엔진은 `2d33cc40da36477e`(256패치)다. 인계 뒤 실제 제품·엔진 매니페스트와 정규 패키지 매니페스트, 설치 EXE 세 종을 인계 근거와 대조한다. 이전 `5fc25ea0` 설치본에 이 검사를 실행하지 않았다.

고정 `basic-rectangle.hwpx`의 SHA-256은 `89f1f24160ba93f1590f3dfc8e2b8a2f1010f95653ad2154001fccb76adcd084`다. XML에서 직접 사각형 하나와 저장 크기 `7200 × 3600 HWPUNIT`를 확인했다. 설치 문서 CLI로 이 합성 입력을 HWP로 준비한다. 무손실 변환이 거절되면 HWP는 미검증으로 남기고 호환되는 합성 HWP를 확보한다.

정규 P 키를 앱의 메시지 큐로 전달해 **선택 사각형 정보**의 편집 가능한 필드 `610`을 검사한다. 너비와 높이를 각각 원본에서 시작해 한 번에 한 축만 300 HWPUNIT 늘린다. 같은 값을 입력하고 취소한 뒤 다시 열어 원래 치수를 확인한다. 승인·Undo 사본을 같은 형식으로 저장하고 정규 GUI로 재열어 P 키 치수, 반대축, 개체 배치·채움·선 및 인접 본문 보존을 확인한다. 원본과 재열기 전후 사본 해시도 대조한다. 좌표는 고정 합성 사각형 중심의 쪽 기준 DIP이며, 임시 프로필마다 실행한다.

```powershell
& ./scripts/Verify-NativeInstalledRectangleAxis.ps1 -Hwp:$hwp `
  -SourceRoot $pinnedSource -InstallDirectory $installed `
  -EditorSha256 $editorHash -DocumentCliSha256 $documentCliHash `
  -ScratchDirectory $scratch
```

PowerShell 구문 검사와 합성 XML 대조가 통과했다. `build/task17/27e4b1bc/b178-preflight.log` SHA-256은 `44a8e4e2dbb37786f5c9d8794be7346ba3d1a794ca2a2ca04fc03d72da5a7653`이다. 새 빌드·설치·정규 GUI 실행·물리 키 입력은 `NOT_RUN`이다. OS 설정은 변경하지 않았다.
