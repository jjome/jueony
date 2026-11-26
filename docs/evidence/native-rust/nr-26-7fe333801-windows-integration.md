# NR-26 7fe333801 Windows 통합 검수

제품 7fe333801bd4b87898d0d2485eab923eee89a4ce, 트리 f2046065607c5e1b5172575c3efd8dd378277025, 소스 아카이브 SHA-256 4e9dc0e86a5332397db9e9b75158321f1dccfaa716ee877b64557f883ec17e1d. Windows GNU Rust/Cargo 1.93.1, 준비 엔진 2d33cc40da36477e(256패치, 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539), 잠긴 오프라인 캐시와 단일 링크 잡을 사용했다. 공통 명령은 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu다.

| 타입 구성 | 종료 | 로그 SHA-256 |
| --- | ---: | --- |
| 기본 --all-targets | 0 | 1f56296ff12126892e5cbc0f9ef24d69543ae3c197bbe6f34cf09700bb6e25d1 |
| --all-targets + native-isolated-desktop-tests,model-loopback-tests | 0 | 5d6b446fb74b09aa58b9083e4e427b26b3ebdc9dcf0f970ec4ad3abf52d96cf5 |
| --test native_r10_context_boundary | 0 | 5a2af8c7905b3e68bb293378c3fbaa0983ce38a0cb8437aa02c5a06f1909e966 |

메뉴 ID 264개가 고유했고 1820이 표 바깥 여백 명령에 연결됐다. 정적 메뉴 로그 SHA-256 354a1db8b4cc6b8b8b965dba5189157aecdce4f962bc54b578743be4cef1acea.

| 실행 하니스 | 통과 | 로그 SHA-256 |
| --- | ---: | --- |
| R10 | 71 | 7314634dc4fa3d3ca8171404fc727cf0f31325d7a38b4afa4596aa5ed176fb4a |
| CLI 검사·감사·PDF 구조 | 13 | bfd90f44b9a335fc2a73cc943e976111a61c84de4011fd34fdbd1349062f9b8f |
| 로컬 행·열 매크로 | 3 | b51a2ea60f56ecd657cf1c8203a8f75abddf50848f292ddd1b108782a433c683 |
| G114 구조와 사각형 래퍼 | 4 | dc503476d654dbe45097f1b6e2b320cc835b28b8920c926b2477cc9ca954e67e |
| N004 탭·번호 보호 포함 표 병합 래퍼 | 5 | 32d885430e1beb65dee4759104507e741928cf446351dbb81e6caa4c0a233c70 |
| G098 포함 행 경계 래퍼 | 12 | 2cb4d41869c1893101e0745dfe3792280e9d742328d8dd7e40df6f52a0a011a1 |
| N035 Windows 변경 알림 라이브러리 | 2 | 9e76c3863767e6d7b60fef843695e8b4bcd43aada46783f2c09b032315b3815c |

격리 앱은 기본 소스와 두 기능 플래그를 사용했다. 다음 표적은 각각 폐기 프로필에서 1건 통과, 종료 0이다. 모델 제안은 127.0.0.1 합성 응답만 사용했다. 프로세스 재시작용 자식은 중복 집계하지 않았다.

| 격리 앱 표적 | stdout SHA-256 |
| --- | --- |
| G073 양형식 표 바깥 여백 | 681f03e4fd8bea1804c5ac2512fcc51c67a57a70421b8d6e165432211e038b10 |
| G098 HWP 세로 병합 행 삽입 및 재열기 | c093cfa590ccb6ae4022a4ef30c86812321d532abca54ecd7165744ba906c71b |
| N004 병합 문단 승인과 탭·번호 형제 보존 | 1cdf0204f22ec93128e1b8957d809768f1584a02b8129b9162974a56af27a309 |
| G114 HWP 편집 가능한 사각형 복사·붙여넣기 | 52576ced1c4ecc0067b32f743f754c04a906cefc60854ca82bd415d859ea8aec |
| G088 AI 구역 용지와 기록 원자 게시 | 1f5330237825d9a7cbdf33203a3157350bbd56bd21934e0ff69c84eadcc41d52 |
| G088 AI 단색 배경과 기록 원자 게시 | e987b7ace844373eec2f9424d3da6d13b3993f97b99c009a1df985cde59682af |
| G125 본문 글상자 초과 경고 | b227746a578e94a6a5fcdfe87e4f22fedfe37a15650aa78b31bc77852b43389f |
| N035 혼합 검색 재시작 | bcf886a3cf1549e64f67a339735ca91371cec0c1908f7619711d5c8b706f641a |
| N035 읽기 전용 프로필 재시작 | 94fc06bfbb77d9c35df2781a4c3bb14dd1081d4bbdbcc1abd2c22f5b25a19de1 |
| Win32 메뉴 ID 디코딩 | 61b272d613f78c54644d8d50cf910b2dc7f834ebfbb2284621fcc5da226374f5 |

총 120건 통과, 실패·무시 0건이다. EXE SHA-256은 R10 c0eaf3d41898f07514a98524a31710b2070cdbf94e43c57194af1844bf414587, CLI 시험 c78447fdf4712d1cf44d9b6fecc6199a0390d3c0a2f5610ec122d3fd6af7d34f, 격리 앱 33e3e68de63e0f7991e375e074c9ba1defe1a6ad8770e2b86eacc1f8b783f727, N035 라이브러리 badb5c33c7850349a3ce792402e3751ef74f43176462b20c20103b42128524b0다.

별도의 같은 소스 CLI 확인에서 합성 HWP와 HWPX를 PDF로 내보냈다. 두 원본 SHA-256은 실행 전후 일치했고, 기존 pdfinfo로 양쪽 모두 1쪽과 595.28 × 841.86 pt, 12,165바이트를 확인했다. 양쪽 PDF SHA-256은 ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef다. 이전 제품의 이모지 겹침 관찰 파일과 같은 바이트이며 이번 회귀에서는 픽셀을 다시 측정하지 않았다. 별도 uniform SVG 보정 실험은 이 제품 검수에 포함하지 않았다. [이전 제품 시각 근거](nr-07-5cb9f9253-pdf-emoji-overlap.md) · [별도 폭 보정 실험](nr-07-c27904770-emoji-uniform-proof.md)

G114는 합성 클립보드만 사용했다. N035는 변경 알림 포트와 기존 재시작을 각각 확인했으며 설치본 백그라운드 상시 감시는 미실행이다. 정규 설치 및 릴리스 전체 링크, 시스템 클립보드, 한글 2024, 실제 계정·프로필·장치도 미실행이다.

명령, 종료 코드, SHA와 원시 stdout/stderr는 build/task17/7fe333801의 check-*, r10-run-fresh, r10-run-fresh/approved-hwnd에 있다. PDF 별도 측정은 run-cli-pdf-size.ps1과 r10-run-fresh/cli-pdf-size-result.json을 사용한다.
