# NR-12 N009 단일 셀 SUM 파서 검증

검수 제품 소스는 `acf95ca17530c42207cc14815d97e003da77203a`다. Windows GNU Rust 1.93.1, 준비 엔진 2d33cc40da36477e/256, 기존 release-888b4e2b 의존 캐시를 사용했다. 새 컴파일 직전 Cargo·Rust·링커 작업이 없음을 확인했다. 격리 프로필에서 래퍼 시험 실행 파일 한 개를 순차 생성했다.

전용 작업트리의 `build/n009-reference-parser/run.ps1`로 정확한 필터 `rhwp::table_formula_fill::stored_sum_probe::n009_stored_sum_accepts_one_direct_cell_without_widening_the_grammar`를 실행했다. 1건 통과, 종료 코드 0. 단일 A1 참조와 정방향 범위를 허용하며 0행·다중 인수·산술·역방향·외부 시트 참조는 거절한다. 이 점검에서는 GUI와 설치본을 실행하지 않았다.

| 산출물 | SHA-256 |
| --- | --- |
| table_formula_fill.rs | `b869d2b518763bf919e091f585d23491a19f4733e9544f79a1b5e6e3c7dae1ca` |
| 준비 매니페스트 | `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539` |
| release-888b4e2b receipt.json | `eb96ad1929c39766399650f1a6446f224ad2e027138dd5fbe4ea01fa27c6b4e6` |
| librhwp.rlib | `840bfaed9fb78a9336b0a43684fb80714ba87b5596a4633185f5d58d0edc73b4` |
| parser.exe | `7dfae3f65e5db2512346b9cf7975e42f6e49753a505a8af56534a8548cac9da2` |
| run.log | `fce547723ca023d0dcf521e4b83fdba287bb97a878bd3d985a142627897e1741` |
| run.ps1 | `5c6979984e0cce815bb3ba464f1ebd4ea3b74c7f141602d326f0b74c97e4867e` |
