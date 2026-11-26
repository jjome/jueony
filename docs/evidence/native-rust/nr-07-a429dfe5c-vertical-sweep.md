# NR-07 a429dfe5c 이모지 세로 배치 탐색

제품 검토 기준 a429dfe5c1988401c58519ec8e23ee7eb271ac9c. 이전 256패치 엔진과 잠긴 usvg/ttf-parser 아카이브를 재사용했다. 이전과 같은 rustc 옵션으로 소형 proof만 단일 링크했다. 입력은 win32-input-field.hwp 및 .hwpx다. 제품 코드와 PDF exporter 변경은 없다.

실제 선택한 Segoe UI Emoji의 advance로 계산한 5pt 폭과 균일 축척을 고정했다. 축척 중심의 높이만 기존 기준선에서 위로 0%, 10%, 20%, 30%, 40%, 42%, 43%, 44%, 45%, 46%, 47%, 48%, 50% em 옮겼다. pypdf 6.21.4와 pdfplumber 0.11.9의 기본 추출을 사용했다. 두 형식 모두 A4와 뒤 글자 원점 99.76pt를 유지했다.

| 축척 중심 높이 | pypdf 연속 문자열 | pdfplumber 연속 문자열 |
| --- | --- | --- |
| 0–40% 중 검사점 | 통과 | 실패 |
| 42% | 실패 | 실패 |
| 43–50% 중 검사점 | 실패 | 통과 |

42%/43% Poppler 360dpi 크롭에서 이모지와 뒤 '기'가 분리되어 보였다. 검사점에 양쪽을 만족하는 값이 없었으므로 이 세로 배치 기법은 중단했다. 다른 이모지·위치·크기의 세 시료로 확대하지 않았다. 이 결과는 검사한 위치에 한정한다.

우선 검토할 구조적 포트는 PDF 텍스트 연산을 생성할 때 원래 논리 텍스트와 배치 변환을 함께 전달하는 계약이다. 잠긴 pdf-writer는 MarkContent::actual_text 및 StructElement::actual_text를 제공한다. 현재 고정 svg2pdf의 render/text.rs는 글리프별 BT/Tm/Tf/Tj/ET를 발행하고 ActualText를 전달하는 공개 경로는 확인되지 않았다. 공개 Print SVG 변환 옵션에도 이를 전달할 인자가 없다. PDF 쓰기 계층에서 marked content를 직접 발행하는 별도 포트 후보는 검토할 수 있으나 현재 Print SVG의 속성으로 옮길 수 있다는 증거나 두 추출기의 ActualText 동작 검증은 없다. 코어나 PDF 바이트는 변경하지 않았다.

재현은 nr-07-5fb5318aa-pdf-glyph-metrics-proof.md의 링크 조건에서 이 문서 옆 .rs를 사용한다. 입력 파일과 출력 접두사를 각 형식에 넘기고 .py에 출력 디렉터리를 넘긴다. 로그 build/nr25/pdf-a429dfe5c/refine.log, Poppler PNG hwp.42.png, hwp.43.png 및 HWPX 대응 파일.
