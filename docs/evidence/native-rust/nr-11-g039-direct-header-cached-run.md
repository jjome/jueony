# G039 직속 홀수 머리말의 257 캐시 재현

`7686c33a40009c8c923b0792704ec2918a6cdc14`의 성공 표적을 HWP와 HWPX로 분리했다. 한 형식의 실패가 다른 형식 검사를 중단하지 않는다.

- `rhwp::header_footer::tests::g039_direct_odd_header_style_alignment_hwp`
- `rhwp::header_footer::tests::g039_direct_odd_header_style_alignment_hwpx`
- 대조 `rhwp::header_footer::tests::g039_body_alignment_rejects_direct_header_owner_without_mutation`

`build/g039-header-direct/run.ps1`은 #03의 소형 래퍼 시험과 같은 Rust 1.93.1 Windows GNU 도구와 #17의 `7641811bb/target` 의존 캐시를 읽기 전용으로 사용한다. 257 준비 매니페스트 SHA-256 `51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390` 및 `librhwp.rlib` SHA-256 `85b3b639559ab805267bfcf6548420324f94afa5455a38ddb599e169776aa437`를 확인하고 현재 작업트리의 래퍼 `src/lib.rs`만 `rustc --test`로 한 번 컴파일한다. 결과는 단일 시험 실행기의 `rhwp::header_footer::tests::g039_` 필터로 수집한다. 엔진 또는 앱을 재컴파일하지 않는다.

초기/두 번째 게이트에 실메모리 2,981,784/2,884,944 KiB가 있었으나 릴리스 컴파일러가 사용 중이었다. 릴리스 영수증이 없음을 확인했으며, 래퍼 링크나 표적 실행은 시작하지 않았다. 양형식의 첫 실패, 스테이징 조판 비교와 체크포인트 원복은 런타임 미확인이다. `git diff --check`만 통과했다.
