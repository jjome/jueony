# NR-17 G071 겹침 금지 후속 표의 저장 원점

고정 기준은 `772b110387a5c769f6a4b2cc5b5c821d76ad6f66`이다. [93번 비교 기록](../../93-storage-table-and-memo-ownership.md)은 앞 표가 실제로 소비한 문단 흐름 안으로 후속 표의 저장 원점이 돌아가는 경우를 기록한다. 당시 HWP 두 표 사례에서 후속 표 Y는 편집 직후 242px, 저장 재열기 후 178.7px였다. 기존 패치가 같은 흐름에서 앞서 방출된 개체 전용 표의 점유 범위를 증거로 사용한다.

준비 엔진 `51a97fdb577378f1`은 base `1a76570e833917d15817415a53c09ad61ab3203f`와 패치 254개를 대조했다. `following-table-flow-owner.patch`의 SHA-256은 `251cb5ee2d06a1a78732d7c01839bf4bf596a5376ce5af8637b50d8c0633f897`다. 누적 패치가 같은 코드를 바꿔 역사적 패치 단독 역적용 검사는 맞지 않았다. 준비 매니페스트와 최종 `renderer/typeset/table/block/entry.rs`의 점유 흐름 판정으로 확인했다. 원점 보정 코드와 패치 집합은 그대로 사용했다.

시료는 이전의 합성 생성기 `verify-following-table-engine.mjs`가 만든 `file-preservation-2026-10-17/overlap-native`의 HWP 출력이다. 생성기는 3×2 선행 표와 2×2 후속 표를 만들며, 긴 사례의 선행 표에 반복 텍스트를 넣는다. 표의 겹침 허용 설정은 이 두 사례에서 사용하지 않는다.

| 시료 | SHA-256 |
| --- | --- |
| `g071-following-two.hwp` | `24a67d97f6d0a05fda6530afcba781d5114b19c76d30726d2637ffd1f3b25eb6` |
| `g071-following-long.hwp` | `afac22c9e279e66dbb1b398563b155b7d70077d93cadcea5389eb44da33a2c79` |

회귀는 합성 원본과 동일 바이트의 작업 사본을 만든다. 작업 사본을 제품의 파일 포트로 열어 선행 표 셀을 편집한 뒤 일반 저장과 별도 편집기 재열기를 두 차례 수행한다. 쪽 수, 앞뒤 표와 셀의 위치·내용, 페이지 텍스트, 원본 해시를 대조한다.

| 시료 | 편집 후 선행 표 끝 · 후속 표 Y (DIP) | 반복 저장 후 구조 SHA-256 |
| --- | --- | --- |
| 두 표 | 290.4375 · 298.0 | `b48245f9b29e6b2a92a93925c443795cb090bcc29d1102601cc93915eeddb508` |
| 긴 선행 표 | 548.0625 · 555.625 | `129fc722064aeb92b241b0124730eb9211508223c8b619e44a98ba2be4c6287b` |

두 경우 모두 선행 표가 커지자 후속 표가 그 아래로 이동했다. 같은 한 쪽에 표 두 개가 유지됐고 두 차례 재열기 구조가 편집 직후 구조와 일치했다. 저장 전 작업 파일과 별도 원본의 바이트가 시료와 같았다. 별도 원본은 두 차례 저장 후에도 일치했다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/g071/target --test native_multipage_storage -- --nocapture
```

`TEMP`와 `TMP`는 worktree의 `build/g071/profiles`를 가리켰다. Windows GNU 제품 표적 7건이 통과했다. 엔진 검증과 제품 출력 해시는 `build/g071/engine.log`와 `build/g071/product.log`에 있다. 신규 G071 회귀는 네이티브 편집·파일 포트를 사용했다. Win32 메뉴·포커스, 독립 한글 재저장, 여러 쪽에 걸친 G071 후속 표와 겹침 허용 변형은 이 사례에서 미실행이다.
