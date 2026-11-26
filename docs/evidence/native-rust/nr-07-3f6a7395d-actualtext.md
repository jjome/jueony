# NR-07 3f6a7395d ActualText 독립 검사

검토 기준 3f6a7395dbe2967ebf92dc6be8e30987edeaa9dc. 잠긴 pdf-writer 0.12.1 아카이브를 사용해 Windows GNU의 작은 독립 probe만 링크했다. 기존 PDF는 변경하지 않았다.

합성 A4 PDF 두 개 모두 Helvetica A, 작은 X, C를 서로 다른 세로 원점에 그린다. X에는 실제 글리프보다 좁은 클립을 사용한다. 같은 한 줄에서만 Span marked content의 PropertyList::actual_text로 논리 문자열 ABC를 추가했다. 두 PDF 모두 example.invalid URI 주석 한 개를 포함했다. 공개 pdf-writer는 실제로 BDC의 /ActualText 문자열을 기록했다.

pypdf 6.21.4는 대조군과 태그 PDF 모두 A, X, C를 별도 줄로 반환했다. pdfplumber 0.11.9는 두 파일 모두 AXC를 반환했다. 검색 후보 ABC의 정확한 출현 횟수는 두 추출기에서 모두 0이며, 추가 복제 문자열도 없었다. URI 주석을 양쪽에서 추출했다. Poppler pdftoppm 360dpi에서 잉크가 있는 크롭의 모든 픽셀이 일치했다. 이 Poppler 설치는 pdftotext가 없어 독립 Poppler 텍스트 추출은 미실행이다. 렌더러의 대체 표시 폰트 경고는 두 파일에서 동일했다.

Print SVG의 공개 svgs_to_pdf_with_links 콜백은 불변 usvg 트리를 전달한다. 잠긴 svg2pdf의 render/text.rs는 글리프별 텍스트 연산을 쓰며 SVG에서 논리 문자열을 marked content로 전달하는 공개 인자를 확인하지 못했다. 필요한 포트는 실제 원래 글줄의 논리 문자열·글리프 순서와 바뀐 배치를 함께 받는 텍스트 연산 생성 지점이다. 이번 단일 Span 실험은 두 대상 추출기에서 의미를 살리지 못해 이 태그 단독 경로는 중단한다. 전체 exporter나 제품 코드 및 코어는 변경하지 않았다.

같은 Windows GNU release/deps 캐시에서 rustc --target x86_64-pc-windows-gnu --edition=2024 -L dependency=<release/deps> --extern pdf_writer=<release/deps>/libpdf_writer-6f4c448c828c9ebf.rlib로 이 문서 옆 Rust proof를 링크한다. probe.exe에 폐기 경로를 넘기고 두 PDF를 pdftoppm -r 360 -x 340 -y 500 -W 240 -H 150 -singlefile -png로 같은 이름의 PNG로 만든다. 이 문서 옆 Python 검사에 산출물 경로를 넘긴다. 로그는 build/nr25/pdf-3f6a7395d/results.log다.
