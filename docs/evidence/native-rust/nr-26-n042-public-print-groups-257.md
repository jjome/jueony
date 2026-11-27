# NR-07 N042의 Print 본문과 빈 머리말·꼬리말

공식 257의 기존 B93 normal rlib와 `d20c87aa2b94d3b84e57e04a3ed9badb41e9b238`의 읽기 probe를 링크했다. 엔진과 Cargo 의존을 다시 빌드하지 않았다. 합성 HWP와 HWPX의 Print·Screen 트리를 각각 읽었고 두 실행 모두 종료 0이었다. [이전 소유 검사](nr-26-n042-ownership-rlib-257.md)

두 형식의 Print 루트에는 페이지 배경, 빈 `Header`, 직사각 `Body` 클립, 빈 `Footer`가 순서대로 있었다. `Header`·`Footer`는 paint operation이 없었고, `Body` 클립 아래의 `Body → Column → TextLine`에 소스 주소를 가진 후보 텍스트 런이 정확히 하나 있었다. 이전 검사에서 처음 만난 빈 `Header`가 `Err("group")`의 조건에 맞았다. 빈 머리말·꼬리말만 분리하는 다음 검사에서도 nonempty group과 기존 복수 런·복합 클립을 거절해야 한다.

`build/nr26/preserved-batch93-n042-groups`에 전후 동일 지문의 원시 자료 14개를 보관했다. HWP/HWPX 구조 로그는 각각 `3ceae586e2726a5c1d7a7bf74469bbf6cf9f41a48f713fc002abd70090a2cd9b`, `5104994e2bbf89354dcb56c47fa37eddd6a59d83889fee1c747e890feb0c89cc`다. 이 실행은 공개 Print/Screen 트리까지 도달했다. SVG 표식과 PDF 비교는 교정한 검수에서 진행한다.
