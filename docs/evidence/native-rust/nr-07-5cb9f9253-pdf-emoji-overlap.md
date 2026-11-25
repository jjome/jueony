# NR-07 PDF 이모지와 다음 한글 겹침

소스 검토 기준 5cb9f9253a21c06a5f866181bbbdd7de92bee468. 실제 출력에는 기존 3316c2aa 정규 키트와 고정 rhwp 2d33cc40da36477e(256패치)를 사용했다. 다음 명령으로 합성 양형식의 PDF를 만들었다.

~~~powershell
foreach ($ext in 'hwp','hwpx') {
    & $oldKitDoc export-pdf "apps/editor-native/tests/fixtures/win32-input-field.$ext" "$scratch/$ext.pdf"
}
& pdftoppm -r 360 -x 410 -y 365 -W 300 -H 350 -singlefile -png "$scratch/hwp.pdf" "$scratch/overlap"
~~~

두 PDF 모두 SHA-256 ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef이며 기존 키트의 sample.pdf와 동일하다. pdfplumber는 양쪽에서 A4 595.28 × 841.86pt와 '가😀기존나다'를 추출했다. PDF 문자 시작 위치는 94.76pt에서 99.76pt로 5pt만 전진했다. Segoe UI Emoji 이모지의 문자 상자는 94.76–108.49pt이고, 뒤 Batang '기'는 99.76–109.76pt다. 추출 상자의 겹침은 8.73pt이고, 360dpi Poppler 이미지에서도 이모지가 '기'의 왼쪽 획을 가린다. 별도 기존 합성 표·번호 문서 nr17-merged-numbering.hwpx도 같은 CLI에서 A4 한 쪽과 한글/이모지 텍스트 추출을 확인했다. 이 검사는 수정 후 회귀를 의미하지 않는다.

기준 래퍼의 PDF 포트는 rhwp의 render_pages_pdf_native로 Print 레이어를 SVG로 그린 뒤 PDF로 변환한다. SVG는 배치 단계의 문자 위치를 각 클러스터 원점으로 사용하고, svg_text_length_attrs는 ASCII 영숫자·반각 CJK 인용부호·특정 좁은 한글에 폭 맞춤을 제공한다. 이번 이모지는 그 조건에 해당하지 않는다. 이후 PDF 폰트 선택에서 별도의 폴백 글리프가 그려져 다음 글자의 원점까지 침범한다. D2Coding 경고는 generic monospace 설정에서 나오며, 이번 두 실제 PDF 폰트는 Segoe UI Emoji와 Batang이다.

공개 PdfExportOptions는 폴백 패밀리·폰트 탐색 경로·수식과 임베딩을 조정한다. 선택된 이모지 글리프를 배정된 클러스터 폭 안에 맞추면서 원점과 검색 텍스트를 유지하는 배치 옵션은 없다. direct PDF 경로는 현재 래퍼가 활성화하지 않은 native-skia에 묶여 있다. 좁은 대체 폰트나 전역 글꼴 변경의 메트릭 보장이 없어 래퍼 변경을 제출하지 않았다. 다음 후보에 필요한 계약은 PDF 전용 클러스터 재생에서 폴백을 확정하고 실제 글리프 폭을 배정 폭과 대조해, 원점과 검색 텍스트를 보존하면서 맞추는 엔진 포트다.

산출물 build/nr25/pdf-5cb9f9253의 coordinates.log, overlap.png, numbering.log. 기준의 릴리스 재빌드, 글꼴 설치, 제품 코드 또는 사용자 설정 변경은 수행하지 않았다.
