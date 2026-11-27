# NR-26 N042 Body 클립 합성 실험

**HWP·HWPX 모두 probe 종료 101, 후보 PDF 검증 미도달.** 고정 소스 `2196af72e2bfca3d3d4e2927585d200ad9cd9bb9`를 기존 `aa5c7837` 공식 rhwp 257 `ccf528d99a449241` rlib와 명시 UCRT로 직접 한 번 링크했다. 링크 종료 0, Cargo 미실행.

두 형식 모두 이전 실험의 SVG 조상 검사를 넘어 동일한 `body-clip-3` 단일 직사각 클립을 확인했다. `original.svg`, `ancestors.xml`, `isolated.svg` 및 control PDF를 보존했다. 두 control PDF의 SHA-256은 기존 릴리스와 같은 `ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef`다.

최초 실패는 probe `nr-07-5fb5318aa-pdf-glyph-metrics-proof.rs:173`의 펼친 SVG 노드 수 단언이었다. 두 형식 모두 관측값 `[31, 12, 2, 0, 0]`, 기대값 `[15, 12, 2, 0, 0]`이었다. 저장된 HWP XML을 별도로 읽어 보니 전체 path 31개 중 16개가 `defs` 아래, 15개가 그 밖에 있었다. 원래 단언과 조건은 그대로 유지했다.

hidden·trial PDF는 생성되지 않았다. Python 의존성 확인은 성공했으나 pypdf/pdfplumber 좌표 검사와 Poppler 144·288dpi 가시 획 판정은 `NOT_REACHED`다. 이전 실패를 비롯한 보호 파일 106개의 전후 SHA-256이 일치했다. 독립 N042 실험이며 84차에 합산하지 않는다.

원시 경로 `build/nr26/n042-colored-slot-body-clip-257`. 결과 JSON SHA-256 `7bbe3cb16c9602afe02122be96e68691a484a070a143ce3462ac2c4bcb84b3a7`, HWP stderr `c8c97222be6fc6b8bccb21885e2048a922be390f16db8c233d13528273ea8960`, HWPX stderr `252555254218fd3e4c5376d711b752f9013d37a63c41ad17918cdf54242e2d69`.

작업 저장소 `build/nr26/preserved-n042-colored-slot-body-clip-257`에 SVG·조상 XML·대조 PDF·로그 31개를 지문 대조 후 보관했다. 후속은 실제로 그리는 경로와 `defs` 리소스 경로를 각각 검사하며 기존 클립·좌표·검색 텍스트·픽셀 조건을 유지한다.
