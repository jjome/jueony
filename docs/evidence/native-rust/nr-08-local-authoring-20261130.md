# NR-08 HWP·HWPX 작성·재열기와 PDF 대조

2026-11-30 KST. Jueony `6fa718ca3`의 작성 예제로 새 A4 문서를 HWP·HWPX로 각각 작성하고 저장·재열기했다. 제목·본문 44문단, 쪽마다 반복되는 머리말, 2×2 표를 확인했다.

두 PDF는 각각 2쪽, 595.28 × 841.86 pt였고 SHA-256 `7eb2c82b5471c16f8862909ada488055bad1a497adfaa78d3d70bfd4ed3d8ae2`로 같았다. pypdf의 추출 텍스트와 Poppler 96 DPI 렌더 결과가 일치했다. 기존 pdftotext는 이 실행에서 비정상 종료했다. 렌더에서 본문·머리말·표 배치도 확인했다.

검증 작업트리 `build/nr26/nr08-authoring-6fa718ca`에 문서·PDF·비교 결과를 보존했다. 배치 영수증 SHA-256은 `b3bbf1ffc904c565bef3a4c2622055a48665149838495a154f27adfd63f8ad27`이다. 한글 2024 상호 편집과 솔루션 간 출력 대조는 남아 있다.
