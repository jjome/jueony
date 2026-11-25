# NR-25 d42518f9 Windows 오프라인 키트

제품 d42518f967fb16fc642a918545cb62228324d445. 빌드 전 고정 트리와 비교했다. Cargo.lock SHA-256 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 공식 rhwp 2d33cc40da36477e(256패치) 준비 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539. 동일한 공식 엔진·의존 캐시를 사용했고 변경된 래퍼와 앱은 현재 기준으로 컴파일했다.

경쟁 작업 종료 후 전용 target에서 build/nr25/release-d42518f9/build.ps1을 실행했다. cargo build --release --locked --offline --jobs 1로 같은 호출에서 GUI와 문서·업무 CLI를 빌드했다. 실행기, 신규 영수증 receipt.json, 키트, input-hashes.log, wait.log 및 release.log는 같은 디렉터리에 있다. 이전 60bbf990 키트와 로그는 별도 경로에 보존했다.

신규 오프라인 키트에 대해 신뢰 매니페스트와 전체 페이로드 검증을 통과했다. 설치 없이 키트에서 문서 CLI inspect가 합성 HWP·HWPX 각각 1쪽을 보고했다. 업무 CLI는 Test-NativeWorkspaceExport.ps1에서 합성 업무 2개를 폐기 경로에 가져오고 다시 검증했다. GUI 링크는 완료했다. GUI 기동 및 구역·스타일·표·OCR의 상호작용 검수는 이번 실행에 포함하지 않았다.

| 자산 | SHA-256 |
| --- | --- |
| jueony-doc.exe | 36816e6bf67729c2cb52e51d013745ce6132044d0aa3398f1589bf5f073a2b5a |
| jueony-editor-native.exe | 81a59b0f6a4a25f35c81e84aa33fdd417841ec14759f2385a7c93326813950f6 |
| jueony-workspace.exe | bab49cfab96c075512b38b2e8a678298bfa5286d131a4c2a65b4c70ceb6b0d99 |
| NATIVE-GIX-NOTICES.md | 9393cedae21e4848f37b80e6c12500e2844cf1ddc1ecb89f9886ffc8111b2c72 |
| package.json | 9596197bf182cfdb310a2744338d44c2673a85ec23789762c3dbd0a23a9760d4 |

빌드 종료 기록 Finished `release` profile [optimized] target(s) in 5m 38s
