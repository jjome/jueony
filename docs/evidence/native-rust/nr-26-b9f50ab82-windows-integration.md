# NR-26 b9f50ab82 Windows 통합 검수

제품 b9f50ab82f2c7cad686e572ee5e9c97d0ca18797, 트리 8c1e4952be7fbdeea4dc3007c6dd858fd52cc362, 소스 아카이브 SHA-256 91d28fdb1f675b97058a8369949a74af956d3165783a77b8e860e7a67136956d. Windows GNU Rust/Cargo 1.93.1, 잠긴 오프라인 캐시 및 준비 엔진 2d33cc40da36477e(256패치, 매니페스트 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539)를 사용했다.

공통 명령은 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu다. 기본 --all-targets, --test native_r10_context_boundary, --all-targets --features native-isolated-desktop-tests,model-loopback-tests 모두 종료 0이다. 각각 로그 SHA-256은 f3c2004e1f4ca575a64259192ea88672d1508839ebdd7257ce9008ef3a053c9e, e1451fe39bbdefc8e5be88abde530f1a4bea72216cbdb1638ccd3f17ee5f6859, acf8ec370696076f6294a546b187b7e07f5983e1bc529585379853020df029d9다. 메뉴 ID 261개가 모두 고유하며 1817 → review_local_cell_vertical_alignment를 확인했다. 메뉴 로그 SHA-256 8a2848d05fbeaed90a49bf84c0b132f087c0f96a154c798ecd7dfba930645874.

| 실행 | 통과/실패/기본 제외 | 실행 로그 SHA-256 |
| --- | --- | --- |
| R10 | 69/0/0 | 18c355162efbcbdad25783b1c63b3e836686854a3e2a020b4e54b78f71331297 |
| N038 로컬 행·열 | 3/0/0 | 81d4270a17ef8ffc9853251cca045f9486de553826ea18393b69953cb7320701 |
| A030 문단 래퍼 | 3/0/0 | d09abe9f24288782e4f9cfd4ea9c2db1cef0afe9f44958c9d54a06d3dc297b6a |
| N038 승인 기록 별도 저장 | 1/0/0 | 994b131342357757ce359036079160586972fee1c15e50d4613b7ef979dfa3db |
| G011 로컬 Chat Completions | 1/0/0 | 5c328d7f5edc1041cd72a16981751cca0e46892dd7edba7d8630fac8079a24ef |
| PDF 참조 기본 하니스 | 40/0/3 | a6607b1f2153b910645ec39a69c90598fa4046605f04430e25b4e638d7bc0ef5 |

격리 앱 테스트 EXE 한 개를 같은 스냅샷에서 두 기능 플래그로 링크했다. 실행마다 폐기 TEMP/AppData와 테스트가 직접 생성하는 비활성 데스크톱을 사용했다. 아래 아홉 표적은 각각 1건 통과, 종료 0이다. 일부 표적의 자식 재실행은 합계에서 한 번만 계산했다.

| 실제 HWND 표적 | 확인한 범위 | stdout SHA-256 |
| --- | --- | --- |
| A030 | 양형식 줄간격 승인, 최솟값/최댓값, 범위 초과·잠금·조합 보호 | d60de6ae8d9d80f3018c8355e35839c9fec98e9adc2ad19ff0049d0148b8d6d8 |
| N038 AI 저장 | 표 변경과 별도 기록의 함께 게시 | c420b5440a5c8a33678e8e70d95086ec4708dc4c39fbfac955b1ca6eb4a18026 |
| N038 AI 치환 | 평면 셀 변경과 승인·기록 보존 | c6837c4910f1d4f7fb8534a478242d156dd016453f25e679d1929834fbb19d38 |
| G110 골라 붙이기 | 합성 유니코드와 대상 재확인 | ff3852f6daf708d142cb9c67173f7b55ab5653f082d2187a4da6552b77e31020 |
| G110 첨자 | 직접 첨자와 순환, 양형식 저장·재열기·Undo/Redo | 6a752926b04ff33913b7f97187334b2935330ffdb13f33128b9f7d59d2c0d33a |
| A033 1817 | 셀 세로 정렬 로컬 승인 | 6e75babf307e3b12ff174f0390b081a238cb22e0c62b4f98d97a99128e1113d5 |
| A033 셀 서식 | 양형식 글자색·크기·굵기 승인과 거절 | 11118845b73f449d21c4d2be266aba5e3b0dfd688135ab9f84dda337514a4dad |
| G044 | 동일 바이트 교체·공유 잠금·보호 이웃·잠긴 표 재확인 | f0451219640a6e1bb1d26092cc91fcb1cac331c4d98cceff993c77491e95cad5 |
| N008 | 수동 메뉴 HWP/HWPX 행 분할, 취소·다시 열기 | 9ffdf5f885dfc6e15b606c1be64f3a129a5acb908210498de7a50085669be9b7 |

총 126건 통과, 최종 실패 0건, PDF 기본 제외 3건(두 대화형 케이스와 Poppler 코퍼스)이다. R10 EXE SHA-256 2c5abaedc0879e1b4cc852cacf6989442351e61f1295fd78acf3b11efa593909, 격리 앱 EXE 1ff5f742c7ac390d978d7f792bb578e17b4fa85ce524a381f371b80213fc39d0, G011 라이브러리 하니스 7d8a677d338aa1ce75a52ed859f761327eced517fb06b2a56cfaa030e033c085.

처음 수동 링크는 기본 기능 라이브러리를 사용해 loopback 심볼 누락 E0599가 발생했다. 라이브러리와 앱에 같은 플래그를 적용하니 링크가 통과했다. 기본 실행 환경에서는 비활성 데스크톱 접근 오류 0x80070005와 G011 mock accept 오류 10035를 관찰했다. 동일 시험 EXE를 승인된 Windows 환경에서 한 번 재실행해 각각 9건과 1건이 통과했다. 환경 실패 로그도 별도로 유지한다.

명령·지문과 원시 기록은 build/task17/b9f50ab82 아래 check-*, r10-run-fresh, r10-run-fresh/approved-hwnd에 있다. G011은 127.0.0.1 합성 응답만 사용했다. 정규 릴리스 링크·설치, 한글 2024, 외부 계정·장치는 미실행이다.
