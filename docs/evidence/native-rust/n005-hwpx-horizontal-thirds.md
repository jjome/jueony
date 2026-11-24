# N005 HWPX 비병합 셀 1×3 분할

기준 `7e4d7172b84880241aa77e557a9b15931da4fb21`, 로컬 ref `codex/n005-wide-third-7e4d7172`.
검증 소스 `5940002ea82f2a1b11c95bde021230fd044da03b`.

래퍼와 네이티브 편집 API의 기존 보존 조건에서 1×3을 허용한다. 한 쪽 평면 HWPX의 단일 표만 대상으로 하며 첫 조각에 Unicode 원문과 서식을 유지한다. 나머지 두 조각은 비우고 폭 나눗셈의 나머지는 첫 조각에 둔다. 이웃 셀은 원래 외곽을 유지한 채 span을 늘린다. 기존 Win32 메뉴와 Agent의 조합 제한은 그대로다.

## 재현

준비 엔진 `51a97fdb577378f1`, Windows GNU Rust 1.93.1 및 기존 오프라인 캐시를 사용한다.

```powershell
$out = 'build/rhwp-wrap/n005-wide-third'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --test native_cell_subdivision -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/domain.log"
exit $LASTEXITCODE
```

3×1과 일반 N×M, 외부 한글 앱 및 직접 UI 실행은 이번 범위 밖이다.

Windows 통합 검사 1건이 통과했다. 1×3 HWPX 사본을 재열어 세 조각의 폭과 높이, 외곽과 이웃 직사각형, 원래 굵기·크기와 Unicode, 빈 조각을 확인했다. 원본 파일 바이트와 한 Undo를 확인했고 1×2·2×1·2×2 회귀도 통과했다. HWP, 관측된 비어 있지 않은 zone, 최소 높이 미달은 거절됐으며 Undo 이력이 생기지 않았다.
