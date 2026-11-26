# NR-19 G129 PDF 흐름과 DOCX 중첩 목록 대조

소스 기준 66b8af9b9201f8765ac59a1ceddaa1ee705c5771. 기존 정식 257패치 7942101f의 jueony-doc.exe SHA-256 cfa1ccb51f6a81f55718e5932b6f1c821ab5dd8b78f1bc2e4eac1b16aa7438aa를 확인했다. PDF 변환, Poppler 어댑터 및 페이지 나눔 래퍼는 두 기준 사이 차이가 없었다.

작업트리 build/g129-page-flow의 tall-source.pdf는 80개 순서 표식이 있는 키 큰 첫 원본 쪽과 Second source page가 있는 둘째 쪽을 가진다. 로컬 pdftotext로 review-pdf 및 승인 import-pdf --accept-text-loss, inspect를 실행했다. HWPX가 세 쪽으로 흐르면서 81개 표식이 그대로 순서대로 저장됐다. section0.xml에서 둘째 원본 메시지가 별도 pageBreak=1을 유지했고 첫 원본의 표식에는 명시 나눔이 없었다. PDF 원본 SHA-256 aede1ffa25f9d8cbfaeb83b37ae6e898f6332c7be4136f6efa9ce44f2bc0512a 유지. pdf-flow.log SHA-256 d4179440b636c713db86421415832885c61165c7ae9dd4cefd6771c2cc818c91. 이 평문 사례에서 순서·경계 결함은 재현되지 않았다.

같은 폴더의 nested-level.docx는 한 번호 ID의 실제 레벨 0·1을 정의한 정상 다중 수준 대조다. 이전 혼합 깊이 시료에는 레벨 1이 정의되지 않았다. review-docx에서 명시 번호 문단 2개, 보존 번호 null, 두 번호의 누락 고지를 확인했다. 잘못된 승인 해시는 대상 미생성, 정상 승인 import-docx --accept-text-loss 및 inspect 후 HWPX에서 번호 없는 Item Alpha → Item Beta를 확인했다. 원본 SHA-256 992c99df481dd5fc735a9018186f27ad8d3261136bec8c23ba374ed6496aa19e 유지. nested.log SHA-256 929e278098a643b8f546c3e61e512dedef848ed643e24667a0e447705be5334f.

같은 정상 중첩 목록 대조를 기존 Rust 회귀에 추가했다. 이번 실검수에는 기존 CLI를 사용했다. 새 Rust 시험 링크, GUI·설치 및 실제 문서는 사용하지 않았다. 제품 변환 로직은 유지했다.
