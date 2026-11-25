# NR-25 3316c2aa Windows 오프라인 키트

제품 3316c2aa44e6a1a69fe43b9276b95281185b9062. 앱·엔진·스크립트 및 고지를 기준과 Git 정규화 비교해 차이가 없음을 확인했다. Cargo.lock SHA-256 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 공식 rhwp 2d33cc40da36477e 256패치 준비 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539.

경쟁 작업 종료와 가용 메모리 5,298,704,384바이트 확인 뒤 기존 전용 Windows GNU target에서 cargo build --release --locked --offline --jobs 1로 GUI와 두 CLI를 같은 호출에서 링크했다. build/nr25/release-3316c2aa 아래 build.ps1, receipt.json, wait.log, input-hashes.log, release.log와 kit를 남겼다. 기존 키트 경로는 그대로 보존했다.

새 키트의 신뢰 매니페스트 및 전체 페이로드 지문 검증을 통과했다. 설치 없이 키트의 jueony-doc inspect로 합성 HWP·HWPX를 읽고, Test-NativeWorkspaceExport.ps1로 합성 업무 2개의 가져오기·재검사를 통과했다. 합성 HWP에서 내보낸 sample.pdf를 기존 Poppler pdfinfo로 독립 검사해 A4 1쪽 PDF 1.7을 확인했다. 내보내기에 D2Coding 대체 글꼴 경고가 있었다. GUI는 정규 링크를 확인했다. 기존 사용자 프로필·설정·계정·설치·파일 연결은 변경하지 않았다.

## PDF 글리프 후속 검수

같은 키트로 `apps/editor-native/tests/fixtures/win32-input-field.hwp`와 `win32-input-field.hwpx`를 각각 `jueony-doc.exe export-pdf <입력> <출력>`으로 내보냈다. 두 PDF의 SHA-256은 아래 `sample.pdf`와 일치했다. pypdf와 pdfplumber에서 `가😀기존나다`를 읽었다. Poppler `pdftoppm -png -r 360 -f 1 -l 1 -singlefile`의 실제 화면에서는 이모지가 뒤따르는 `기`의 초성을 가렸다.

pdfplumber의 가로 좌표는 Segoe UI Emoji 이모지가 94.76–108.49 pt, 다음 Batang `기`가 99.76–109.76 pt였다. 기존 페이지 치수와 추출 텍스트는 일치했고 혼합 글리프의 시각 배치는 실패로 기록했다. 이 사례가 사용한 글꼴은 Batang과 Segoe UI Emoji다. 대체 글꼴 경고와 겹침의 원인 관계는 후속 진단 범위다.

| 자산 | SHA-256 |
| --- | --- |
| Cargo.lock | 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7 |
| engine-source.json | f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539 |
| jueony-doc.exe | ce91f91f08280118449c8df66ac333f34415674f620b0c3565cc9286077abdab |
| jueony-editor-native.exe | e02e26f01dbb5cab5f8fb35ad7c326b76cc34fde714a373c467da27b814f57b1 |
| jueony-workspace.exe | 62fa33e23c1097d2095ff2a4fc6953609fc0d2364a1a3f7e4df030ef9ec1f6c2 |
| LICENSE.txt | 5f0a679bcc5425b68d3dc947a368a3b89011f9092c244e09f9b1b1876b6b4a57 |
| native-build.json | aaddcc67ce2471400c59961a901fc6085667783634e669a2933c2d4457d0bb6e |
| NATIVE-GIX-NOTICES.md | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| package.json | d9bf73242dba5cbb93ae72d12ab3669f0df4642d08d2c2e6fb2896f5592c2dae |
| rhwp-LICENSE.txt | d6ea0e91bf1e6136b606e288e7e22dc44e39b4f087d4bdcde2bd0d8aaf5314dd |
| rhwp-THIRD_PARTY_LICENSES.md | ad324d500b8165dc6b2b77ee0805f741891690cb510c2c9fb806e24f70addb6d |
| Rust-COPYRIGHT-library.html | d93d65853736bde4e8649691233a98848ba709673873aeb39487bc1ca6ee292a |
| svg2pdf-LICENSE-APACHE.txt | 20fe7b00e904ed690e3b9fd6073784d3fc428141dbd10b81c01fd143d0797f58 |
| svg2pdf-LICENSE-MIT.txt | 9eb6f69d48a1dd764e8a33f14a584f460d3cec653477c136a95dd6df9c249211 |
| svg2pdf-NOTICE.txt | f649c958e0c20a3edad9cd4719538dcb9afef8e06ce3d00267c30fb88ca08c8c |
| THIRD_PARTY_NOTICES.md | 81a801ec7b8a98eba43cdf355164cab9ee2b1f6b6396d34fa584ef7434f31b3a |
| sample.pdf | ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef |

Finished `release` profile [optimized] target(s) in 5m 06s
