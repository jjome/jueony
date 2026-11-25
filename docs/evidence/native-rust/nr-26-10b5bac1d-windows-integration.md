# NR-26 10b5bac1d Windows 통합 검수

제품 10b5bac1d1df6e246c0c2f0d34163f50cc043d7a, 트리 6d001626d3b56fee5b92e2cff7546b9b193d75ff, 소스 아카이브 SHA-256 fdf50df7123aa12354c891d91d3f95ce2a008a9fb7db7ce76cac42743be42c5b. Windows GNU Rust/Cargo 1.93.1, 준비 엔진 2d33cc40da36477e(256패치, 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539), 잠긴 오프라인 캐시와 단일 잡을 사용했다.

공통 명령은 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu다.

| 구성 | 종료 | 로그 SHA-256 |
| --- | ---: | --- |
| 기본 --all-targets | 0 | 991bd97ae8957a990d14449287aa58be5bc1b526cd236a27a5921dca87f05bc1 |
| --all-targets + native-isolated-desktop-tests,model-loopback-tests | 0 | 615970877dd44d1876d322554d4f2d6694251e9e22e5ca48912d33439ff513e5 |
| --test native_r10_context_boundary | 0 | f2bb07b88589dff5b4726b08f6d5d7b74bcc2cb4364502818bddd30e3844b659 |

메뉴 ID 263개에 중복이 없었다. 메뉴 로그 SHA-256 b6e2d9b50e55dc0bd523f5a304500a47de003cdc76ef5b40765ac729ebeac3f7. Win32 메뉴 ID 디코딩 별도 표적도 통과했다.

| R10·CLI·래퍼 | 통과 | 로그 SHA-256 |
| --- | ---: | --- |
| R10 | 71 | c40dfb2e588788cc9e8e82e8e3e047efd7cc20bd23f1a283dbb9ed55bb226720 |
| N038 로컬 행·열 | 3 | 1cdcbf32bc83c4a71c722039cd350ac1a4a4495d32eb412293f39b0d55ef055c |
| CLI 검사·감사·PDF 구조 포함 | 11 | a0d9d6f016b04d74f79cadb947a5de1e77faf3cfd0667530a484ac4787d489c1 |
| G132 직접 포트 | 1 | 627729a55aadf5eadc1cc72326665ad610200f5f05f3d83edddfb414a5e62377 |
| G114 래퍼 구조 및 제거 진단 | 2 | 3150f77424113ea106339e5ffd8bd471d87524ed7f89cfed2e350520d5b42625 |

Win32 표적은 같은 소스에서 두 기능 플래그로 링크한 시험 EXE 한 개를 사용했다. 각각 폐기 TEMP/AppData와 비활성 데스크톱에서 실행해 1건 통과, 종료 0을 확인했다.

| 실제 HWND 표적 | stdout SHA-256 |
| --- | --- |
| G050 HWPX 31.125 mm 입력·화면·저장 재열기와 HWP 회귀 | be72f7e6dadaf6e71e0136ada7770ac044204759d0ddba0ac9a2230d8e790997 |
| G050 여유분·내용 제약 및 이력 보호 | de0e6ed90e68404f58fc8efd44378e1ef8a68d188763a82e18dd98892cf77ded |
| G042 HWP/HWPX 열만 균등 및 행 치수 보존 | b766e734d33a709e4cc33921736ebfa31f5469f8eae15889d925cf1ee480312b |
| G042 2×2 균등과 저장 재열기 | a938f19d85f66c1cc795ade8d6d25aa3ad29590031167542e94037e946f7de78 |
| G114 HWP Ctrl+X·HWPX 거절·양형식 구조 붙이기 | be4f7e256ccc84ac114e5e8756ac3ed263c2838d741a3b12dc02ed1d2a355f99 |
| G114 PNG 게시 확인 회귀 | 9f52b7af6081622a7f612c6a5e5f60bb5aa21c3a174c8c062ab036ef49adf1b6 |
| N012 가져온 글자 모양의 일반 저장·범위 재열기 | debe1c5ce9b7a720c5dfdf8d34f4009085d0129545ec8f67a683baa4f92050ba |
| G132 중첩 소유·부모 캡션·재병합 및 양형식 저장 | 54d3fa9a9a4aa5eea2f98044906896603ad02ef231ff330bee31c717cc4c88bc |
| Win32 실제 메뉴 ID 디코딩 | a043d9e0219534cde4e9ce201100d53ca92a232a23fbc45da4f76d9b2fb42262 |

총 97건 통과, 실패·무시 0건이다. EXE SHA-256은 R10 29ba41b5811504acb4dd7aac36e22558c8b274a300e1b1fb65c2ff55361944f5, CLI bffbec6d4b260d4793bd6f96d3f4d7f5c7685cbd43e7e3ee09783b2c802eff3c, 격리 앱 ed03278391ca086a1e8cbd86fecc829bec13fcb1e5bff1941c855bfc51d6c092다. 자식 재실행은 한 표적으로 집계했다.

- G132의 중첩 셀 측정 위치는 유지됐다. HWP 다음 본문 Y 228.4533→224.4533 DIP와 별도 이웃 표 255.44→251.44 DIP의 저장 재열기 차이가 재현됐다. HWPX의 측정 좌표는 일치했다. HWP 절대 조판 일치는 미충족이다.
- G114는 합성 클립보드 게시 경계를 확인했다. HWPX 제거 진단에서 인접 문단 raw_header_extra 차이가 재현됐고 실제 경로의 삭제 거절은 통과했다. 시스템 클립보드는 미실행이다.
- CLI의 구조·원본 보호는 통과했다. 알려진 이모지와 다음 한글의 겹침은 별도 미해결이며 이번에는 시각 재측정을 하지 않았다. CLI는 D2Coding 폴백 경고도 기록했다. [이전 PDF 시각 근거](nr-07-5cb9f9253-pdf-emoji-overlap.md)

명령·지문과 원시 로그는 build/task17/10b5bac1d의 check-*와 r10-run-fresh/approved-hwnd 등에 있다. run-with-local-cache.ps1, build-r10.ps1, run-cli-wrapper-targets.ps1, build-isolated-app.ps1, run-approved-hwnd.ps1로 재현한다. 정규 릴리스 링크·설치, 실제 계정·프로필·장치, 한글 2024는 미실행이다.
