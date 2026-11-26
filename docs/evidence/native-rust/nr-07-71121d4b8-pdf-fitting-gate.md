# NR-07 71121d4b8 PDF fitting 제품 적용 판정

제품 소스 검토 기준 71121d4b8c76a6b3aebcc874508850bbc69d34a7. 동적 측정 및 Poppler 360dpi 출력은 기존 2d33cc40da36477e 256패치 엔진의 5fb5318aa 독립 proof를 재사용했다. 이번에는 같은 양형식 산출물을 별도 pypdf 6.21.4 및 pdfplumber로 대조했다.

~~~powershell
& $bundledPython docs/evidence/native-rust/nr-07-71121d4b8-compare-extraction.py build/nr25/pdf-5fb5318aa
~~~

두 형식 모두 A4이고 다음 '기'의 x 원점 99.76pt가 유지됐다. 원래 기준선을 고정한 균일 축척에서 pypdf는 연속 문자열을 유지했지만 pdfplumber는 이모지를 별도 줄로 분리했다. 블록 가운데 균일 축척에서는 pdfplumber가 연속 문자열을 유지했지만 pypdf가 '가', '😀', '기존나다'로 줄을 분리했다. 기존 가로 압축 proof는 두 추출기에서 연속 문자열을 유지했으나 균일 비율을 지키지 않는다. 실제 PDF 뷰어의 검색은 측정하지 않았다.

제품 포트도 이 단계에서 닫혀 있다. 공개 svgs_to_pdf_with_links_and_to_chunk의 callback은 폴백 선택과 파싱 후의 &usvg::Tree를 받는다. 글리프 좌표와 폰트는 읽을 수 있지만 Tree::root, Group::children, Text::layouted는 공유 참조를 반환하며 glyph 변환 필드는 비공개다. 공개 svg2pdf_to_chunk도 읽기 전용 Tree를 사용한다. 앞선 독립 proof는 이 경계 때문에 측정 후 조정 SVG를 다시 변환한다. 현재 공개 포트로 이 단계를 제품에 연결하면 반복 파싱·렌더를 피하라는 조건을 충족할 수 없다.

제품 및 PDF 경로를 변경하지 않았다. 이번 증거는 이전 proof의 A4·원래 원점과 추출기 회귀에 한정한다. Letter·다른 원점·정확 기준의 wrapper→CLI와 미리보기, 수정된 복합 페이지는 미실행이다. 이전 proof의 무수정 표·이미지·수식·두 쪽·링크 대조만 보존된다. 로그 build/nr25/pdf-71121d4b8/extraction.log.
