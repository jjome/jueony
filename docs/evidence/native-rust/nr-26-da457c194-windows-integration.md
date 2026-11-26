# NR-26 da457c194 Windows 통합 후속 검수

제품 da457c1948669180b202502d165622fd1bde8149, 트리 6b44c6c9bd05ca5bab4ef8cd443b85fb92fb0522, 소스 아카이브 SHA-256 0f6b51109ba9af148459e357a3194f6df9c076787bfb78df0867ccc74e88f552. Windows GNU Rust/Cargo 1.93.1, 준비 엔진 2d33cc40da36477e(256패치, 매니페스트 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539)와 잠긴 오프라인 캐시를 사용했다. 기본 Cargo 명령은 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu다.

| 타입 구성 | 종료 | 로그 SHA-256 |
| --- | ---: | --- |
| 기본 --all-targets | 0 | a2ba3f42214cabc433a675477d156014dcc6c2bcbfd572e4b1b16ae78d0f1916 |
| --test native_r10_context_boundary | 0 | 08002294a03379cf56bd338d707f3d376218bbbb65bb6ae6dd53670397fc8e72 |
| --all-targets + native-isolated-desktop-tests,model-loopback-tests | 0 | 84d162bb4a892ac79409bfe77fa9e838c49fbb4c401742e3ff088ebd295d9748 |

메뉴 ID 286개가 고유하며 1841·1842·1844의 등록과 디스패치를 확인했다. 정적 메뉴 로그 SHA-256 d15e7d84ab3594907d75d77df2425eb09c119b1306038cbe1f5d2cfdcf2c9227.

| 실행 하니스 | 통과/실패/무시 | 로그 SHA-256 |
| --- | --- | --- |
| R10 | NOT_RUN | — |
| 로컬 행·열 매크로 | NOT_RUN | — |

| 격리 표적 | 종료 | stdout SHA-256 |
| --- | --- | --- |
| 1841 하루·1년 날짜 간격 | 0 | 2d96f4799d3b05c632efcf9c3495c0d3c3e48b4aaaf24e0d2b3c87ebcaa62ebd |
| 1842 HWP 세로 병합 행 삽입 | 0 | 0da60c76c69c970a4bc6b88508444a0dad2e1e1405c61205b4fffa22c6056147 |
| 1842 HWPX 세로 병합 행 삽입 | 0 | c25943066acaa930a69eecc9a38b8eedae9b724d786d6a9536e303d12fa7fbda |
| 1844 선택 본문·배치 읽기 이중 승인 | 0 | 135a7cd66ae976b9c60b0425981b8c63145fc6e47adfb095c0e7f442b7926eb1 |
| 선택 본문 편집 취소·확정과 지문 영수증 | 0 | 8dbb1398e80cd16e7ac37abad83dedff51ae23ce355fd98e9b9b4aa7c7d4143a |
| 본문 편집 승인·취소 회귀 | 0 | a235c03db4391e794cde87ea11c95efd4664ac980c3f2ab8cedb8aca7309c44f |
| G125 현재 표 배치 읽기 회귀 | 0 | 8199055f30c71496a36fe1515b3fc3c0fefd7ac5e5c2731aa5ac076e824970c1 |
| Win32 메뉴 ID 디코딩 | 0 | b989030581586086613124db5a5292d9111f3c9fea2f409fb6d0b5455c95c905 |

이 기준에서 실제 실행한 고유 시험은 8 통과, 0 실패, 0 무시다. 재실행용 시험 자식은 중복 집계하지 않았다.

실행 파일 SHA-256은 isolated-app-tests.exe d58d75e6f9948f45e2f92fb05f6e88b574ca7673b667c79c09942db72a645247이다.

컴파일 시작 전 GlobalMemoryStatusEx와 호스트의 경쟁 컴파일 프로세스를 확인했다. 메타데이터 3 GiB, 시험 EXE 링크 3.8 GiB 기준을 충족해 시작한 단계는 check-r10 3.894 GiB, check 4.557 GiB, check-isolated 3.984 GiB, isolated-app 4.356 GiB이다. 전체 측정은 compile-gate.jsonl에 있다.

세 타입 검사는 da457c194 고정 소스에서 모두 종료 0이었다. R10 런타임은 기존 실행을 재집계하지 않고 별도로 링크하지 않는다. 격리 앱 링크는 #16 b52b40691의 릴리스 영수증 SHA-256 f7e80d460cc504b160a4087fb285753ca0e6846b4b6e17ed730b6081f8037d3e 대조 후, 가용 4.356 GiB와 경쟁 링커 부재를 확인해 한 잡으로 시작했다. 해당 영수증은 순서 게이트이며 실행 소스는 da457c194다. 래퍼는 5f056ae67과 소스 트리, 준비 엔진·잠금 지문이 같음을 확인하고 검증된 rlib만 재사용한다. 선택 본문의 확정 전 취소와 확정 직후 WM_CLOSE 및 저장 확인 취소를 구분했다. 기존 원문 문자열을 기록하지 않는 길이·SHA-256 영수증과 저장·다시 열기, 원본 바이트 보존을 합성 하니스에서 확인했다. 운영 설치·실사용 프로필·계정·장치와 한글 2024·PDF 픽셀은 미실행이다.

명령·지문·종료 코드는 build/task17/da457c194의 source.json, compile-gate.jsonl, check-*, r10-run-fresh 및 r10-run-fresh/approved-hwnd에 있다. run-type-gate.ps1과 run-isolated-gate.ps1로 재현한다.
