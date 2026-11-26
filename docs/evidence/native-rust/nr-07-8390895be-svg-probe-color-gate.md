# NR-07 Print SVG 변환 프로브의 글리프 제한

제품 기준 8390895be, 공식 256패치 엔진 2d33cc40da36477e. 기존 Windows GNU release 캐시의 rhwp·usvg·ttf-parser·roxmltree rlib로 폐기 디렉터리의 probe.rs만 rustc로 링크했다. Cargo 빌드는 실행하지 않았다. 첫 rustc 호출은 호스트 proc-macro 검색 경로 누락으로 링크 단계 전에 실패했다. 호스트 release/deps를 추가한 호출에서 실행 파일을 한 번 링크했다. link.log에 시작 조건과 진단이 있다.

- nr17-merged-numbering.hwpx의 합성 URI 주석 1개와 nr17-page-split-table.hwpx의 [1, 0] 쪽 선택을 별도로 실제 실행했다. 변경 없는 공개 SVG/링크 replay와 정규 PDF가 각각 바이트 일치했고, pypdf에서 URI와 두 쪽을 확인했다.
- win32-input-field.hwp의 원래 Print SVG를 실제 PDF 변환기의 읽기 전용 usvg 콜백에 전달했다. 단색 후보만 허용하려던 경계에서, 변환기가 선택한 face의 해당 GID를 ttf_parser::Face::is_color_glyph가 색 글리프로 판별했다. 그래서 동일 GID를 단색 윤곽으로 취급하는 실험을 중단했다. 1baf46f4e의 단색 윤곽은 완성 PDF에 내장된 부분집합에서 추출한 것이며, 이번 판정은 SVG 조판 단계의 원래 face에서 이루어졌다. 두 결과는 양립한다.
- 이번 프로브의 검증은 face 확인이 변경 SVG 생성보다 먼저 실행되는 구조였다. 따라서 fill=none 및 stroke=none의 PDF 3 Tr, 양쪽 추출기, 벡터 합성 뒤 Poppler 180/360/720 DPI는 이번 실행에서 관찰하지 못했다. 색 레이어를 무시하거나 폰트를 바꿔 결과를 맞추지 않았다.

전용 작업트리 build/nr25/pdf-svg-probe-8390895be에 probe.rs, check.py, link.log, run.log, controls.log 및 대조 PDF가 있다. 작업트리에서 probe.exe에 fixture, 출력 접두사, emoji 모드와 U+1F600을 전달하면 색 글리프 제한이 재현된다. 대조는 위 두 fixture에 각각 link와 control 모드를 사용했다. 제품·엔진·잠금 파일·공용 main·원격은 변경하지 않았고 다운로드는 없었다.
