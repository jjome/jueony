# NR-04 G110 렌더 트리 본문 줄 범위

공용 기준 비교는 b963d34509b5d4782bafcffde2ad16dba12d8ad5다. 제품 후보는 이전 G110 성능 후보 b918883781b1886f1e6f2a154fdae4986e3b5246의 독립 브랜치에 유지한다. 고정 rhwp 코어를 변경하지 않았다.

공개 캐시 조회로 페이지 렌더 트리를 한 번 얻는다. 화면의 Page → Body → 단일 Column → TextLine → TextRun 경로만 조사한다. 줄·런의 구역과 문단 주소, 연속 스칼라와 정확한 UTF-8 원문, 줄 순서와 x 위치, 본문·종이 클립 안의 글자 상자를 확인한다. 바탕쪽, 표·캡션·셀, 머리말·꼬리말·각주·글상자 가지를 따라가지 않는다. 혼합된 소유 정보, 회전·세로·겹침·표시 문자열 치환, 잘린 런, 제어 문자와 128 KiB가 넘는 원문을 거절한다. 다음 표시 줄이 다른 쪽에 있는 자동 줄바꿈 경계도 이번 계약 밖이다.

독립 래퍼 시험에서 두 형식 모두 동일한 둘째 줄의 좌우 hit-test와 렌더 트리 원문 범위가 143..286으로 일치했다. 스칼라별 캐럿 y 전환에서 추정한 양끝은 146..289로 한 글자씩 늦었다. 표시된 줄의 첫 글자부터 마지막 글자 직후까지는 143..286이다. UTF-8 중간 바이트, 잘린 바디, 동일 태그를 갖는 각주 가지를 거절했다.

## 재현

Windows GNU Rust 1.93.1·LLVM-MinGW, 고정 256패치 엔진 2d33cc40da36477e 및 동일 오프라인 캐시를 사용한다. 아래 명령에서 g110-line-env.ps1은 같은 작업트리 build/n010에 있는 기존 격리 환경 스크립트다.

```powershell
. ./build/n010/g110-line-env.ps1
cargo test --release --locked --offline -j 1 --config profile.release.opt-level=0 `
    --manifest-path engine/rhwp-wrap/Cargo.toml --target $t --target-dir "$d/target" `
    --lib body_line_range_owns_exact_visible_wrapped_bytes -- --nocapture
cargo test @common --bin jueony-editor-native --no-run
```

격리 native 실행 파일에서는 native_g110_shift_line_edges_preserve_body_selection_and_sources에 --test-threads=1 --nocapture를 사용한다. 앞선 5쪽 시료의 예상 경계를 본문 양끝 hit-test로 산출한다. 각 방향 12회의 동기 키 처리를 측정하고 캐럿 재배치와 페인트 시간은 제외한다.

## 실제 Windows 결과

래퍼 단위 표적 1건과 격리 Win32 표적 1건이 각각 통과했다. #17 종료 확인 뒤 가용 4,426 MiB에서 native 링크를 한 번 시작했다. 동일 HWP/HWPX 5쪽 문서의 첫 쪽 둘째 줄에서 143..286을 정확히 선택했다. 각 형식의 첫째·둘째 쪽 소유자, 기존 앵커, 순·역방향, 모달·TSF·표 셀·원본 바이트와 Undo를 같은 Win32 표적에서 확인했다.

| 형식과 키 | 이전 이분 탐색 중앙값 / 최대 | 렌더 트리 중앙값 / 최대 |
| --- | ---: | ---: |
| HWP Home | 88.307 / 95.377 ms | 0.611 / 0.970 ms |
| HWP End | 83.732 / 87.364 ms | 0.513 / 0.827 ms |
| HWPX Home | 82.357 / 117.190 ms | 0.549 / 0.959 ms |
| HWPX End | 122.079 / 136.441 ms | 0.622 / 0.801 ms |

동일 입력의 처리 비용 비교다. 이전 쪽 좌표 추정은 146..289, 새로 증명한 표시 줄 범위는 143..286이었다. 한 바이트 위치가 두 줄 경계를 공유하면 래퍼는 반열린 원문 범위의 다음 줄로 귀속한다. 편집기의 실제 캐럿 픽셀 좌표는 기존 캐럿 조회를 사용한다. 경계에서 연속해서 키를 누르는 시각적 affinity나 픽셀 캡처는 별도 검증하지 않았다. 기존 F3·Ctrl+T 등 별도 회귀와 공용 기준 위 통합 빌드도 이 후보에서 미실행이다.

| 원본 로그 | SHA-256 |
| --- | --- |
| g110-tree-memory.log | 82fdf0d3713b18b2ae1f3bcd12a0c647a7a3d0512e5e33ef97727e3be6b5fb8f |
| g110-tree-native-binary.log | 39f6834e46f5ef95423308cce6033a7a48c0d3d968d3874f1df1cea011536000 |
| g110-tree-native-build.log | 64cc3055131939db15c5dd13656291ccf673a1b7a0730f78ff14e9b96fe3e61d |
| g110-tree-native-memory.log | 5828569fab301eed5a7540d42c3a11a0bad14e6aa808dc61daec6df3c386bdba |
| g110-tree-native-native_g110_shift_line_edges_preserve_body_selection_and_sources.log | 7d31fcdb8d3da19713e2d402e44d44686492b238cb9002c5957130728be59812 |
| g110-tree-wrapper-caret-mismatch.log | f3f05e6f414b7ba82e1d35e49063d5f9987400efbb48327e97b167619bb2e259 |
| g110-tree-wrapper-first.log | 5efaa11d698e75b965f7b60dbdf88a4d4b709a2870dce0ad008eb0ea7e32f51e |
| g110-tree-wrapper.log | 452ad5b0f5aac64d00449a6d39859d82284d23e989ee0acaaecfb49521c028d7 |
