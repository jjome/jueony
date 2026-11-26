# NR-07/19 PDF 이모지 출력 경계 재확인

소스 `9742ce727d5e4d9b1bddaf76f2a86d8f37e3b523`, 준비 엔진 `2d33cc40da36477e` 256패치. 실행에는 작업트리에 설치해 둔 `c7659301`의 기존 `jueony-doc.exe`를 사용했다. 최신 앱을 링크하지 않았다.

`jueony-doc export-pdf`로 고정 합성 `apps/editor-native/tests/fixtures/win32-input-field.{hwp,hwpx}`를 각각 새 PDF에 내보냈다. 두 원본 해시는 전후 일치했다. 두 PDF는 기록된 겹침 표본과 동일한 SHA-256 `ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef`였다. 로컬 `pdftotext -bbox -enc UTF-8`는 `가😀`의 오른쪽 경계 108.490466 pt와 `기존나다`의 시작 99.760005 pt를 보고했다. 두 단어를 합친 코드포인트는 `가😀기존나다`다. 8.730461 pt는 추출 상자의 겹침이다. 360 DPI 렌더에서도 '기'의 왼쪽 획 가림을 확인했다.

## 조정 후보의 경계

1. 래퍼 `engine/rhwp-wrap/src/rhwp.rs::render_pdf_pages`에는 쪽 순서와 완성 PDF만 전달된다. 쪽 트리 개수 검증을 통과한 뒤에는 배정된 클러스터 폭과 실제 폴백 폰트의 조판 결과가 구조화된 값으로 남지 않는다.
2. 고정 엔진의 `render_pages_pdf_native_with_profile_and_options`는 Print 레이어를 SVG와 쪽별 링크로 변환한다. `svg_cluster_text_length_attrs` → `svg_text_length_attrs`에서 다음 원점을 유지하는 `textLength`를 제한된 문자에만 발급한다. 표본 U+1F600은 해당하지 않는다. 이 단계의 다음 한글 원점은 이미 정해져 있다.
3. `svgs_to_pdf_with_links` 이후 잠긴 `svg2pdf`의 `render/text.rs::render`에는 조판된 glyph ID, PDF CID, 원점과 글꼴별 변환이 함께 있다. 이 지점에서 그리는 행렬과 추출 위치에 사용하는 행렬이 같다. SVG 행렬만 바꾼 기존 실험은 두 추출기의 한 줄 보존을 동시에 만족하지 못했다. 완성 PDF의 비표시 원문과 별도 단색 윤곽 실험은 한 표본에서 성립했으나, 변환 입력의 실제 폴백 face는 해당 glyph ID를 색 글리프로 보고했다. 입력 face의 색 표현을 내장 단색 서브셋 윤곽으로 대체하면 글리프 보존을 확인할 수 없다.

따라서 이번 범위에는 제품 변경을 넣지 않았다. 래퍼에 연결할 후보에는 같은 폴백 글리프의 가시 표현과 원래 CID·ToUnicode·좌표를 따로 유지할 수 있는 출력 계약이 필요하다. 현 공개 SVG/링크 재생은 그 계약을 제공하지 않는다. 제품화 전에 두 형식에서 색 글리프 보존, 실제 '기' 획, 두 추출기의 논리 줄과 텍스트를 함께 통과해야 한다.

원시 파일은 작업트리 `build/g124/nr07-emoji-boundary`에 있다. 재현에는 기존 CLI의 `export-pdf <fixture> <new.pdf>`, `pdftotext -bbox -enc UTF-8 <new.pdf> <bbox.xml>`, `pdftoppm -r 360 -x 410 -y 365 -W 300 -H 350 -singlefile -png <new.pdf> <prefix>`를 사용한다. 양형식 PNG SHA-256 `4fece69403ac3b850181c965088ebe19816a643e8069f92a18f7f5964d919098`, `measure.log` SHA-256 `aacc8d204112585a1f78e817f67eb6c1daebef537e07b758bd158ba268f5e421`. 고정 엔진·잠금 파일·기관 자산은 유지했다. 새 렌더러, GUI, 프린터, 외부 의존성 설치와 재배포는 미실행이다.

## 8b7a9784 배포 CLI 재실행

위 픽셀·좌표 실측은 `c7659301`, 변환 경계 소스 감사는 `9742ce727` 기준이다. 별도로 원본 저장소의 `build/nr25/release-8b7a9784/kit/package/jueony-doc.exe`를 읽기 전용으로 실행했다. 패키지 매니페스트 SHA-256 `16a2d5123e978f696d6ae81d4310dcec6eeb4a60df18aa3a7d4aa28e82b7cbc4`와 매니페스트 기재 CLI SHA-256 `dd3d4f4741d3ec1cb1097f3ffb9a3810bb0d30638651e702dd9312e9ed70fe2b`를 대조했다.

합성 HWP와 HWPX를 각각 새 경로에 내보냈다. 둘 다 이전 PDF의 SHA-256 `ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef`와 일치했다. 같은 로컬 `pdftotext -enc UTF-8`를 이전·신규 PDF에 적용해 네 추출 결과의 바이트 일치와 `가😀기존나다`를 확인했다. 추출 텍스트 SHA-256 `5237a2f407793a0db781f378a6e379fa2b1c943f63d51ef808e6a885007fe5ab`. 양쪽 원본 해시는 전후 동일했다. 이번 시험은 해시·텍스트 대조에 한정했다.

원시 출력과 `verify.log`는 작업트리 `build/g124/nr07-emoji-boundary/release-8b7a9784`에 있다. 로그 SHA-256 `5cb7479591c129aeadea4781facf0561479506710e7b635e0af9a03f7f64b376`. 새 링크·제품 수정·재배포는 수행하지 않았다.
