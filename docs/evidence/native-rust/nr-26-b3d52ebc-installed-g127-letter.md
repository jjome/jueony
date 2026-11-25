# NR-26 b3d52ebc 설치 G127 Letter 가로 입력

제품 `b3d52ebc01b7e73cd47c9a6aec125428bd99981a`의 기존 오프라인 폐기 설치에서 매니페스트와 실행 파일 세 개를 대조했다. 양형식은 독립 폐기 Known Folder에서 동일 제품으로 실행했다. [설치 지문](nr-26-b3d52ebc-installed-publication-diagnostics.md)

기존 G127 합성 5쪽 Letter 가로 문서를 사용했다. 설치 CLI에서 원본 쪽 치수는 1056 × 816 DIP였다. HWPX XML의 용지 크기는 61200 × 79200 HWPUNIT, 방향은 `NARROWLY`, 여백은 좌·우 8504, 위 5668, 아래 4252였다. HWP의 내부 여백 수치는 별도 파싱하지 않았다. 두 형식의 완성 PDF는 모드별 바이트가 일치했다.

실제 편집기 소유 범위 창에서 첫 진입을 취소했다. 다시 들어가 홀수 범위 `1,3,5`를 선택하고 역순을 적용했다. 편집기가 소유한 미리보기에서 2쪽 모드는 `문서 5, 3쪽`, 4쪽 모드는 `문서 5, 3, 1쪽`을 표시했다. 2쪽 모드의 PDF 저장 창을 취소했을 때 출력은 없었다. 이후 Windows 절대경로로 각 모드의 새 PDF를 저장했다.

| 모드 | 실제 PDF 장 및 치수 | Poppler로 확인한 표식과 빈 슬롯 | 양형식 공통 PDF SHA-256 |
| --- | --- | --- | --- |
| 2쪽 | 2장, 모두 595.276 × 841.89 pt | 첫 장 위→아래 PAGE 5, PAGE 3. 둘째 장 위 PAGE 1, 아래 빈 슬롯 | cbad546b92fae4305be715b7d9096a405934dbdd5a5f9e4e42d21bc214949a23 |
| 4쪽 | 1장, 595.276 × 841.89 pt | 좌상 PAGE 5, 우상 PAGE 3, 좌하 PAGE 1, 우하 빈 슬롯 | cec63312ef9c6a1e28d6ad87ae5d9a08ff1f8294e89f752d2add0949e9e09e59 |

정규 미리보기의 모아 보기 출력은 A4 세로 고정이다. 이번에 확인한 것은 Letter 가로 원본과 여백을 가진 입력의 슬롯 배치와 표식 보존이다. 설치 메뉴에서 Letter 가로 출력 용지나 출력 여백을 지정하는 경로는 확인되지 않았다. 원본 여백의 정밀 픽셀 일치, 물리 프린터와 스풀러는 미검증이다. 두 편집기는 정상 종료 코드 0이었고 원본·작업 입력 사본은 유지됐다. 원본 SHA-256 HWP `db61f6acdec93cc7f273d8559e8e0b07ff85a720bf8bd820da0afe14eb2776cb`, HWPX `4da41a55df3539c55b28d7b5969a894643360bc2927c56a311dfc0825fd2b4ba`.

로컬 `build/task17/b3d52ebc`의 `g127-letter.ps1 -Hwp` 및 `g127-letter.ps1`을 실행했다. 기존 하니스에서 예상 MediaBox가 선행 단언되던 부분을 폐기용 복사본에서 제거하고 출력 PDF를 별도 `pdfinfo -f 1 -l 2`와 `pdftoppm -r 84 -png`로 대조했다. 원시 로그 SHA-256 HWP `5dd482a0a799075b21c31d47b3a44c01d0b869080c268626c7a358c368a2bcb1`, HWPX `1487aaf56fb951b7e7008f8b2e63b37a68ac4c963968ecc1c4a08fdf7c27f4c6`. PDF와 슬롯 PNG는 형식별 `g127-letter-*` 하위 폴더에 있다.
