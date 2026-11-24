# A051 네이티브 비병합 셀 격자 분할

기준은 `336f26e567ff9c9c503aa5828f59b8c91ff5f64b`이며 로컬 ref는 `codex/a051-cell-grid-336f26e5`다. 검증 소스는 `b3ab836efaa5343028a4403fac675c4522e9aaab`이다.

`Jueony::subdivide_body_cell`은 현재 문서 리비전, 정확한 루트 표·셀 주소, 지정 행과 열을 받는다. 초기 조합은 1×2, 2×1, 2×2다. 한 쪽·한 구역·한 단의 단일 HWPX 표를 대상으로 한다. 기존 엔진의 `split_cell_on_grid_native`를 래퍼에서 실행하며 원래 문단은 왼쪽 위에 두고 새 조각은 비운다.

표와 셀의 크기, 이웃 span 재배치, 원래 문단의 내용·서식과 문서 리소스를 독립적으로 대조한다. 표 외곽이 변하거나 원본 구조의 보존을 확인할 수 없으면 되돌린다. 보호 셀, 병합·중첩·캡션·영역 서식, 최소 크기 미달은 거절한다.

## 재현

Windows GNU Rust 1.93.1, 오프라인 Cargo 캐시 및 준비 엔진 `51a97fdb577378f1`을 사용했다. 표적 검사 1건이 통과했다. 세 가지 조합 각각에서 HWPX 사본을 새 엔진으로 재열어 Unicode와 굵기·크기, 빈 조각, 표 외곽과 이웃 직사각형을 확인했다. Undo 한 번으로 전체 원본 레이아웃이 복원됐으며 두 번째 Undo는 거절됐다. 원본 파일 바이트는 유지됐다. 틀린 주소, 오래된 리비전, 1×1, 관측된 비어 있지 않은 zone, 최소 높이 미달이 거절됐다.

```powershell
$out = 'build/rhwp-wrap/a051-cell-grid'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'profile/roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'profile/local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --test native_cell_subdivision -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/subdivision-verified.log"
exit $LASTEXITCODE
```

정규 Agent provider, Win32 메뉴, 여러 문단 분배, HWP 지원 및 외부 한글 앱은 이번 범위 밖이다. zone 검사는 엔진이 관측한 데이터를 사용한다. 엔진이 읽지 못하는 비정형 XML의 zone 검출은 별도로 시험하지 않았다.
