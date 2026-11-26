# NR-26 b9bb83ed7 Windows 통합 후속 검수

제품 b9bb83ed7eac471564885fb7fdc55b8c70fc2029, 트리 25f49a76fa5e4a5a0d30993023c1870fad1e682c, 소스 아카이브 SHA-256 d1a0a849e853410ba23f8523424f0f2872afa74daf064e005089d591e6eba69b. Windows GNU Rust/Cargo 1.93.1, 준비 엔진 2d33cc40da36477e(256패치, 매니페스트 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539)와 잠긴 오프라인 캐시를 사용했다. 기본 Cargo 명령은 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu다.

| 타입 구성 | 종료 | 로그 SHA-256 |
| --- | ---: | --- |
| 기본 --all-targets | 0 | 159a9afce64aec8ba645d88c6af3f9960f6002c4aeaf5255ba5ff493a5890856 |
| --test native_r10_context_boundary | 0 | 80d8287d57ec6be86e4b7279055811b6172b76d8514f5d8010a4971e5d2fbe6a |
| --all-targets + native-isolated-desktop-tests,model-loopback-tests | 0 | 3adbd9adcd3430b0b8d7ed2fc51299f5bc86beb02cdd6d10cb9a4eb8c114a4a0 |

메뉴 ID 287개가 고유하며 1845 저장 SUM의 등록과 디스패치를 확인했다. 정적 메뉴 로그 SHA-256 3ad48d349aa4313463060ef5530b1294da0a34371af39bcd000c297d69f76f07.

| 실행 하니스 | 통과/실패/무시 | 로그 SHA-256 |
| --- | --- | --- |
| R10 | NOT_RUN | — |
| 로컬 행·열 매크로 | NOT_RUN | — |

| 격리 표적 | 종료 | stdout SHA-256 |
| --- | --- | --- |
| 1845 HWPX 저장 SUM 갱신 | 0 | 08542ab59a3a3839cd23734f8983a342c513160835efb78f50442c59c194f60a |
| N006 중첩 상단 캡션 끝 글자·위치 승인 | 0 | d5224f656f9b795e6a90e2707b381180971e71154f41682327e627c7cb9d4fc4 |
| G088 AI 구역 재매핑 | 0 | de4b698c3e65f87f59efb72121ec4aa229a50d4e838939e3e2317674deee3bb7 |
| N019 G122 정확 계산 경로 | 0 | 326b80a4672209a2c6c5945794b40f8497f8708dbcd101f5514d1df0cab352ad |
| N020 소유 스타일 모달·키·낡은 범위 | 0 | 651b034de8095d047e49873b31ec1d474dfede35703febf0d07d738fe86710a6 |
| N017 새 문서 기본 설정과 열린 문서 보호 | 0 | b603cfc2d9865d89826ee225428219b2880690203dee11b794a345db400524eb |
| N017 보기 기본값과 재시작 | 0 | 15d1de0c509f91ec2cd21b23e0b63f19d2cc84918fa4b4ac561ea3aa2be1d79a |
| N017 글꼴 선택·저장 재열기 | 0 | a08ca262a886492fda4732f412591610705052c6b298aff2df9f3c7243a44f6c |
| N032 발행된 초안 저장 충돌 | 0 | 52b4aeb5d2c431d605ad9c45a1e5046f9669663c53bfaaffc59b0fa284698199 |
| N032 읽기와 재계획 회귀 | 0 | 61c2273ebd75739bfcaea2a6957dbe824de041e3bdd6cf49dcb2d008bf4a4732 |
| G086 후보 호출·최종 승인 상한 | 0 | dae5ac9889257eb3c390afc0f333c6dcce9b2fb6537a690319d7174a8483ee4c |
| Win32 메뉴 ID 디코딩 | 0 | c25f674560d1de0c2a8fae4114280ecfc66bc92fa3dbaba7f5b9352f9b0fb548 |

이 기준에서 실제 실행한 고유 시험은 12 통과, 0 실패, 0 무시다. 재실행용 시험 자식은 중복 집계하지 않았다.

실행 파일 SHA-256은 isolated-app-tests.exe 1e92c712d6f637b208dd0a86b66f5a9ffa0f42495b924e7489ee013c145425d7이다.

컴파일 시작 전 GlobalMemoryStatusEx와 호스트의 경쟁 컴파일 프로세스를 확인했다. 메타데이터 3 GiB, 시험 EXE 링크 3.8 GiB 기준을 충족해 시작한 단계는 check-r10 3.804 GiB, check 4.205 GiB, check-isolated 3.966 GiB, wrapper 4.58 GiB, isolated-app 4.542 GiB이다. 전체 측정은 compile-gate.jsonl에 있다.

앞선 da457c194의 실행 수치는 합산하지 않았다. 이 기준의 rhwp 래퍼 소스가 달라 같은 고정 엔진 rlib에 현재 래퍼를 새로 컴파일했다. 격리 앱의 단일 링크 단계는 가용 4.542 GiB 및 경쟁 링커 부재를 확인한 뒤 시작했다. G086은 같은 시험 EXE에 필터만 추가했다. R10 런타임과 운영 설치·실사용 프로필·계정·장치·한글 2024·PDF 픽셀은 미실행이다.

명령·지문·종료 코드는 build/task17/b9bb83ed7의 source.json, compile-gate.jsonl, check-*, r10-run-fresh 및 r10-run-fresh/approved-hwnd에 있다. run-type-gate.ps1과 run-isolated-gate.ps1로 재현한다.
