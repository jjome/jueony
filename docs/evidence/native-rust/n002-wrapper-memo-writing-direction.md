# N002 셀 메모 쓰기 방향의 HWP 변환 경계

기준은 `8b06b04652f4c22429a1571f452077825a5a148b`다. [과거 변환 차이 기록](../../100-storage-conversion-and-overlap.md), [현재 네 항목 후속 검사](nr-17-n002-conversion-semantics-followup.md), [공개 편집 시료의 변환 정책](nr-17-n002-public-field-conversion.md)과 대조했다. 준비 엔진 `51a97fdb577378f1`의 원본 커밋과 패치 254개 해시를 확인했다.

| 항목 | 기준의 검증 범위 | 남은 범위 |
| --- | --- | --- |
| 표 공통 배치 | 표의 `flowWithText`·`allowOverlap` 네 조합 왕복 | 임의의 중첩·절대 배치와 독립 한글 조판 비교 |
| 영어 줄 나눔 | `KEEP_WORD`·`HYPHENATION`·`BREAK_WORD` 값 왕복 | 실제 영어 줄 분할·조판 비교 |
| 개체 잠금 | 표 잠금 및 해제 왕복 | 다른 개체·편집 이력·외부 앱 조합의 일반화 |
| 표 셀 메모 | 가로쓰기 `Command`·`Number`의 셀 소유와 본문 왕복. 별도 Author는 HWP 변환 시 `ContentLoss` | 세로쓰기 등 비기본 메모 방향과 HWPX 전용 매개변수의 HWP 표현. 중복·고아·모호한 carrier에 관한 기존 정책 적용 |

이전 공개 편집 시료에서 MCST HWP와 python-hwpx-0은 변환·재열기가 성공했다. python-hwpx-1의 메모 매개변수와 python-hwpx-3의 누름틀 매개변수는 HWP 변환에서 `ContentLoss`였다. 이번 변경은 그 정책을 유지하고 세로쓰기 셀 메모의 손실도 같은 오류로 전달한다.

합성 시료 `engine/rhwp-wrap/tests/fixtures/n002-cell-memo-vertical.hwpx`는 저장소의 `g073-asymmetric-outer.hwpx`에서 (0, 0) 셀의 `구분`을 감싸는 메모를 추가한 것이다. 메모 번호는 2, 본문은 `Cell memo`이며, `hp:subList`의 `textDirection`은 `VERTICAL`이다. SHA-256은 `af396f7dc279c7c3003266b7ac778784713c36a103186eb2bb915e2ff06372e0`이다.

경로는 공개 `rhwp_wrap::open_document`와 `Document::encode`를 사용한다. 고정 엔진의 HWP 메모 tail 기록은 기본 LIST_HEADER를 쓰고 HWP 판독기는 메모 방향을 복원하지 않는다. 같은 HWPX를 반복 인코딩한 바이트가 거절 전후에 일치하며, 결과를 재열면 셀 소유·메모 본문·방향이 남는다. 파일 I/O가 없는 wrapper 호출이므로 입력 슬라이스에서 원본 경로 쓰기가 발생하지 않는다. HWPX 재직렬화는 원본 ZIP과 별도 바이트 스트림이다.

Windows GNU Rust 1.93.1 오프라인 실행 결과다. `CARGO_TARGET_DIR`는 이 worktree의 `build/rhwp-wrap/n002-target`, `CARGO_PROFILE_TEST_DEBUG`는 `0`으로 설정했다.

| 실행 | 결과 | 로컬 로그 |
| --- | --- | --- |
| `cargo test --manifest-path engine/rhwp-wrap/Cargo.toml --offline --locked -j 4 --lib vertical_table_cell_memo_refuses_lossy_hwp_conversion` | 수정 전 1건 실패. HWP로 저장·재열기에 성공했고 (0, 0) 셀과 메모 번호가 유지됐으나 방향을 확인했을 때 `Some("VERTICAL")` 대신 `None`을 읽었다. | `build/rhwp-wrap/n002-before.log` |
| `cargo test --manifest-path engine/rhwp-wrap/Cargo.toml --offline --locked -j 4 --lib rhwp::fields::tests` | 수정 후 4건 통과. 세로쓰기의 HWP 거절 및 HWPX 재열기, 같은 메모의 가로쓰기 HWPX→HWP→HWPX 셀 소유·본문·번호 보존, 기존 누름틀과 글상자 거절을 확인했다. | `build/rhwp-wrap/n002-after.log` |
| `cargo test --manifest-path engine/rhwp-wrap/Cargo.toml --offline --locked -j 4 --lib` | 103건 통과. 필드 검사 4건 포함. | `build/rhwp-wrap/n002-wrapper-lib.log` |

네 공개 편집 시료는 이번 worktree에서 기존 테스트가 기록한 SHA-256과 일치했다. 표 공통 배치·영어 줄 나눔·개체 잠금에 관한 표의 결과는 이전 검증 자료에서 인용했다. 현재 회귀의 입력은 합성 셀 메모다.

G103 창 UI, 공개 코퍼스 전체 재실행, 독립 Hancom/한글 재저장·인쇄 비교는 이번 실행 범위 밖이다.
