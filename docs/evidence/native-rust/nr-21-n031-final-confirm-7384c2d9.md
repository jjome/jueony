# NR-21 N031 · 한도 도달 뒤 최종 확인

기준 `7384c2d9726e130f3ec7f6c8abb50b665b6bb82b`. [기능 계획](../../features/02-agent-and-models.md#n031)의 횟수·진행·취소·오류·중복·원자성 조건을 대조했다. 읽기 반복은 호출 8회와 누적 4,000 Unicode 스칼라, 중복 거절, 단계 전후 취소 및 리비전 검사를 적용한다. 61차 후보 `05043a3a943640bd0e6a26c26d268047c88bdddb`는 503 이후 명시 재계획에서도 스칼라 예산이 이어지는지를 검증하며 실행 판정은 61차 로그에 따른다.

로컬 상한 시험에는 아홉 번째 조회 거절이 있었다. 이번 독립 회귀는 HWP와 HWPX 각각 목록 1회와 본문 조회 7회 뒤 마지막 읽기 결과를 단 한 번 확인할 수 있고, 같은 실행을 다시 진행하면 콜백 호출 없이 닫히는지 확인한다. 기존 원본·본문·Undo 단언을 사용한다. 제품 변경은 없다.

51차는 정규 메뉴의 합성 localhost 경로를, 기존 편집 확정 사례는 사용자 승인 편집과 늦은 취소의 영수증을 다룬다. 일반 메뉴의 단일 관찰과 로컬 반복 시험은 검증 경로가 다르다. 로컬 합성 범위는 61차와 신규 표적의 실행 결과가 확인되면 마감할 수 있다. 운영 계정별 실제 도구 왕복·품질과 비용은 별도 검증 범위로 남는다. [51차 실행](nr-26-batch51-windows.md), [편집 확정·취소](nr-21-n031-commit-cancellation-receipt.md)

```powershell
cargo test --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test native_n031_read_loop -- local_read_loop_is_bounded_and_read_only_in_both_formats --exact --nocapture
```

`git diff --check`는 통과했다. Cargo·링크·HWND와 외부 호출은 이번 작업에서 수행하지 않았다.
