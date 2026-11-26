# NR-07 비표시 텍스트와 벡터 윤곽 분리 실험

2026-11-26 KST. 제품 기준 `8390895be8a2cb1ae6f4980a1035227191140029`의 합성 PDF에서 `b835a7231` 실험의 폐기 대조 사본과 `3 Tr` 비표시 사본을 재사용했다. 원래 텍스트 원점과 텍스트 객체를 유지했다.

번들 Python에 fontTools가 없었다. 로컬 Poppler 런타임의 FreeType·Cairo에서 PDF에 내장된 Segoe UI Emoji 부분집합을 열었다. /CIDToGIDMap /Identity와 /ToUnicode의 <0001> → <D83DDE00>을 확인하고, 정확히 GID 1의 윤곽을 추출했다. Cairo 좌표의 윤곽 상자는 (1.59375, −8.796875)–(12.140625, 1.75)였고 경로 명령 128개를 PDF 이동·선·3차 곡선·닫기와 채우기로 기록했다. 병합 후 PDF를 다시 열어 추가된 스트림이 경로 명령이며 기존 /S1 외의 XObject나 새 텍스트가 추가되지 않았음을 확인했다.

동일한 균일 축척 0.417186을 두 축에 적용했다. 할당 폭 94.76–99.76pt 안의 95.06–99.46pt에 맞추고, 원래 글리프 잉크의 세로 중심을 유지했다. 세 사본에서 pypdf 6.21.4와 pdfplumber 0.11.9는 모두 가😀기존나다를 한 줄로 읽었다. 코드포인트는 U+AC00 U+1F600 U+AE30 U+C874 U+B098 U+B2E4다. pdfplumber의 문자 객체·좌표도 같았다.

| Poppler DPI | 새 잉크 가로 픽셀 범위 | 원본과 비표시 사본의 ‘기’ 영역 차이 | 벡터와 비표시 사본의 ‘기’ 영역 차이 |
| --- | --- | --- | --- |
| 180 | [237, 249) | 338 | 0 |
| 360 | [475, 498) | 1,042 | 0 |
| 720 | [950, 995) | 3,710 | 0 |

비교 이미지는 위부터 원본, 비표시 사본, 벡터 사본이다. 720dpi 잘라낸 이미지에서 벡터 사본의 ‘기’ 왼쪽 획과 축소된 이모지 윤곽을 확인했다.

전용 작업트리의 `build/nr25/pdf-vector-8390895be`에 probe.py, probe.log, vector.pdf 및 compare-{180,360,720}.png가 있다. 저장소 루트에서 번들 Python으로 `python build/nr25/pdf-vector-8390895be/probe.py build/nr25/pdf-vector-8390895be build/nr25/pdf-invisible-8390895be`를 실행했다. 아래 지문은 이번 입력과 결과를 식별한다.

한 글리프·한 쪽의 단색 TrueType 윤곽에 한정된다. 색 레이어, 다중 클러스터, 다른 글꼴·문서, PDF 뷰어 검색, 제품 파이프라인 연결은 미검증이다. 제품·엔진 변경, 컴파일과 다운로드 없이 수행했다.
- control.pdf SHA-256 ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef
- hidden.pdf SHA-256 3c9e7a76d173df9cb7ae8c43e9247ca68e07c777ffa6180490e6334bf5ef2195
- vector.pdf SHA-256 bc103a58be7976cef9834ed054931d6a16a503c7cce5f52af4301f792a0f587e
- probe.py SHA-256 0a8728f810857744f740cab5f93b61e83bd4d674cea63d811b8bd69ab33a6afb
- probe.log SHA-256 9fb659770d1dea416067f3d787f18e1525adb15cc3af44569ee0cefd44811070
