# NR-07 5fb5318aa 실제 PDF 폴백 글리프 측정

기준 5fb5318aaf1cbf894a8f4de7d91eff954bebd562. 기존 rhwp 2d33cc40da36477e 256패치 아카이브와 잠긴 usvg 0.45.1 및 ttf-parser를 재사용했다. 제품 경로 및 의존성은 변경하지 않았다. 가용 메모리 4,197,146,624바이트에서 독립 proof 한 건을 링크했다.

공개 테스트용 svgs_to_pdf_with_links_and_to_chunk 콜백은 실제 PDF 내보내기가 파싱한 usvg Tree를 준다. positioned_glyphs의 문자·font ID·glyph ID, Tree::fontdb의 원본 face/index, ttf-parser의 glyph_hor_advance 및 합성 변환의 sx로 배치 단위 폭을 계산했다. 고정 13.73pt 상수는 제거했다. SegoeUIEmoji에서 😀는 2317번, 🙂는 2386번으로 해석됐다. 두 글리프 모두 실제 advance는 2812 폰트 단위, SVG 18.307291, PDF 약 13.73047pt였다. 🙂는 표/번호 및 수식 대조군에서 측정했고 축척 수정은 😀만 적용했다.

HWP/HWPX의 단일 😀 노드는 Print SVG 원점 126.346667, 다음 '기' 133.013333을 재확인했다. 배정된 6.666667 SVG 단위를 실측 advance로 나눠 균일 축척하고 이전 proof의 블록 가운데를 적용했다. 두 형식 모두 A4 1쪽, pdfplumber 문자열 가😀기존나다, 이모지 원점 94.76pt와 뒤 글자의 원점 및 상자가 유지됐다. PDF 이모지 상자의 오른쪽이 108.49pt에서 다음 문자 원점 99.76pt까지 줄었다. Poppler 360dpi에서 원형 비율과 다음 '기'의 왼쪽 획을 확인했다. 이모지는 작아진다.

표/번호, 이미지, 수식, [1,0] 역순 표, 합성 링크 대조군에는 폭 조정을 적용하지 않았다. 각 대조군의 PDF는 엔진 기본 출력과 바이트 단위로 일치했다. pdfplumber에서 두 쪽 순서 및 합성 URI 주석을 재확인했다.

재현은 이전 nr-07-c27904770-emoji-uniform-proof.md와 같은 입력 및 모드를 사용한다. 같은 release/deps 캐시에서 rustc --target x86_64-pc-windows-gnu --edition=2024 및 호스트/대상 의존 경로와 rhwp, roxmltree에 더해 --extern usvg=libusvg-ba1c905f115bf6fa.rlib, --extern ttf_parser=libttf_parser-256c963a6264b121.rlib를 지정한다. 산출물·로그는 build/nr25/pdf-5fb5318aa의 run.log, coordinates.log, compare.py와 360dpi PNG다.

제품 적용에는 SVG 노드와 실제 글리프 사이의 일반적인 소유자 결합, 폴백이 바뀌는 변형에서의 재측정 및 검증된 폭 계약이 필요하다. 이번 proof는 정확한 단일 클러스터와 다음 글자가 있는 fixture에 한정했고, 실제 잉크의 베어링 전체를 보장하거나 여러 뷰어의 검색을 검증하지 않았다.
