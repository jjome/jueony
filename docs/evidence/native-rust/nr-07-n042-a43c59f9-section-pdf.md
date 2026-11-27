# NR-07 N042 공식 Windows ZIP의 구역 경계 PDF

공식 Windows ZIP `a43c59f9de66905978dd4c00499b63926e5df096`에서 CLI를 풀어 설치 없이 실행했다. ZIP SHA-256은 `f95a849e1e0729c5c7c768d05665042fcf5223b38ada51e8ed00e6ae4e9bae63`, CLI SHA-256은 `695655bc74a5f00662e1d9ff6ecef2cca296fde5bbfb60da629ceb9a64a250a6`이다. ZIP의 빌드 영수증은 공식 257패치 `ccf528d99a449241`과 소스 커밋을 확인해 준다.

[선행 시험](nr-07-cli-pdf-poppler.md)의 합성 HWP·HWPX를 그대로 복사했다. A4 세로 구역 뒤에 Letter 가로 구역이 오며 각 구역에 한글·영문 문단 두 개가 있다. 아래 원본 SHA-256이 복사 직후와 출력 후에 일치했다.

| 시료 | SHA-256 |
| --- | --- |
| `bilingual-mixed-pages.hwp` | `24fc4df9b047bbb28608b0042fddae2d20344b6c60d29e84eb66915680e3a731` |
| `bilingual-mixed-pages.hwpx` | `f41a0ec75a6593ca5ac4357add778b351c938aef35b30f4fa7cbee914b687ed2` |

| 쪽 | MediaBox·CropBox 크기 (pt) | Poppler 추출 순서 |
| --- | --- | --- |
| 1 | 595.28 × 841.86 | 첫째 쪽 한글 Alpha One → 첫째 본문 확인 Beta Two |
| 2 | 792.00 × 612.00 | 둘째 쪽 한글 Gamma Three → 둘째 본문 확인 Delta Four |

양쪽 회전은 0이었다. 둘째 쪽의 Poppler 줄 경계 `(xMin, yMin, xMax, yMax)`는 위쪽 원점 기준으로 각각 `(85.040, 99.116, 218.480, 109.116)`와 `(85.040, 115.116, 211.210, 125.116)`pt였다. 양형식 PDF, 좌표 HTML과 96 DPI PNG가 각각 일치했다. 두 쪽 PNG도 열어 문단이 읽히고 여백을 침범하지 않음을 확인했다. 공통 PDF SHA-256 `bc4818624c12f1a6bfdea877dae9a22b83d000fd0601fbb5c603ac02b5be97f0`는 선행 시험 결과와 같다. CLI의 D2Coding 대체 글꼴 경고는 두 형식에 동일하게 있었다.

재현은 기존 시료 각각에 `jueony-doc.exe export-pdf <원본> <새-PDF> 1-2`를 실행한 뒤 Poppler 26.07.0의 `pdfinfo -box -f 1 -l 2`, `pdftotext -layout -enc UTF-8`, `pdftotext -bbox-layout -enc UTF-8`, `pdftoppm -png -r 96`를 실행한다. 시료와 원시 출력은 전용 작업트리의 `build/n042-a43c59f9`에 있다.

이 결과는 고정 글꼴 환경에서 합성 일반 본문의 구역 경계와 Jueony CLI의 PDF 출력을 검증한다. 별도 한글 출력과의 위치 동등성, 새 쪽 나누기 편집, 물리 프린터는 이번에 시험하지 않았다. 새 Cargo·링크·설치 및 제품 변경은 없다.
