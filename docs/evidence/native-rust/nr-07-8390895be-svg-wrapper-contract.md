# NR-07 Print SVG와 검색 가능한 비표시 텍스트의 경계

전용 작업트리의 제품 기준 8390895be, 준비 엔진 2d33cc40da36477e, usvg 0.45.1, rhwp가 사용하는 vendored svg2pdf 0.13.0을 조사했다.

## 실행한 대조

기존 바이너리 build/nr25/pdf-a429dfe5c/refined.exe를 재사용했다. 같은 실행에서 정규 출력과 공개 SVG/링크 replay 결과가 바이트 단위로 일치해야 통과한다. nr17-merged-numbering.hwpx --link에서 A4 한 쪽과 합성 URI 주석 1건을 확인했다. nr17-page-split-table.hwpx --control에서 [1, 0] 순서 두 쪽을 확인했다. 두 번째 fixture에 --link를 겸하는 시도는 시험 도구가 복합 필드 문단에 링크를 새로 삽입하는 시점에 거절됐다. 두 대조는 SVG를 수정하지 않은 경로를 검증한다. 출력과 로그는 build/nr25/pdf-svg-contract-8390895be에 있다.

기존 실행 파일들은 합성 문서 또는 고정된 프로브 인수를 받아 내부 SVG를 변환한다. 임의의 수정된 Print SVG를 잠긴 변환기에 전달하는 실행 진입점은 이 작업트리의 기존 바이너리에서 찾지 못했다. 따라서 벡터와 비표시 SVG를 동시에 적용한 산출물은 이번에 실행하지 않았다.

## 소스로 확인한 전송 계약

- render_pages_pdf_native_with_profile_and_options는 선택 순서대로 build_page_layer_tree_with_profile → 비공개 render_layer_tree_svg → hyperlinks_in_layer_tree와 pdf_link → 공개 svgs_to_pdf_with_links를 호출한다. 공개 render_page_svg_layer_with_profile_native는 같은 비공개 serializer를 쓰며 내부에서 트리를 만든다. 공개 표면으로 SVG와 링크 목록을 따로 구하면 페이지 트리 구축이 반복된다. 트리와 정확한 공용 직렬화 결과를 한 번에 반환하는 공개 포트는 확인되지 않았다.
- svgs_to_pdf_with_links는 페이지 수와 링크 목록 길이를 검증한다. 페이지별 SubsetError로 페이지를 건너뛸 때 남은 페이지는 원래 입력 인덱스의 링크를 사용한다. 링크 배열의 좌표·순서를 유지하고 같은 PdfExportOptions를 전달해야 한다.
- SVG visibility=hidden은 usvg에서 span.visible을 false로 만들고 svg2pdf render/text.rs가 span을 건너뛴다. SVG fill-opacity=0은 usvg parser/style.rs에서 fill을 유지하고 svg2pdf render/path.rs의 단색 fill 경로가 알파 0 그래픽 상태로 기존 글리프 그리기를 실행한다. 그룹 opacity=0도 변환기에서 그룹 알파 경로가 있으나 격리 Form이 추가될 수 있다. 검색과 좌표 유지라는 목적에는 별도 그룹이 없는 방식부터 검수하는 편이 적절하다.
- 더 직접적인 첫 후보는 stroke 없는 단일 text에 명시적인 fill=none과 stroke=none을 적용하는 것이다. usvg가 해당 조판 span을 보존하면 vendored svg2pdf render/text.rs는 (None, None)에서 명시적으로 PDF Invisible 모드로 기존 글리프를 기록한다. 같은 파일의 fill_fonts는 배치된 glyph에서 서브셋을 구성한다. embed_text=true가 필요하다. 이 분기와 b835a7231의 PDF 레벨 결과는 일치하지만 수정한 SVG를 이 분기로 실제 통과시킨 증거는 아직 없다.

## 가장 작은 후속 회귀

기존 roxmltree 0.21.1로 자체 생성 SVG를 구조적으로 확인하고 고유 ID로 정확한 단일 text와 소유권·다음 글자의 할당 경계를 증명할 수 있는 경우만 검토한다. 실제 조판의 Text::layouted, PositionedGlyph::outline_transform 및 Tree::fontdb와 fontdb::Database::with_face_data, 이미 잠긴 ttf-parser 0.25의 Face::outline_glyph로 실제 GID의 단색 윤곽을 얻을 수 있다. 동일 변환기가 해결한 glyph를 관찰하는 svgs_to_pdf_with_links_and_to_chunk는 pub이지만 doc(hidden)이고 &usvg::Tree만 전달한다. create_fontdb, PDF 전용 fallback/image resolver 및 합성 굵게·기울임을 포함한 정확한 가변 전처리 지점은 공개 계약으로 주어지지 않는다. wrapper가 최종 폰트 해석을 동일하게 유지하면서 한 번의 파싱에서 수정하는 얇은 경로는 입증되지 않았다. 별도 SVG 파싱의 글꼴 해석이 실제 변환기와 일치하는지 보장해야 하며, 불일치·복합 글리프에서는 원경로를 유지해야 한다.

다음 검수는 투명 fill과 명시적인 무채움/무획 두 후보를 각각 양형식 합성 출력에서 고정 변환기에 직접 전달한다. 텍스트·좌표와 Poppler 180/360/720 DPI의 다음 글자 영역을 비교하고, 역순·부분·중복 쪽 선택과 합성 URI의 주석 귀속을 같은 실행에서 확인한다. 일반 문서, 텍스트 비임베드, 표·이미지·수식, PDF 글꼴 옵션과 페이지 실패의 원래 계약도 확인한다. 이번에는 제품·엔진·락 파일 변경이나 컴파일·다운로드를 수행하지 않았다.
