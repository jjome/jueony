# NR-26 e9f0ad794 Windows 통합 후속 검수

제품 e9f0ad794379022949da2855b7d3d5c16c9bcacc, 트리 887d9ff2da386cf101db089c76c54896769c8461, 소스 아카이브 SHA-256 8b9b1961c2acb4629ff24c3d02289fcdf9948db989d7154e2a68cb50a76584ca. Windows GNU Rust/Cargo 1.93.1, 준비 엔진 2d33cc40da36477e(256패치, 매니페스트 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539)와 잠긴 오프라인 캐시를 사용했다. 기본 Cargo 명령은 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu다.

| 타입 구성 | 종료 | 로그 SHA-256 |
| --- | ---: | --- |
| 기본 --all-targets | 101 | b36744b727f525e74246b3bc7ada301ea2de6067b06b96e271b4342f7a1822f0 |
| --test native_r10_context_boundary | 101 | 4b8fbeb38002853a8812989cbb3aaf9a15e525aa35afbf400f15ef23aa4c46f4 |
| --all-targets + native-isolated-desktop-tests,model-loopback-tests | 0 | cec6702e8c43a02d919a5556e3f534c424da505484e8bc0d006d8b1bbd11b039 |

메뉴 ID 282개가 고유하며 1836·1837·1824·1838·1835·1839의 디스패치를 확인했다. 정적 메뉴 로그 SHA-256 95bdf0704ab13c55a630fb0ed889929b25418fd796e5665740b2b10e4f5fb07b.

| 실행 하니스 | 통과/실패/무시 | 로그 SHA-256 |
| --- | --- | --- |
| R10 | NOT_RUN | — |
| 로컬 행·열 매크로 | NOT_RUN | — |

| 격리 표적 | 종료 | stdout SHA-256 |
| --- | --- | --- |
| N030 1836 읽기 이후 별도 전송·편집 승인 | NOT_RUN | — |
| N030 승인한 범위 한 번 확인 | NOT_RUN | — |
| N010 1837 양형식 수식 | NOT_RUN | — |
| N010 1824 월 채우기·업무 보호 | NOT_RUN | — |
| N014 1838 두 문단 글상자 | NOT_RUN | — |
| N005 HWP 1×3 | NOT_RUN | — |
| N005 HWP 2×1 | NOT_RUN | — |
| N006 1835 아래쪽 캡션 AI | NOT_RUN | — |
| N006 1839 양옆 캡션 로컬 | NOT_RUN | — |
| G088 AI 바탕쪽 선 | NOT_RUN | — |
| N031 승인한 읽기 결과 한 번 표시 | NOT_RUN | — |
| Win32 메뉴 ID 디코딩 | NOT_RUN | — |

이 기준에서 실제 실행한 고유 시험은 0 통과, 0 실패, 0 무시다. 재실행용 시험 자식은 중복 집계하지 않았다.

컴파일 시작 전 GlobalMemoryStatusEx와 호스트의 경쟁 컴파일 프로세스를 확인했다. 메타데이터 3 GiB, 시험 EXE 링크 3.8 GiB 기준을 충족해 시작한 단계는 check 3.36 GiB, check-r10 3.358 GiB, check-isolated 4.237 GiB이다. 전체 측정은 compile-gate.jsonl에 있다.

기본 전체와 R10 단독의 7개 E0433은 같은 R10 하니스 경계다. model_job.rs 47·48·112·113 및 model_session.rs 45·46의 formula_fill_agent·month_fill_agent와, model_session.rs 223의 window::window_agent_review::RepeatedRowWorkspace 경로가 시험 crate에 없었다. 격리/루프백 전체 타입 검사는 종료 0이다. 마지막 가용 메모리 2.883 GiB였고 이 기준의 실행 바이너리 링크는 시작하지 않았다. 통합자가 후속 기준 5f056ae67을 지정해, 기존 대기 프로세스만 종료했다. 이전 8390895be의 87건은 집계에서 제외했다. 제품 설치·전체 릴리스 링크, 실제 계정·프로필·장치, 한글 2024, PDF CLI·픽셀 시험은 미실행이다.

명령·지문·종료 코드는 build/task17/e9f0ad794의 source.json, compile-gate.jsonl, check-*, r10-run-fresh 및 r10-run-fresh/approved-hwnd에 있다. gated-windows-verification.ps1과 run-approved-hwnd.ps1로 재현한다.
