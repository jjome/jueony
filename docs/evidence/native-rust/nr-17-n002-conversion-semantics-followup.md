# NR-17 N002 변환 시 잠금·영어 줄 나눔·표 셀 메모·배치

기준 커밋은 `04aab35521a0d90daa69c49c2e2b9a48471ba3d6`이다. [이전 네 가지 차이 기록](../../100-storage-conversion-and-overlap.md)과 구현 `0003af4f`의 시나리오를 사용했다. 준비 엔진 `51a97fdb577378f1`은 고정 원본 `1a76570e833917d15817415a53c09ad61ab3203f`과 해시가 일치하는 패치 254개로 구성된다. `conversion-semantic-storage.patch`의 SHA-256은 `65f3e6e87bb1030f2e565cfd96d36b85dc4065de8fb3615a2db24a9d4121a092`다.

공개 편집본 네 개는 [이전 공개 변환 회귀](nr-17-n002-public-field-conversion.md)의 로컬 캐시와 고정 입력 해시를 재사용했다. 현재 CLI·도메인에서 MCST HWP와 python-hwpx-0은 허용돼 각각 15쪽과 1쪽으로 재열렸다. python-hwpx-1의 메모 및 python-hwpx-3의 누름틀은 `ContentLoss`로 거절됐다. 원본과 기존 대상은 유지됐으며 거절된 새 HWP 경로는 생성되지 않았다.

합성 바탕은 저장소의 `g073-asymmetric-outer.hwpx`이며 SHA-256은 `4cf35b948425b1fe704b8c8414fddc4ecc6261e905da9a0ce038bce4ac02a1ef`이다. 테스트에서 이 파일의 XML만 바꾸고 실제 파일 포트로 HWPX→HWP→HWPX를 실행한다. ZIP/XML 판독으로 영어 줄 나눔 토큰, 표 개체의 잠금과 배치 속성, 표 셀 메모의 계층·좌표·작성자·본문을 검증한다. 페이지 레이아웃 지문은 별도 편집기에서 형식별로 재열어 대조한다.

| 합성 사례 | 검증 내용 |
| --- | --- |
| 개체 잠금·표 배치 | 잠금 및 해제, `flowWithText`·`allowOverlap` 네 조합 모두 왕복 보존 |
| 영어 줄 나눔 | `KEEP_WORD`, `HYPHENATION`, `BREAK_WORD` 토큰 왕복 보존. 짧은 영문 제목에서 세 설정 모두 같은 1쪽 배치를 관측했다. |
| 표 셀 메모 | `Command`와 `Number`를 가진 메모의 (0, 0) 셀 소유, 작성자 `reviewer`, 메모 본문과 1쪽 배치 유지. HWP에서 돌아온 HWPX는 Command의 작성자를 별도 Author로도 기록했다. |
| 표 셀 메모의 별도 `Author` 파라미터 | Command의 `reviewer`와 별개로 `display reviewer`를 지정했다. HWP 변환은 도메인과 CLI 모두 `ContentLoss`, 기존 대상은 `TargetExists`였다. 원본 바이트와 파일 연결, 페이지 지문이 유지됐다. 같은 형식 HWPX 사본은 ZIP 바이트가 달랐고 XML의 두 작성자 값, 셀 소유, 메모 본문과 페이지 지문은 보존됐다. |

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
$env:JUEONY_N002_CORPUS = '<original-local-project>/build/tenth-public-corpus-complete-236'
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/g070/target --test native_public_conversion -- --include-ignored --nocapture
```

기존 격리 worktree의 Cargo 타깃과 `build/n002-followup/profiles`의 `TEMP` 및 `TMP`를 사용했다. 전체 공개 코퍼스, 실제 문서의 영어 줄 분할 차이, 독립 한글의 재저장·인쇄 비교는 이번 실행 범위 밖이다.

Windows GNU 오프라인 실행은 합성 2건과 공개 편집본 1건이 모두 통과했다. 파일·배치별 지문은 `build/n002-followup/regression.log`, 준비 엔진 대조는 `build/n002-followup/engine.log`에 있다.

잠금·영어 단위·표 배치 조합의 1쪽 레이아웃 SHA-256은 `dbafa40a3c671bfc3811eb9c5ecb09180aab8cc49c194b38c4fc5bc6e33f86a3`이고 표 셀 메모의 1쪽 배치는 `c924a95a5b6ed548b5b3ff1a05bfb9a868ba7a304e73d06b7dcda217676768ed`이다. 거절 시료 입력 SHA-256은 `2d9791b6c1dc88d7719b1531d70629c6b8af71e70efd0e1e75d4a6a1a00db8f8`, 성공한 동일 형식 사본은 `cf9eb2eb3d55c5c82d5bb85020c87f2735e1b9b5a6bfff32b3cf2d634539b243`이다.
