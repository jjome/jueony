# NR-26 5f056ae67 Windows 통합 후속 검수

제품 5f056ae6720907b2c93c52165ab7e533d9575893, 트리 9e0411d56e5aa1fff82616fa61d3d3f5956576aa, 소스 아카이브 SHA-256 7a17547b0b27ea89db2f7657917094278846634e4ebf187aa421456dc5d136c1. Windows GNU Rust/Cargo 1.93.1, 준비 엔진 2d33cc40da36477e(256패치, 매니페스트 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539)와 잠긴 오프라인 캐시를 사용했다. 기본 Cargo 명령은 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu다.

| 타입 구성 | 종료 | 로그 SHA-256 |
| --- | ---: | --- |
| 기본 --all-targets | 0 | b933e240d0e1e94cd19ef04f9f88c0cc576ec183f97dfe6f6c4c23549ef71ee9 |
| --test native_r10_context_boundary | 0 | 1d71c77821ee8e0ac30f4b84d4449c90ec061d787e0d8d2f46a62276fb559d30 |
| --all-targets + native-isolated-desktop-tests,model-loopback-tests | 0 | 58a5adc49395e16994c2e0d3bc18612048cca810b26487330ef3b3d18958613c |

메뉴 ID 283개가 고유하며 1836·1837·1824·1838·1835·1839·1840의 디스패치를 확인했다. 정적 메뉴 로그 SHA-256 610c39281d0c3218e7531cf8c0bd73ae663f4de7feab26366de1bd1f047d7d1e.

| 실행 하니스 | 통과/실패/무시 | 로그 SHA-256 |
| --- | --- | --- |
| R10 | 71/0/0 | 4889859a5ef293a0d7d23c7f75c386d52d682cb44b3b103105688d5fd09b28af |
| 로컬 행·열 매크로 | 3/0/0 | 390b1058cd0f3f53a6ff46b8b7b71d32777e58d60fcc934d8af7e1df71ef2929 |

| 격리 표적 | 종료 | stdout SHA-256 |
| --- | --- | --- |
| N030 1836 읽기 이후 별도 전송·편집 승인 | NOT_RUN | — |
| N030 승인한 범위 한 번 확인 | NOT_RUN | — |
| N010 1837 양형식 수식 | NOT_RUN | — |
| N010 1824 월 채우기·업무 보호 | NOT_RUN | — |
| N014 1838 두 문단 글상자 | NOT_RUN | — |
| N005 HWP 1×3 | NOT_RUN | — |
| N005 HWP 2×1 | NOT_RUN | — |
| N006 1835·1840 위치별 캡션 AI | NOT_RUN | — |
| N006 1839 양옆 캡션 로컬 | NOT_RUN | — |
| G088 AI 바탕쪽 선 | NOT_RUN | — |
| N031 승인한 읽기 결과 한 번 표시 | NOT_RUN | — |
| Win32 메뉴 ID 디코딩 | NOT_RUN | — |

이 기준에서 실제 실행한 고유 시험은 74 통과, 0 실패, 0 무시다. 재실행용 시험 자식은 중복 집계하지 않았다.

실행 파일 SHA-256은 native_r10_context_boundary.exe a134934094d004b544d3b700c50fb5ac9bca352a5c7ca30249aab6676c083293이다.

컴파일 시작 전 GlobalMemoryStatusEx와 호스트의 경쟁 컴파일 프로세스를 확인했다. 메타데이터 3 GiB, 시험 EXE 링크 3.8 GiB 기준을 충족해 시작한 단계는 check-r10 4.016 GiB, check 4.688 GiB, check-isolated 3.405 GiB, r10 3.82 GiB이다. 전체 측정은 compile-gate.jsonl에 있다.

e9f0ad794의 별도 실패 근거 커밋은 1b03237249068b6484419112940533865df5485b다. 새 기준은 R10 모의 미생성 수식·월 채우기와 업무 타입을 추가했다. 기본 전체·R10 단독·격리/루프백 전체 타입 검사가 통과했고 e9f0ad794의 E0433 7개는 재현되지 않았다. R10 실행 71건과 로컬 행·열 매크로 3건이 통과했다. 격리 앱 링크 전 가용 2.725 GiB에서 추가 대기만 정리했으므로 표의 앱 표적은 NOT_RUN이다. 다음 검수 후보는 보고 시점의 로컬 main da457c1948669180b202502d165622fd1bde8149이며 b52b40691을 포함한다. 이전 8390895be의 87건은 집계에서 제외했다. 제품 설치·전체 릴리스 링크, 실제 계정·프로필·장치, 한글 2024, PDF CLI·픽셀 시험은 미실행이다.

명령·지문·종료 코드는 build/task17/5f056ae67의 source.json, compile-gate.jsonl, check-*, r10-run-fresh 및 r10-run-fresh/approved-hwnd에 있다. gated-windows-verification.ps1과 run-approved-hwnd.ps1로 재현한다.
