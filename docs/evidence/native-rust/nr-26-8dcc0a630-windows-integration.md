# NR-26 8dcc0a630 Windows 통합 검수

제품 8dcc0a6309d40da305fe9f1be8c537a1c1d56315, 트리 a0e99c2f1141870edc5945b506b845b8d20a39a2, 소스 아카이브 SHA-256 6e1a69ff5051caad4e69f4f864bf70661b496e73ef7ad2802d9542f0f7339c61. Windows GNU Rust/Cargo 1.93.1, 준비 엔진 2d33cc40da36477e(256패치, 매니페스트 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539)와 잠긴 오프라인 캐시를 사용했다. 기본 Cargo 명령은 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu다.

| 타입 구성 | 종료 | 로그 SHA-256 |
| --- | ---: | --- |
| 기본 --all-targets | 0 | d7e07a4cad175eda783fcccd1c6dd6984244b1412c67922e1df784c4dfc85523 |
| --test native_r10_context_boundary | NOT_RUN | — |
| --all-targets + native-isolated-desktop-tests,model-loopback-tests | NOT_RUN | — |

메뉴 ID 267개가 고유하며 1822 쪽 번호 위치, 1823 반복 제목 뒤 첫 본문 행 삭제가 정확한 명령으로 이어졌다. 정적 메뉴 로그 SHA-256 66e76b3439445a2b4dc1b5ffb6a367d48b2563e40f8c7e15613ba05e41a20900.

| 실행 하니스 | 통과/실패/무시 | 로그 SHA-256 |
| --- | --- | --- |
| R10 | NOT_RUN | — |
| CLI | NOT_RUN | — |
| 로컬 행·열 매크로 | NOT_RUN | — |
| G114 래퍼 | NOT_RUN | — |
| N004 병합 문단 래퍼 | NOT_RUN | — |

| 격리 표적 | 종료 | stdout SHA-256 |
| --- | --- | --- |
| 1822 양형식 쪽 번호 위치·저장 | NOT_RUN | — |
| Ctrl+N 후 새 문서와 일반 P 입력 | NOT_RUN | — |
| 1823 HWPX 첫 본문 행 삭제 | NOT_RUN | — |
| 1823 HWP 첫 본문 행 삭제 | NOT_RUN | — |
| 1821 HWPX 첫 본문 행 삽입 회귀 | NOT_RUN | — |
| N004 두 누름틀 사이 평문과 값 비전송 | NOT_RUN | — |
| N037 혼합 PDF/XLSX 인용·도구형 응답 거절 | NOT_RUN | — |
| N035 변경 후 XLSX 최신 셀 인용 회귀 | NOT_RUN | — |
| G088 구역 탭 기록 회귀 | NOT_RUN | — |
| G125 두 번째 쪽 반복 제목 경고 회귀 | NOT_RUN | — |
| Win32 메뉴 ID 디코딩 | NOT_RUN | — |

이 기준에서 실제 실행한 고유 시험은 0 통과, 0 실패, 0 무시다. 재실행용 시험 자식은 중복 집계하지 않았다.

컴파일 시작 전 GlobalMemoryStatusEx와 호스트의 경쟁 컴파일 프로세스를 확인했다. 3.8 GiB 기준을 충족해 시작한 단계는 check 4.685 GiB이다. 전체 측정은 compile-gate.jsonl에 있다. 10:17:31의 마지막 R10 대기는 가용 2.220 GiB와 다른 rustc 두 개를 기록했다. 기본 전체의 통과 결과를 보존하고 이 대기 프로세스만 종료했다. R10 단독·격리/루프백 타입과 모든 실행 표적의 재착수 조건은 가용 3.8 GiB 이상과 경쟁 컴파일이 없는 구간이다.

N037의 로컬 추출기는 Git 배포 Xpdf 4.06 pdftotext이며 SHA-256 8743fb6c0e3a71582ebd52a8df55cc4bc770114c54297a6aa70424b3af661c37이다. 기존 Poppler 대신 이 도구를 사용하기 전에 고정 합성 PDF와 제품 인수로 UTF-8 추출을 검증했다. 합성 응답은 오프라인 대체로 처리한다. 운영 모델·정규 설치 GUI·실사용 자료와 프로필·물리 장치·한글 2024 및 제품 PDF 픽셀 재측정은 미실행이다.

명령·지문·종료 코드는 build/task17/8dcc0a630의 source.json, compile-gate.jsonl, check-*, r10-run-fresh 및 r10-run-fresh/approved-hwnd에 있다. gated-windows-verification.ps1과 run-approved-hwnd.ps1로 재현한다.
