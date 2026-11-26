# NR-26 46차 Windows 통합 검수

기준 `1b4e08376`에서 B128 `a943df04 6bf0f487 9fb63c476 497982eb9`, G113 시험 `d9bea67ae ea029cc92 390d9c9a`를 순서대로 충돌 없이 적용했다. 실행 소스 `b86f85d41ee7914f655fe675e22a1443473c4649`, 트리 `0acf9b07d13ee0f17b60296d0be3048870624fe4`, 아카이브 SHA-256 `561a387f7016986bf5c6d5b2623a32a968e049ddf192e88fa125d5a20c4126fe`. 공식 257 `ccf528d99a449241`, 준비 매니페스트 SHA-256 `51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390`. 메뉴 enum 296개 중복 0. B128은 별도 보호 열기 대화상자의 버튼 ID 122를 사용한다.

`build/nr26/batch46/run-core-approved.ps1 -IsolatedSlotConfirmed`에서 Windows GNU `--release --locked --offline --jobs 1` 일반·격리 타입, 격리 앱 단일 링크와 실행 모두 종료 0. 실제 등록명으로 각 폐기 프로필에서 한 건씩 **앱 10/10 통과**. B128 HWP/HWPX 실제 소유 모달에서 현재 암호, 새 암호 확인, 기존 암호 거절·새 암호만 재열기를 검증했다. 기존 보호 원본 저장·새 사본 HWP/HWPX 및 일반 저장 양형식, G038 평면 양형식과 G113 HWPX 메뉴도 통과했다.

`run-file.ps1`의 **기본 라이브러리 2/2**, **공식 래퍼 4/4** 통과. B128 파일 포트의 다른 파일·복구 보존과 교체·잠금·불확실 확인, 래퍼 양형식의 쪽/표 보존과 책갈피 거절을 각각 검증했다. G113 HWP DocInfo는 45차 시험 미정의 오류를 해소해 single-slot raw delta와 opaque·언어 순서 두 증명 모두 실제 통과했다. HWP 신규 글꼴 사용자 연결은 범위 밖이다.

45차 실패·별도 G018, 안정 G038 및 5da2d0b6 공식 ZIP 등을 포함한 3032개 경로·지문은 앱과 라이브러리 종료 뒤 각각 차이 0이었다. 시료 20개도 차이 0. 한글 2024, 실계정, 물리 장치와 운영 설치는 미실행이다.

| build/nr26/batch46 파일 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | deb4ad7173a090b992da02c88a655bc36f59087f6cbf80227d5c018b34d5c698 |
| optional-default-lib.exe | 905e6d7fab76c21b3a0f3dbd1ca36f125a0922ed3e5e6af5bd3e7023f66abba8 |
| optional-wrapper.exe | d3d5e96c13cdf3f03c38e7d040294a7de929bd73af923a5b2acd80205ebc659c |
| app-results.json (FQN·종료 코드·출력 지문) | b1a45ebce536c4caf51960cbf79aac8ffbac2ab44e1f81dbfd19899d0ae21cd4 |
| non-app-results.json (FQN·종료 코드·로그 지문) | 38d8e00e7ab6c0abbdacae162f2382f24aa56ad1b798d23d10ae7bb59f5838ec |
