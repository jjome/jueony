# NR-17 G106 통째 표의 양수 원점 저장 검증

기준 `b0c6bd354d7cafa2a095927a8505db968a36aeb2`. Windows GNU Rust 1.93.1의 준비 엔진 `51a97fdb577378f1`과 G105 래퍼 캐시를 재사용했다. `git diff --exit-code fc9a53c9..b0c6bd35 -- engine/rhwp-wrap/src engine/patches scripts/Build-DocumentEngine.ps1 scripts/build-document-engine-wsl.sh`가 통과했다.

입력은 기존 `jueony-review-cross-format-table-layout-20261122-r4/evidence/file-preservation-2026-10-17`의 합성 HWP다. `overlap-positive-native`의 일곱 건은 기존 `result.json`의 `savedSha256`과 대조한 뒤 복사했다. 각 입력을 일반 HWP 인코딩으로 저장·재열기하고, 첫 사본에서 한 번 더 반복했다. 두 라운드 모두 원본과 사본의 전체 바이트가 일치했다. 원본 파일과 표 셀 원문도 유지됐다.

| 준비 사례 | 후속 host 첫 LINE_SEG vpos (HWPUNIT) | 표 자체 명시 세로 오프셋 (HWPUNIT) | 렌더 표 Y (DIP) |
| --- | ---: | ---: | ---: |
| `overlap-native/hwp-two.hwp` | 7947 | 0 | 234.00 |
| `overlap-native/hwp-offset.hwp` | 7947 | +1000 | 243.56 |
| `overlap-positive-native` 본문 4건·캡션 3건과 추가 캐시 대조 2건 | 8000·9000·10500·15000 | 0 | 234.00 |

두 표는 전 사례에서 실제 첫 쪽에 각각 한 번씩 나타났으며, 소유자는 구역 0의 문단 1·2와 각 컨트롤 0이었다. 통째 표(`PageBreak=None`)와 문단 기준 앵커(`Para`)가 유지됐다. 양수 host 캐시가 달라도 실제 후속 흐름은 234.00 DIP였고, 명시 오프셋이 있는 사례에서는 기준보다 9.56 DIP 아래의 프레임 전체가 유지됐다. 저장된 host 캐시와 명시 오프셋은 어떤 사례에서도 0으로 바뀌지 않았다. 시료의 `allow_overlap`은 앞 표 `false`, 뒤 표 `true`다. 뒤 표의 `allow_overlap=false` 조합과 편집 직후 최초 저장, HWPX 교차 저장, 실제 Win32 저장 대화상자는 이번에 검증하지 않았다.

`hwp-offset.hwp`와 두 사본의 SHA-256은 `f713bd43cd80a577c28ec5988fdfc40b438ef2347eeba04feec6293357215dda`다. `hwp-two.hwp`는 `24a67d97f6d0a05fda6530afcba781d5114b19c76d30726d2637ffd1f3b25eb6`이다.

```powershell
$o = (Resolve-Path 'build/rhwp-wrap/nr17-g106-b0').Path
$env:G106_OUTPUT = $o
$env:G106_CORPUS = "$o/corpus"   # SHA를 대조한 기존 캐시 시료 7건
& "$o/probe.exe"
$env:G106_CORPUS = "$o/explicit" # 기존 명시 오프셋·0 대조와 추가 캐시 시료 2건
& "$o/probe.exe"
git diff --check
```

두 실행 모두 종료 코드 0. 같은 worktree의 `probe.rs`가 준비 엔진 렌더 트리의 쪽·표 프레임과 원시 표 속성을 읽고 래퍼로 사본을 저장한다. `g106.log` SHA-256은 `48952de6aa829a2cb8c9f0497e357b823861ee9e9f7e2cdadc9852723f15a02d`, `explicit-final.log`는 `546728eb880ca00befcfc7f36deb10ca9bccb3bbdb425b6fc5ab295df61e8951`이다. 이 범위에서 제품 소스나 엔진을 변경할 근거는 발견되지 않았다.
