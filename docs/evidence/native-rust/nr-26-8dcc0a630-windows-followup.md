# NR-26 8dcc0a630 Windows 통합 후속 검수

제품 8dcc0a6309d40da305fe9f1be8c537a1c1d56315, 트리 a0e99c2f1141870edc5945b506b845b8d20a39a2, 소스 아카이브 SHA-256 6e1a69ff5051caad4e69f4f864bf70661b496e73ef7ad2802d9542f0f7339c61. Windows GNU Rust/Cargo 1.93.1, 준비 엔진 2d33cc40da36477e(256패치, 매니페스트 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539)와 잠긴 오프라인 캐시를 사용했다. 기본 전체의 기존 종료 0과 로그는 이전 부분 검수에서 재사용했다. 이번에는 R10 단독과 격리·루프백 전체 타입 검사 및 아래 실행 표적만 새로 진행했다. 기본 Cargo 명령은 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu다.

| 타입 구성 | 종료 | 로그 SHA-256 |
| --- | ---: | --- |
| 기본 --all-targets | 0 | d7e07a4cad175eda783fcccd1c6dd6984244b1412c67922e1df784c4dfc85523 |
| --test native_r10_context_boundary | 0 | 4d0c144c26347916b25283096fd2430997862cfd0d7b44052ea27dc414b7db36 |
| --all-targets + native-isolated-desktop-tests,model-loopback-tests | 0 | e63c94ec1a2d0d67b167094ff5d50da8a3551c04642e6d9fa8f89a5129798ce2 |

메뉴 ID 267개가 고유하며 1822 쪽 번호 위치, 1823 반복 제목 뒤 첫 본문 행 삭제가 정확한 명령으로 이어졌다. 정적 메뉴 로그 SHA-256 66e76b3439445a2b4dc1b5ffb6a367d48b2563e40f8c7e15613ba05e41a20900.

| 실행 하니스 | 통과/실패/무시 | 로그 SHA-256 |
| --- | --- | --- |
| R10 | 71/0/0 | 0a48a48a3ea032ac908b90c47a7397b4c46afcc21f3a9d6efb9dc0ca2b8c7836 |
| CLI | 15/0/0 | e36d0448743706985bb61e172d3c28c30f0d13a0f47bec13bd1414ea008393d8 |
| 로컬 행·열 매크로 | 3/0/0 | f7fdee0b551b69efd09bb6948a9e8c6bfdf185d6bdc490ee9c3fc648e2d44131 |
| G114 래퍼 | 5/0/0 | 90707b58a4cd55be0df05de90f6d6cca0ee1cf4b956b07494a12dab58d5631b1 |
| N004 병합 문단 래퍼 | 8/0/0 | ff67d4447b22beac635c7ac94a24507c7a4e0dabe5704c1e6531d91dd54ab16f |

| 격리 표적 | 종료 | stdout SHA-256 |
| --- | --- | --- |
| 1822 양형식 쪽 번호 위치·저장 | 0 | d8b0279ab806e6371cfebd0e0f8d6706732c7b175ed6f0f8b90a7e826f83591c |
| Ctrl+N 후 새 문서와 일반 P 입력 | 0 | 1b73239f63e1d472a3b382eee0f1781520ab8209a33991e04ba036063ce02b65 |
| 1823 HWPX 첫 본문 행 삭제 | 0 | d1a7d25ae641013c7f62e3831428c804afad0b4655511b10eccf10fa565c48c5 |
| 1823 HWP 첫 본문 행 삭제 | 0 | bba1e3db786236e6c8aae3e3d40538d34f2c25c37d975e067d27363fc1cbab46 |
| 1821 HWPX 첫 본문 행 삽입 회귀 | 0 | ba7557c83071d76639ee732e180914afc8aa695a23b31592e7e40c06d53eb0d1 |
| N004 두 누름틀 사이 평문과 값 비전송 | 0 | 52b68fefb2e1bb74513025d9c40116aebe76c12c3841ca683682fc1c5e8c7f03 |
| N037 혼합 PDF/XLSX 인용·도구형 응답 거절 | 0 | 2fcadf66ae0c350269a199a6206e9ce11a6a8e6a0c914901effaa548279c890c |
| N035 변경 후 XLSX 최신 셀 인용 회귀 | 0 | 82b6a37f8363d7d075a74f6b63763aab52de972de869735d44a3fec216e3b194 |
| G088 구역 탭 기록 회귀 | 0 | 37d7751f600a3ecea797868876dd202b120279321054c232cf5a270ece6b8bc0 |
| G125 두 번째 쪽 반복 제목 경고 회귀 | 0 | 5179ffd76f3028628d1052a5bd99416593f6f64ef7d88fac8842198879a271b8 |
| Win32 메뉴 ID 디코딩 | 0 | f6d011f72582c31bf2724347785cc78b41fe8daa3bf3a71549ef51b19060f75e |

이 기준에서 실제 실행한 고유 시험은 113 통과, 0 실패, 0 무시다. 재실행용 시험 자식은 중복 집계하지 않았다.

실행 파일 SHA-256은 native_r10_context_boundary.exe e9a6d39f4fe3cf750d0f2cbcfa49c9586c976d4934fe450738ad3b4d6036edca, jueony_doc.exe 79a42f4c8ee6f363928a945ffd17c53b3595e91f188e219fa913375641a11572, isolated-app-tests.exe 048e3548466b08cc05eea6e7a3fc6dfbb6c730b5856e3f702e588e3091bc045d이다.

컴파일 시작 전 GlobalMemoryStatusEx와 호스트의 경쟁 컴파일 프로세스를 확인했다. 메타데이터 3 GiB, 시험 EXE 링크 3.8 GiB 기준을 충족해 시작한 단계는 check 4.685 GiB, check-r10 3.648 GiB, check-isolated 3.709 GiB, r10 4.538 GiB, isolated-app 4.244 GiB, cli-wrapper 4.434 GiB이다. 전체 측정은 compile-gate.jsonl에 있다.

N037의 로컬 추출기는 Git 배포 Xpdf 4.06 pdftotext이며 SHA-256 8743fb6c0e3a71582ebd52a8df55cc4bc770114c54297a6aa70424b3af661c37이다. 기존 Poppler 대신 이 도구를 사용하기 전에 고정 합성 PDF와 제품 인수로 UTF-8 추출을 검증했다. N037은 오프라인 대체에서 일반 텍스트의 도구 모양 JSON을 표시·저장하고 구조화된 tool_calls를 거절했으며, 열린 문서와 PDF·XLSX 원본을 보존했다. 1822는 HWP 첫 삽입과 양형식 기존 번호 변경·재열기를 확인했다. HWPX 최초 삽입은 기존 보호대로 거절됐다. Ctrl+N은 즉시 새 문서를 열고 뒤따른 P를 일반 문자로 입력했다. CLI 양형식 PDF 구조·원본 보존을 확인했고 D2Coding 폴백 경고가 있었다. 운영 모델·정규 설치 GUI·실사용 자료와 프로필·물리 장치·한글 2024 및 제품 PDF 픽셀 재측정은 미실행이다.

명령·지문·종료 코드는 build/task17/8dcc0a630의 source.json, compile-gate.jsonl, check-*, r10-run-fresh 및 r10-run-fresh/approved-hwnd에 있다. gated-windows-verification.ps1과 run-approved-hwnd.ps1로 재현한다.
