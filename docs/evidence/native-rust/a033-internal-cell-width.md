# A033 내부 승인 선행 검사 · 열 너비

기준 `5989e4a6b7e62f1a2c11d29a2b729e180f91de97`, 전용 ref `codex/a033-cell-format-5989e4a6`.
구현과 검사 커밋 `13e16ba4b4537e4a6d9cdb5c9b3267e9a48f5ff9`.

앱이 한 쪽의 단일 평면 2×2 본문 표에서 지정한 셀과 열 너비를 받는다. 검토는 열의 두 셀이 영향을 받는다고 표시한다. 기존 크기 엔진에 선택 셀의 현재 높이를 전달하며, 사본의 크기 검사에서 모든 행 높이와 다른 열의 너비가 같아야 한다. 페이지와 셀 주소, 편집기, 문서 버전, 원본 파일 및 내용 지문은 기존 승인 보호 계약으로 고정한다. 사본은 같은 형식으로 저장하고 별도 편집기에서 재열어 확인한 뒤에만 승인 가능한 값을 제공한다. 승인 적용 직전에는 주소와 버전을 다시 확인한다.

Provider 연결과 기존 표 메뉴 노출은 이번 범위 밖이다. 열 너비 한 속성의 합성 경로이며 행 높이 자체, 병합·중첩·복합 표와 외부 한글 앱은 별도 범위다.

## 재현

Windows Rust 1.93.1 GNU 및 기존 오프라인 캐시를 사용했다. 준비 엔진 매니페스트 `build/rhwp-wrap/pinned-rhwp/.jueony-prepared.json`의 source ID는 `51a97fdb577378f1`이다. `engine/patches`의 SHA-256을 비교해 254개가 모두 일치했다.

```powershell
$out = 'build/rhwp-wrap/a033-cell-width'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$env:CARGO_PROFILE_DEV_DEBUG = '0'
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --bin jueony-editor-native a033_cell_width_approval -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/approval.log"
exit $LASTEXITCODE
```

## 관측 결과

`approval.log`의 `a033_cell_width_approval` 1건이 통과했다. 합성 HWP와 HWPX에서 첫 열을 500 HWPUNIT 늘리고 각각 같은 형식의 디스크 사본을 재열었다. 네 셀을 판독해 모든 행 높이와 오른쪽 열 너비를 대조했다. 오른쪽 셀에 남은 글자의 렌더링 속성을 위치 이동분을 제외하고 비교했고 왼쪽 셀의 한글과 이모지를 확인했다. 취소, 틀린 셀과 문단 주소, 다른 편집기, 오래된 리비전과 너무 작은 너비를 검사했다. 성공은 리비전 1회와 Undo 1회였고 Undo 뒤 페이지 레이아웃과 원본 파일 바이트를 확인했다. 검증은 내부 합성 승인 호출로 실행했다.
