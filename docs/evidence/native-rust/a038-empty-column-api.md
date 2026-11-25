# A038 단순 본문 표 빈 열 삭제

기준 `24074cf9477eed33a3b8a0b8c3dfc401b25eedb1`, 전용 ref `codex/a038-empty-column-24074cf9`.

`delete_empty_table_column`은 기존 수동 열 삭제 트랜잭션과 A037의 빈 문단 판정 및 페이지 검사를 사용한다. 단순 평면 본문 표에서 실제로 빈 셀만 있는 마지막 열보다 앞의 열을 대상으로 한다. 기존 방식대로 우측 생존 열의 주소를 한 열 당기며, 나머지 열의 너비 및 셀 내용·서식을 유지한다. 병합, 캡션, 보호, 중첩, 행 분할이나 반복 제목행, 잘못된 주소와 오래된 리비전은 거절한다.

## 재현

Windows GNU Rust 1.93.1, LLVM MinGW, 준비 엔진 `14adbbf83c779371` 및 기존 오프라인 캐시를 사용한다. 새 링크 전 가용 물리 메모리가 2 GiB 이상인지 확인한다.

```powershell
$out = 'build/rhwp-wrap/a038-column'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$env:CARGO_PROFILE_DEV_DEBUG = '0'
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --test native_table_flow -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/flow-final.log"
exit $LASTEXITCODE
```

## 결과

패치 SHA-256 255개가 일치했다. 가용 메모리 4,992,264 KiB에서 최종 검사를 시작했고 `native_table_flow` 7건이 통과했다. HWP와 HWPX 각각에서 가운데 빈 열을 삭제한 사본을 재열어 한 쪽의 2×2 그리드, 원래 표 주소, 인접 Unicode 셀과 이동한 열 주소를 확인했다. 생존 셀 폭·높이·세로 위치는 렌더링 좌표를 HWPUNIT로 환산해 정확히 대조했다. 한 번의 Undo로 원래 레이아웃을 복원했고 원본 파일 바이트는 유지됐다.

내용 있는 열, 마지막 열, 오래된 리비전과 잘못된 주소, 보호·병합·중첩·캡션 표, 행 분할과 반복 제목행이 함께 설정된 표는 거절됐다. 실패 후 원본 또는 직렬화 바이트 및 Undo 이력을 대조했다. 실제 편집으로 페이지가 바뀌는 A038 별도 입력은 재현하지 않았다. AI 메뉴, 외부 한글 앱 및 새 vendor 패치는 이번 범위 밖이다.
