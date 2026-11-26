# NR-26 d4b415724 Windows 통합 검수

제품 d4b415724ad4933067b422c0815d7b2473e080df, 트리 e869060f286a9c0aaac78fc180adf939a43499e6, 소스 아카이브 SHA-256 5746c174a74ea3941b41ef11c0d8682bc52165ddd5eef34b71ce66d00d87e846. Windows GNU Rust/Cargo 1.93.1, 준비 엔진 2d33cc40da36477e(256패치, 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539), 잠긴 오프라인 캐시와 단일 링크 잡을 사용했다. 공통 명령은 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu다.

| 타입 구성 | 종료 | 로그 SHA-256 |
| --- | ---: | --- |
| 기본 --all-targets | 0 | 6a6afe04eb83729585f90e86564e09071c5ba45bec0e6c5051f940925454d4d3 |
| --all-targets + native-isolated-desktop-tests,model-loopback-tests | 0 | e3d406523fe4fe40f1d957d15d5705c1fd3cc6745b4cb565ef62ab5cf4bd8403 |
| --test native_r10_context_boundary | 0 | 362bfe48d9c7d7e641861407cec443f7b8741e35ca83bc0462ae961fc4968c80 |

메뉴 ID 265개가 고유했고 1821이 반복 제목 뒤 첫 본문 행 삽입 승인 명령에 연결됐다. 정적 메뉴 로그 SHA-256 ce99a246da18dc7ce7c2825efe6f86ed70c217f672c7d632bb75701074cf5cb7.

| 실행 하니스 | 통과 | 로그 SHA-256 |
| --- | ---: | --- |
| R10 | 71 | 7100ea385164139172e3c034d1aa0ec1469bf1b2ea9847509cd6a645f717607e |
| CLI 중첩 캡션·PDF 구조 포함 | 14 | 0e685a7cb1ed8cc56ad98500f54ec1f005cf0c052c0d7ab0507142b6d95df726 |
| 로컬 행·열 매크로 | 3 | 4a2d19f68eeeb66c9a1af3315c3c7231fc85744cfc5e2957c6a07061582ac4c9 |
| G114 표·사각형 래퍼 | 5 | 7d2ae0fa5c4aaa8178d640f711d8a7c45f5cceb2d6690b3c71b4b7c43c4140d7 |
| N004 탭·번호·누름틀 및 동길이 치환 래퍼 | 7 | 7ab70aeab2a728c75396465c22604e9cece9a643902708442fc52c4d2e4455a2 |

다음 격리 앱 11표적은 각각 폐기 프로필에서 1건 통과, 종료 0이다. 모의 모델은 127.0.0.1 합성 응답만 사용했다. 시험 전용 자식 재실행은 중복 집계하지 않았다.

| 격리 앱 표적 | stdout SHA-256 |
| --- | --- |
| N007 1821 HWPX 승인 | 9250c2e315126eb4403a7a90db93b2ac04e5c698fe205d3da6826b3c1d16ebf5 |
| N007 1821 HWP 승인 | 6ee2b338bd5ab336bed360639aeba375c704f6ced38bf3a6a87b97b88cf98ca4 |
| N007 직접 메뉴와 현재 표·이력 | e0dcc372e0b082abc4979be80c9f261a7d41f8826acf6bb5005089f844179528 |
| N004 누름틀 뒤 동길이 승인·값 비전송 | 320f21f91b1229bcf3ff33c5ea0b6cde1da7f4575154d02f03f993c90f137872 |
| G125 중첩 캡션 위치·소유 확인 | a743160c86ae5fd32f43660cb3181fe5b89c9c53d709d908dde739e01ea7ccb4 |
| G114 HWP 단순 사각형 자르기·게시·재열기 | 681fe8571fd66699d5874b8e9229da9a9e73a8888017b9d4f1859859bddc7c15 |
| G088 구역 기본 탭 원자 기록·재생 | ffae9269f2a80978e9cb26d0c923d2d1abbc645ce9b79f85a7339280494ca703 |
| G088 AI 바탕쪽 위치와 기록 원자 게시 | 1c489fa4b46847e9de22941bd62d00d166e9d07d52626ff65c37c1216e7a77b8 |
| N035 갱신된 XLSX 셀만 인용 송신 | 93e7d494ceb884bb093276d3cd47996ee8a0b064219f49297f430872683984e2 |
| N035 세 원본 자동 갱신과 읽기 예산 | 624773c0296aaf4f84888d7d62e1a7d2e1bc554af878e45c0afcb673b6f025ba |
| Win32 메뉴 ID 디코딩 | b8eb6c686f0c13e7aac802b02faf2c927ac5f30bb167cccdf4e46102422f433f |

총 111건 통과, 실패·무시 0건이다. 이전 7fe333801의 120건은 다른 기준·선택 묶음으로 합산하지 않았다. 현재 EXE SHA-256은 R10 32724ed0d0c055e14febe394f030306b65bf3b226a861a38a9b72e759ed87b6e, CLI 시험 b1505864d12f33d94c5e338c10db4daf2f0d305e1bb5114d4c4ba4312948c10e, 격리 앱 9d244a8d1860d1d85719649a36be83183e5677a6b11311e8066d4361667ecba2다.

PDF는 양형식 CLI 구조·선택 쪽·원본 보존을 확인했다. 픽셀·용지 치수는 이번에 재측정하지 않았다. 별도 글리프 폭·위치 실험은 제품에 반영되지 않았으며 기존 이모지 겹침의 해소를 검증하지 않았다. CLI에는 D2Coding 폴백 경고가 있다. 시스템 클립보드, 정규 설치 및 릴리스 전체 링크, 한글 2024, 실제 계정·자료·프로필·장치는 미실행이다.

정확 소스 영수증, 명령, 종료 코드와 stdout/stderr는 build/task17/d4b415724의 source.json, check-*, r10-run-fresh 및 r10-run-fresh/approved-hwnd에 있다. 재현에는 run-with-local-cache.ps1, build-r10.ps1, run-cli-wrapper-targets.ps1, build-isolated-app.ps1, run-approved-hwnd.ps1을 사용한다.
