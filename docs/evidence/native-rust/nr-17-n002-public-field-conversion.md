# NR-17 N002 공개 문서 변환과 필드 매개변수

고정 기준은 `639c8fa4fdbb691f2f6c654faf7f3e419c61d0c1`이다. [공개 변환 기록](../../109-file-preservation-hancom-followup.md)에 지정된 4개 문서의 로컬 원본과 이전 합성 편집본을 읽어 검사했다. 원본과 편집본은 별도 임시 사본으로만 열었고 Git에 넣지 않았다. 준비 엔진 `51a97fdb577378f1`의 base와 패치 254개 해시를 대조했다.

기준 CLI에서 8개 입력이 모두 변환됐지만, 메모와 누름틀을 HWP로 내보낼 때 직렬화기가 파라미터 손실을 표준 오류에만 출력했다. 형식 손실 보고서는 빈 상태였다. 메모의 감지 항목은 `Prop`, `ID`, `Author`, `MemoShapeIDRef`, `CreateDateTime`이고 누름틀은 `Prop`, `Direction`이다. `rhwp-wrap`에서 HWPX 원본을 HWP로 인코딩하기 전에 해당 조건을 검사하고 기존 `ContentLoss`로 전달한다. HWP에 대응하는 `Command`와 `Number`는 허용한다. 새 엔진 패치나 준비 파일 변경은 없다.

| 이전 합성 편집 시료 | CLI·도메인 결과 | 구조 및 파일 지문 |
| --- | --- | --- |
| `mcst-bid-2026-edited.hwp` → HWPX | 허용. 15쪽 재열기 | 입력·출력 페이지 지문 `594826c40ba479f62b5d5933d587d190c4d089fae182f1a7fcee0b5cb49d49ec`. 출력 SHA-256 `95df7ccfa78f079c66499aa9e7520f924851afaae091d6e9c3ac16a58a45965d`. |
| `python-hwpx-0-edited.hwpx` → HWP | 허용. 1쪽 재열기 | 입력·출력 페이지 지문 `c42ac4ca58340b36205d5d3e6b22fe9b44d60a4954004104df449af26e76be66`. 출력 SHA-256 `9dcd28d67c579f046e3d76cdbaf2ddf04ecb8ae3b405e08123ff75a759934dc8`. |
| `python-hwpx-1-edited.hwpx` → HWP | 메모 매개변수 손실로 거절. HWPX 사본 저장·재열기 성공 | 새 HWP 없음. HWPX 사본 SHA-256 `12512039d613f7455aef135a46ce48e0bd92d6ceb8af377439551461b605ba9a`, 입력과 일치. |
| `python-hwpx-3-edited.hwpx` → HWP | 누름틀 매개변수 손실로 거절. HWPX 사본 저장·재열기 성공 | 새 HWP 없음. HWPX 사본 SHA-256 `ca8e587d81a4685dd859188b6abfa312aeae8bc85271a2c0b3609c77d0b7010f`, 입력과 일치. |

허용된 두 변환에서 페이지 지문과 CLI·도메인 출력 바이트를 확인했다. 별도 IR 대조에서 방향별 저장 잡음 제거 후 차이가 없었으며 조회 API가 집계한 필드는 두 사례 모두 0개였다. 기존 공개 문서의 독립 한글 조판 차이는 이 결과로 해소됐다고 판정하지 않는다. 원본 4개도 최종 CLI에서 같은 2허용·2거절 결과였다. 모든 CLI·도메인 시도에서 기존 대상은 `TargetExists`로 거절됐고 기존 대상 및 원본 바이트를 확인했다. 변환이 거절된 경우 도메인의 기존 파일 연결도 유지됐다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$env:JUEONY_N002_CORPUS = '<local-cache>/build/tenth-public-corpus-complete-236'
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/g068/target --test native_public_conversion -- --ignored --nocapture
cargo test --locked --offline --jobs 2 --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/g068/target --lib rhwp::fields::tests -- --nocapture
```

`TEMP`와 `TMP`는 격리 worktree의 `build/n002/profiles`를 사용했다. 필드 회귀 2건과 편집 코퍼스 CLI·도메인 1건이 통과했다. 로그는 `build/n002/fields-regression.log`, `domain-cli-verified.log`, `cli-matrix.log`(기준), `cli-matrix-final.log`(수정 후), `actual-output-ir.log`에 있다. 전체 변환 코퍼스 및 독립 한글 편집·저장과 비교는 미실행이다.
