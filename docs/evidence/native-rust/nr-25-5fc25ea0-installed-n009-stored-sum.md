# NR-25/26 5fc25ea0 정규 설치 N009 저장 SUM

작업 17 · 2026-11-25 · Windows x64

제품 `5fc25ea0a6cd18f0a3526c350234d4faf8925bfa`, 준비 엔진 `14adbbf83c779371`(255패치). 기존 키트의 패키지 매니페스트와 실행 파일 3종을 다시 대조했고 설치 폴더의 3종 지문도 인계값과 동일했다. 설치 GUI SHA-256은 `c0feefc04080dcc83dbe9e28630bc591499348bc22e9853eb5c8af8c2b670324`다. [공식 키트와 설치 지문](nr-25-5fc25ea0-installed-proposal-consent.md)

작업 07의 별도 합성 문서 경로는 확보하지 못했다. 새 폐기 Known Folder에서 정규 메뉴로 3×3 표를 만들고 A1~A3에 1, 2, 0을 입력했다. B1~B2를 선택하여 정규 **수식 채우기**로 B1에 `=SUM(A1:A2)`를 저장했다. HWPX의 저장값은 `3.00`이었다. 저장식이 이미 들어간 HWPX의 HWP 변환은 `Document(ContentLoss)`로 거절됐다. HWP 대조군은 빈 표만 설치 CLI로 변환하고 정규 HWP의 수식 채우기로 동일 식을 저장해 만들었다.

- **HWPX 통과.** A2에 0을 덧붙여 20으로 바꾼 뒤 C1을 선택했다. **표 계산** 창에서 왼쪽 B1, 필드 `627469686`, 저장 `3.00` → 계산 `21.00`을 확인했다. 취소하고 다시 열자 기존 표시가 같았다. 저장식 갱신 버튼 `617`을 눌러 승인했다. 같은 형식의 사본에서 필드 ID·식과 A2 값 20을 유지하면서 B1은 `21.00`이 됐다. Undo 한 번 뒤 B1은 `3.00`이고 A2는 20이었다. 두 사본을 정규 GUI에서 다시 열었고 파일 해시가 보존됐다.
- **HWP 차단 통과.** 같은 형식으로 저장한 HWP를 정규 GUI에서 다시 열었다. C1 **표 계산**의 입력란에 인접 저장식이 표시됐고, 갱신 버튼 `617`과 요약 `618`은 없었다. 해당 명령 메시지를 직접 보내도 대화상자는 닫히지 않았다. 취소하고 종료했으며 HWP 원본 해시가 같았다.

모든 정규 편집기 프로세스와 검수 실행의 종료 코드는 `0`이었다. `stored.hwpx` 원본 SHA-256은 `1623e79a430d2e75b38a9b1e177674fbd6782941df59df50daae9687043f4b98`, `stored.hwp`는 `6c2b9e6d94ba886fa33363967dae24e50feedf85c59f826d3d088656376a353e`다. 승인 HWPX 사본은 `7db94bab565c1d70cd125ed63cc9c718cf67605fc6b1ecd766068236fbdf8cc7`, Undo 사본은 `045b036ef287c2f88e65c470c90ac6de51c19da6f346ade52bd40c566a7d3126`이다.

```powershell
$run = 'build/task17/5fc25ea0'
$i = Get-Content "$run/installed.json" -Raw | ConvertFrom-Json
& ./scripts/Verify-NativeInstalledStoredSum.ps1 -SourceRoot "$run/source" `
  -InstallDirectory $i.install -EditorSha256 $i.sha256.'jueony-editor-native.exe' `
  -DocumentCliSha256 $i.sha256.'jueony-doc.exe' -ScratchDirectory $scratch
```

검수 로그 `build/task17/5fc25ea0/n009-hwp-seed.log` SHA-256은 `5400d6e51645a3dec11cc045e5e7459b53e50315cadc754442b963b23f082f44`이다. G091, 새 설치·Rust 빌드, 운영 계정, 사용자 문서·실제 입력은 `NOT_RUN`이다.
