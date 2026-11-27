# NR-26 98차 Windows 검수

고정 소스 `3836155156574bddea9a548d2747a9024eb3016d`, 트리 `256d827cb5052b83e7c911a713fb6f6e0ea5b96c`. 공식 257 `ccf528d99a449241`, Windows GNU release locked/offline/jobs 1, 기존 단일 mutable target. 일반·격리 전체 타입과 격리 앱 1회, N024 기본 라이브러리, 공식 래퍼의 링크가 모두 종료 0이었다.

exact 8개를 각각 한 건씩 실행했다. A021/A022 수동 2건, A022 독립 진단, A021 래퍼, N024 응답 상한, Claude WinHTTP 합성 루프백이 통과했다. A021/A022 provider 두 건은 HWP 대조 뒤 첫 HWPX 머리말 취소의 사본 재열기 검증에서 각각 종료 101이었다.

A022 독립 진단은 양쪽 레이아웃을 관측했다. 처음 비교에서 각 쪽은 3/3개 런이었다. 삭제 뒤 첫째 쪽은 2/2개, 둘째 쪽은 편집 사본/재열기 1/2개였다. 둘째 쪽 본문 런은 유지됐고 재열기 쪽 추가 런은 첫째 쪽 꼬리말과 일치했다. 둘째 쪽의 유효 꼬리말 조회는 편집 사본에서 오류, 재열기 후 상속 소유로 확인됐고 직접 소유는 양쪽 모두 없었다. 제품의 `text_run_count` 거절은 재현됐다.

A021 래퍼에서 둘째 쪽 첫 Screen 런의 소유는 양형식·무편집 대조·빈 머리말 생성 뒤 모두 `BodySource`였다. 본문 런의 baseline은 무편집 양형식과 편집 HWP에서 일치했다. 편집 HWPX에서만 재열기 전후 baseline이 달랐다.

실제 등록명, 개별 개수, 종료 코드, stdout/stderr 지문을 `build/nr26/preserved-batch98/results.json`에 보관했다. 원시 기록 83개의 원본과 보존본 지문이 일치했고, 기존 증거 1,605개와 고정 입력의 전후 지문도 일치했다. `a022-run-counts.log`와 `a022-owner-correlation.log`는 합성 원문 없이 개수와 소유를 기록한다.

| 증거 | SHA-256 |
| --- | --- |
| product tar | `a254f6f92ff942473541978e61766d7f47b793b3a16b1cf59d8f2b2326e626bf` |
| 격리 앱 EXE | `75e564c730ff83f026d46738cc50faec32ed9acf45a241133fa8ea416b3117cc` |
| N024 lib EXE | `dd2c708ee4f83e540b8d0e35a6034912bcbd35bb027e6e72f0e995bcff89c353` |
| A021 래퍼 EXE | `49dcc4285b6e5b4b30493dd411bca4d47d7f4802361ab5547a1859785ab8129e` |
| 결과 목록 | `609a550a92d432c9ebbcd38fd101965eef65810d970f6e3894a7e40f134892ab` |
| A022 개수 | `aead69feb699674082d427bc26cff9bd48946239590ae08577c1edeb50f8eb88` |
| A022 런 대조 | `5bd695fa04794ee4f0fe905993a70fb512470d2dfc5c5a31186d0acd7f26f216` |
