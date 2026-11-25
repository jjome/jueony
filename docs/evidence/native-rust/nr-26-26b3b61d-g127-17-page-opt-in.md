# NR-26 G127 HWPX 17쪽 모아찍기 PDF 검수

로컬 main 점검 기준 `903c32dc8c13a1859064cb22cfea4a75fc874138`, 실제 하니스 제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`. 작업 01의 `validation-26b3b61d/source.log`와 `test.log`에 기록된 기존 main 테스트 바이너리를 대조했다. 공유 캐시의 `package-27e4b1bc/target/x86_64-pc-windows-gnu/release/deps/jueony_editor_native-a818401e3ff8384b.exe` SHA-256은 `d240dbbb35abe4c02032686d3b26ad66962c273070f7e00b13eb149a87d0b76c`다.

새 폐기 스크래치의 TEMP·TMP·USERPROFILE·APPDATA·LOCALAPPDATA를 사용했다. 아래 두 실행 모두 지정된 기본 제외 테스트 한 건만 통과했고 종료 코드 0이었다.

```powershell
$env:JUEONY_G127_LONG_ROOT = $newScratch
$env:JUEONY_G127_LONG_PAGES = '17'
$env:JUEONY_G127_LONG_FORMAT = 'hwpx'
foreach ($mode in 'prepare','4') {
    $env:JUEONY_G127_LONG_MODE = $mode
    & $existingTestExe --exact print_preview::pdf_copy::imposed_pdf_long_document_probe --ignored --nocapture --test-threads=1
    if ($LASTEXITCODE) { throw "G127 probe failed in mode $mode" }
}
```

기존 로컬 Poppler `pdfinfo.exe`(SHA-256 `6a1ddd2ea24df1ce9d487293d606fba557545592f05188c5a59926533ffac2c4`)가 원본 PDF는 A4 17쪽, 4쪽 모아찍기 사본은 A4 5면으로 읽었다. 하니스가 기존 출력에 대한 쓰기를 `TargetExists`로 거절하고 출력 바이트 보존을 검사했다. 하니스와 별도로 원본 HWPX·PDF의 저장 전후 지문을 대조했다.

| 산출물 | SHA-256 |
| --- | --- |
| `17-pages-hwpx.hwpx` | `868f755d36e49bb5b396306892660686acd0e67444034fc3c16bf82e9b828ca0` |
| `17-pages-hwpx-source.pdf` | `cda57b38332fad5a71ba8fbb302bd9526418010bc6b9dd57606ac0be44f6f33a` |
| `17-pages-hwpx-4up.pdf` | `b0ca7288a8c8c847585d5ac25231b5c0c7599d070f8d7c47f41e10e40f8413ea` |
| `run.log` | `5b4d4ec42ca02fc35db9ff6103125b5bfb1ed6fc9d34ea3b50a9eb1036443836` |

산출물은 `build/task17/26b3b61d/g127-long-17-hwpx/` 아래에 있다. 준비 단계에서 D2Coding 대체 글꼴 누락 경고가 있었고 글리프 품질은 평가하지 않았다. 73쪽, 모드 2, 성능 비교, 실제 정규 GUI, 장치·스풀러·새 빌드는 미실행이다. 제품 코드와 공용 main·진행 문서·원격은 변경하지 않았다.
