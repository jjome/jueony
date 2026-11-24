# G127 BGRX→RGB 제자리 축소 검수

기준은 `60d7b3b1501ed9813c17a8ad21fd960b8ef62575`다. 이전 종료 재검사와 73쪽 사본 해시를 [G127 종료·RGB 근거](nr-19-47baa048-g127-exit.md)에 보존했다. 변경은 PDF 사본의 RGB 버퍼 생성 경계 하나에 있다. WinRT 래스터, DPI, 배치·압축·저장 경계를 유지한다.

기존 검증은 너비와 높이가 양수이며 i32로 표현 가능하고, `width.checked_mul(4) == stride`, `stride.checked_mul(height) == buffer.len()`을 요구한다. 성공 뒤만 버퍼를 이동한다. i번째 픽셀의 B·G·R을 먼저 읽고 3i에 R·G·B를 쓴다. 다음에 읽을 4(i+1) 앞에서 쓰기가 끝난다. 픽셀 수가 길이/4 이하이므로 3과 4의 곱 및 채널 인덱스가 버퍼 범위를 벗어나지 않는다. 마지막에는 벡터 길이만 3배 픽셀 수로 줄인다.

공식 엔진 `14adbbf83c779371`의 255개 패치 지문을 대조하고, 새 링크 전에 시스템 가용 물리 메모리가 2GiB 이상인지 확인했다. Rust 1.93.1과 llvm-mingw 20261117에서 [기존 캐시용 계측 빌드](nr-19-g127-phase-build.ps1)를 실행했다. 이 기준에서는 `-CompactRgb` 없이 현재 후보 소스를 직접 링크한다. 전체 빌드 없이 같은 엔진 캐시의 라이브러리와 현재 PDF·래스터·배치 소스를 사용했다.

```powershell
if ((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory -lt 2097152) { throw 'Less than 2 GiB available' }
./docs/evidence/native-rust/nr-19-g127-phase-build.ps1 -CachedTarget $existingLockedDebugTarget -OriginalWorkspace $preparedWorkspace
& $probe compact_rgb --test-threads=1 --nocapture
$env:JUEONY_G127_OUTPUT = $newOwnedFivePageMatrixDirectory
& $probe --exact print_preview_pdf::imposed_pdf_preserves_order_stock_and_blank_slots --ignored --test-threads=1 --nocapture
```

실행 전에 프로세스의 TEMP·TMP·LOCALAPPDATA·APPDATA·USERPROFILE을 별도 합성 폴더로 지정한다. 행렬에는 기존 G127의 5쪽 합성 HWP/HWPX와 대응 원본 쪽 PDF만 복사한다.

`compact_rgb` 표적 2개가 종료 코드 0이었다. 다중 행·한 픽셀에서 채널과 순서, 짧은 버퍼·틀린 stride·0 및 i32 범위를 벗어난 치수의 거절을 확인했다. 2쪽·4쪽 모드 모두 0쪽, 잘못된 PDF, 실제 쪽 수보다 큰 범위에서 새 대상을 생성하지 않았다. 유효한 1쪽은 저장했고 이후 잘못된 범위 및 유효한 쪽으로 동일 대상에 다시 저장해도 기존 바이트와 입력이 유지됐다. 시험 바이너리 SHA-256은 `873634e45700257fd7f2fc1f37153bf6301daeb6c9e15a09495fc3b795f4fc70`이다. 릴리스 반복 성능은 이 검증 범위 밖이다.

같은 바이너리의 5쪽 HWP·HWPX × A4/Letter 세로·가로 × 2쪽/4쪽 행렬 16개가 통과했다. 사본을 재열어 3장/2장, 순서와 빈 마지막 슬롯, 원본 및 기존 대상 바이트를 확인했다. 장문 바이트 동등성은 앞선 73쪽 제자리 축소 실험의 근거이며 이번에 다시 측정하지 않았다. 제품 전체 빌드나 설치 검수도 수행하지 않았다.

로컬 로그는 `build/rhwp-wrap/g127-phases`에 있다. `safety.log`의 SHA-256은 `c7c282ef155cb8a8ec8f8a12c22647f4143b4f88cd7ab22d0978cc07b366d9d4`, `safety-matrix.log`는 `a9f2d48eb70208563f87e2cff5c455bbace9eb6b8f4b801d3871382947fbd63f`이다.
