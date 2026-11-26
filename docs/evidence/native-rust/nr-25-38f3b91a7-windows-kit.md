# NR-25 38f3b91a7 Windows 오프라인 키트

제품 38f3b91a765d4b737173472365bdfc110ea7bfc8. 앱·엔진·스크립트 및 고지 입력을 기준과 Git 정규화 비교했다. Cargo.lock SHA-256 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 공식 rhwp 2d33cc40da36477e 256패치 준비 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539.

경쟁 작업 종료와 가용 메모리 4,182,577,152바이트를 확인하고 기존 전용 Windows GNU target에서 cargo build --release --locked --offline --jobs 1로 GUI와 두 CLI를 같은 호출에서 링크했다. 실행기 build.ps1, receipt.json, input-hashes.log, wait.log, release.log 및 kit는 build/nr25/release-38f3b91a7 아래에 있다. 이전 키트는 별도 경로에 보존했다.

신뢰 매니페스트와 키트의 전체 파일 지문을 검증했다. 설치 없이 새 키트의 CLI에서 HWP/HWPX 합성 입력 각각 1쪽을 확인했고, 업무 CLI로 합성 업무 2개 가져오기와 재검사를 통과했다. PDF는 Poppler pdfinfo에서 A4 1쪽, PDF 1.7로 읽혔다. PDF는 이전 이모지 겹침 재현본과 바이트 단위 지문이 같아서 알려진 겹침은 미해결이다. GUI 실행이나 실제 설치, 사용자 파일·설정·파일 연결 변경은 수행하지 않았다.

| 자산 | SHA-256 |
| --- | --- |
| Cargo.lock | 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7 |
| engine-source.json | f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539 |
| jueony-doc.exe | db548ab3480fe9ff75d7ec2c47f9b10654d92d6a7e2afe40a0915ced1317acc7 |
| jueony-editor-native.exe | 5e716912dd43fcbb05ec743a2627df7d87492295cf83f8bf7b894d0d6ad3b6cd |
| jueony-workspace.exe | 6f2017465ca7d13b05fca061e8452678f58448ba1702599a22c23af53a89d913 |
| LICENSE.txt | 5f0a679bcc5425b68d3dc947a368a3b89011f9092c244e09f9b1b1876b6b4a57 |
| native-build.json | 9870368daa3ec302b8862006a5e715ec8eacca04b163931aeb127c3f2ebc4848 |
| NATIVE-GIX-NOTICES.md | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| package.json | 592debcf6edf1403e4bc5a1930457f36e2c3350ba0839eedef8aea9ed5286bb3 |
| rhwp-LICENSE.txt | d6ea0e91bf1e6136b606e288e7e22dc44e39b4f087d4bdcde2bd0d8aaf5314dd |
| rhwp-THIRD_PARTY_LICENSES.md | ad324d500b8165dc6b2b77ee0805f741891690cb510c2c9fb806e24f70addb6d |
| Rust-COPYRIGHT-library.html | d93d65853736bde4e8649691233a98848ba709673873aeb39487bc1ca6ee292a |
| svg2pdf-LICENSE-APACHE.txt | 20fe7b00e904ed690e3b9fd6073784d3fc428141dbd10b81c01fd143d0797f58 |
| svg2pdf-LICENSE-MIT.txt | 9eb6f69d48a1dd764e8a33f14a584f460d3cec653477c136a95dd6df9c249211 |
| svg2pdf-NOTICE.txt | f649c958e0c20a3edad9cd4719538dcb9afef8e06ce3d00267c30fb88ca08c8c |
| THIRD_PARTY_NOTICES.md | 81a801ec7b8a98eba43cdf355164cab9ee2b1f6b6396d34fa584ef7434f31b3a |
| sample.pdf | ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef |

Finished `release` profile [optimized] target(s) in 6m 18s
