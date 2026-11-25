# NR-25 c13a65cc5 Windows 오프라인 키트

제품 c13a65cc5a08d46ed35f73114405cd134faf329b. 제품 입력을 기준 트리와 대조했다. Cargo.lock SHA-256 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 공식 rhwp 2d33cc40da36477e(256패치) 준비 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539. 기존 전용 target과 캐시를 재사용했다.

경쟁 작업 종료 후 build/nr25/release-c13a65cc5/build.ps1로 cargo build --release --locked --offline --jobs 1을 실행했다. GUI와 두 CLI를 동일 호출에서 링크했다. 정규 영수증 receipt.json, kit, wait.log 및 release.log는 같은 디렉터리에 있다. 이전 d42518f9 키트는 별도 경로에 보존했다.

설치 없이 새 키트의 전체 페이로드·고지 매니페스트 검증을 통과했다. 키트 문서 CLI는 HWP/HWPX 합성 파일을 각각 1쪽으로 읽었고, 업무 CLI는 합성 업무 2개의 가져오기와 재검사를 통과했다. 키트 CLI로 합성 HWP를 sample.pdf로 내보냈고 기존 pdfinfo가 A4 1쪽, PDF 1.7로 읽었다. pdfinfo SHA-256 6a1ddd2ea24df1ce9d487293d606fba557545592f05188c5a59926533ffac2c4. GUI는 정규 링크까지 검증했으며, 표 제목행·행 경계와 본문 승인 변경의 GUI 조작은 이번 검수에서 실행하지 않았다.

| 자산 | SHA-256 |
| --- | --- |
| jueony-doc.exe | aa4c865faa9b94c55d0fe1cbbd8e181f81d28237d58fc8c72788c53e1bc3f476 |
| jueony-editor-native.exe | 258f9fffa9453da629fb3fe397729d3f34f85541760ccb0543fc86120db986ac |
| jueony-workspace.exe | 7198ca4bd6b246b210e060d27523c189a7afc146b10952e30138b6711973c2e0 |
| NATIVE-GIX-NOTICES.md | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| package.json | 4dcc870a59c9162f2efddf6a139ff67ba3be47b7dc66be51be8d51a58c1aa0af |
| sample.pdf | ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef |

Finished `release` profile [optimized] target(s) in 5m 39s
