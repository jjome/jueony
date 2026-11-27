# NR-26 99차 중앙 Windows 검수

승인 기준 `1ed6acc160700b95ffc5aa806df7c183b6351f2c`. 후보는 요청 순서인 G114 `5d9b8157a`, N040 `2252947b8`, N023 `59bde9f64`, N015 `6b185eaf0`, N012 `7fa865e72`, N009 `4c12d1310`, N014 `e6fee4f21`, N024 `c7ca97957`로 적용했다. N040 전체 SHA는 지정 로컬 ref와 일치했다. 충돌 없이 8/8 stable patch ID가 일치했다. 초기 동결 `0e6f9f198d4a69c8c497b03cd0b25a3e74dcd37e`, 트리 `e0636034cb7fd31c74ff5a35ec8160bae37cfa63`.

초기 일반 전체 타입은 종료 0, 격리는 종료 101이었다. 최초 오류는 G114 시험 대역의 `window_table_caption_test.rs:2615` E0107로, Windows `Result` 별칭이 표준 반환형을 가렸다. 관련 세 메서드에서 E0053도 나왔다. 초기 링크 및 runtime은 미실행이다. 별도 교정 `ef78fbdea5e17231fdaad0c6b98b65d26aca9a6f`, 트리 `97ce8efc00ad36b5814cbfff1b64db2880e2489a`는 시험 메서드 반환형 세 곳만 `std::result::Result`로 명시했다. 제품 및 단언에 차이가 없다.

교정 소스의 일반·격리 전체 타입과 격리 앱 및 Windows lib 링크가 모두 종료 0. 공식 257, Windows GNU locked/offline/jobs 1과 단일 기존 mutable target을 사용했다. `main.rs`와 `lib.rs` owning artifact 모두 `fresh=false`이며 캐시 경로에서 SHA-256을 기록했다. 새 대용량 캐시·EXE 사본 없이 해당 바이너리를 사용했다.

| 후보 | 통과 | 확인 범위 |
| --- | ---: | --- |
| G114 | 2/2 | PNG 잘라내기의 게시 확인, 제목 없는 문서의 단일 Undo |
| N040 | 1/1 | 승인한 새 경로만 저장 |
| N023 | 1/1 | 분수 DPI의 정확한 픽셀 경계 |
| N015 | 2/2 | 오래된 둘째 PNG 거절 및 양형식 실제 재시작 |
| N012 | 1/1 | 저장 CharShape와 Undo |
| N009 | 2/2 | HWPX 동일 바이트 원본 교체 거절, HWP 같은 폭 갱신 거절 |
| N014 | 1/1 | 가운데 글상자 선택의 파일 소유 경계 |
| N024 | 5/5 | 승인 재확인, 교환·취소/오류·만료·철회 합성 대조 |

교정 결과는 exact **15/15**이며 각 표적 부모가 실제 1건 종료 0이었다. N015 부모는 양형식 재시작 자식의 종료 상태를 확인한다. 합성 문서·파일별 폐기 프로필·테스트 데스크톱과 합성 전송만 사용했다.

초기 `build/nr26/batch99-windows`에는 패치별 적용 기록과 최초 타입 로그가 있다. `build/nr26/preserved-batch99`에 교정 결과 원시 기록 105개를 같은 지문으로 보관했다. `results.json`에 실제 표적명, 명령, 실행 수, 종료 코드와 stdout/stderr 지문이 있다. 기존 증거 1,735개와 고정 합성 입력·공식 매니페스트·잠금 파일의 전후 지문이 일치했다.

| 증거 | SHA-256 |
| --- | --- |
| 적용 provenance | `c13d7d7e86bf4bb8d257db2b898ac0b9c1319731493d1a9886b2374c653a6819` |
| stable patch ID 대조 | `bf237b747b821fc4300f799a54175198d49ff0fd0e4c2b24b825051fdbdd4547` |
| 최초 격리 타입 로그 | `9cdfc101d8ed76cb51dc4cd62b1abc221be49b9709a9e249c63f3b980dcf19fa` |
| 교정 patch | `267ad8c55bd1e5b566db27e237b0d9a3b456397d87202f2c67a86da362ba2615` |
| 교정 product tar | `8ae32f34eaf4f024cbf62b70caa7776c30827efcfab74befde82ab5e912b583e` |
| 격리 EXE | `7e4a7334f03f9ab6c0962b2ec1ac15d00c756401fc6acec21181d5344235bb66` |
| Windows lib EXE | `e853cc4ec50e5021a849a34246af10537a3497b350c48959036beec5a7cfd2bd` |
| 개별 결과 | `3855cfa5a875da369fdfb6be9768f2603940a1df236fb8e4bc89170ac7e1ede0` |
