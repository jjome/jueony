# NR-07 363c85f1d Print SVG 클러스터 폭 proof

기준 363c85f1d392788fd175009eda21963be67e94b0. 공식 256패치 준비 엔진 2d33cc40da36477e의 기존 Windows GNU 릴리스 아카이브(librhwp.rlib SHA-256 840bfaed9fb78a9336b0a43684fb80714ba87b5596a4633185f5d58d0edc73b4)를 재사용했다. 독립 proof만 Rust 1.93.1로 링크했다. 제품 빌드나 벤더 변경은 없다.

proof는 자체 생성 Print SVG를 XML로 읽고 하나뿐인 이모지 text 노드와 다음 동일 기준선의 '기'를 확인한다. 두 원점은 126.346667과 133.013333 SVG 단위다. 기존 폭 속성이 없는 해당 노드에만 textLength=6.666667과 lengthAdjust=spacingAndGlyphs를 삽입했다. 다른 SVG 내용과 쪽 순서를 유지하고, 같은 Print 레이어의 링크 목록을 svgs_to_pdf_with_links 양쪽 호출에 전달했다. 기존 SVG 폭 조정은 주로 ASCII 영숫자 등으로 제한되지만 usvg의 spacingAndGlyphs는 클러스터 가로 변환을 적용한다.

HWP/HWPX 각각에서 A4 1쪽과 '가😀기존나다' 추출을 보존했다. 이모지 오른쪽이 108.49pt에서 99.76pt로 이동했고, 원점 94.76pt와 다른 글자 상자는 유지됐다. Poppler 360dpi의 양형식에서 좁아진 이모지와 뒤 '기' 왼쪽 획을 확인했다. 폭은 13.73pt에서 5pt로 줄어 이모지의 비율이 눈에 띄게 변한다. 링크·이미지·수식이 들어 있는 복합 fixture 및 다중 쪽의 보존은 실행 검증하지 않았다. 이전/이후 변환이 같은 링크 자료를 사용한 것까지만 확인했다. 일반 제품에 적용하려면 좌표가 다음 글자에 의존하지 않는 클러스터 소유·배정 폭의 증거와 복합 회귀가 필요하다.

재현 입력은 apps/editor-native/tests/fixtures/win32-input-field.hwp 및 .hwpx. 이 문서 옆 proof를 rustc --target x86_64-pc-windows-gnu --edition=2024로 링크하고, 직전 릴리스 target의 release/deps(호스트 및 Windows GNU)와 기존 librhwp.rlib, libroxmltree-d415e71454f633f2.rlib를 지정한다. proof.exe에 입력 파일과 출력 파일명 접두사를 넘긴다. pdftoppm -r 360 -x 410 -y 365 -W 300 -H 350 -singlefile -png로 기준/수정 PDF를 비교한다. 산출물 build/nr25/pdf-363c85f1d, 좌표 로그 compare.log.
