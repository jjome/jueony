# A037 단순 본문 표 빈 행 삭제

기준 `5fc25ea0a6cd18f0a3526c350234d4faf8925bfa`, 전용 ref `codex/a037-empty-row-5fc25ea0`.

`delete_empty_table_row`는 한 쪽에 완전히 배치된 평면 본문 표를 대상으로 한다. 표의 마지막 행은 범위에서 제외한다. 대상의 모든 문단은 문자, 제어, 주석, 번호 또는 글머리표 표시가 없어야 한다. 병합, 중첩, 캡션, 보호, 제목행 및 반복 머리행이 있는 표는 거절한다. 기존 삭제 트랜잭션을 사용하며 대상 페이지 또는 문서 페이지 수가 바뀌면 그 트랜잭션을 되돌린다. 앱은 문서 리비전을 확인하고 성공을 Undo 한 건으로 기록한다.

## 재현

Windows GNU Rust 1.93.1, LLVM MinGW, 준비 엔진 `14adbbf83c779371`과 기존 오프라인 캐시를 사용한다. 신규 링크 전 가용 물리 메모리가 2 GiB 이상인지 확인한다.

```powershell
$out = 'build/rhwp-wrap/a037-row'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$env:CARGO_PROFILE_DEV_DEBUG = '0'
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --test native_table_flow -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/flow.log"
exit $LASTEXITCODE
```

## 결과

고정 엔진의 패치 SHA-256 255개가 일치했다. `native_table_flow` 여섯 건이 통과했다. HWP와 HWPX에서 가운데 빈 행을 삭제하고 같은 형식의 사본을 재열어 한 쪽 2×2 그리드와 원래 표 주소, 위아래 Unicode 셀과 그 순서를 확인했다. Undo 한 번으로 기존 레이아웃이 돌아왔고 입력 파일의 바이트도 유지됐다.

내용 있는 행, 마지막 행, 오래된 리비전, 잘못된 주소, 제목행·반복 머리행, 캡션, 보호, 병합 및 중첩 표의 거절을 검사했다. 거절의 직렬화 바이트와 Undo 이력을 대조했다. 삭제로 페이지가 바뀌는 입력은 별도로 재현하지 않았다. 새 vendor 패치, AI 메뉴, 전송 경로는 필요하지 않았다.
