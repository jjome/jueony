# G098 세로 병합 행 높이 Win32 재검증

기준 `0c823211702f47d19d537be734ed21b6db34f4ae`, 전용 ref `codex/g098-vertical-0c823211`. 기존 [G098 Win32 근거](nr-12-g098-vertical-win32-menu.md)의 합성 2×2 HWP/HWPX를 사용한다.

기존 수동 메뉴는 같은 2×2 세로 병합 경계의 아래 행 삭제를 HWP·HWPX에서 지원하고, 중간 행 추가는 HWPX에서 지원한다. HWP 행 추가는 기존 포트가 거절한다. 사본에서는 표 전체 높이와 생존 셀 높이, HWPX 추가 뒤 병합 셀과 독립 행 높이 합을 대조한다. 불일치 표는 기존 합성 파일의 개체 높이만 4,900 HWPUNIT로 바꾸고 병합 셀 높이 4,800 HWPUNIT는 유지한 입력을 사용한다.

## 재현

Windows GNU Rust 1.93.1, LLVM MinGW, 준비 엔진 `2d33cc40da36477e`의 256패치와 기존 오프라인 캐시를 사용한다. 신규 링크는 가용 물리 메모리 2 GiB 이상에서 시작한다.

```powershell
$out = 'build/rhwp-wrap/g098-vertical-0c823211'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$env:CARGO_PROFILE_DEV_DEBUG = '0'
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests native_g098_vertical_rows_dispatch_and_round_trip -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/vertical-verified.log"
exit $LASTEXITCODE
```

## 결과

엔진 패치 SHA-256 256개가 일치했다. 가용 메모리 4,766,624 KiB에서 시작한 격리 Win32 표적 한 건이 통과했다. HWPX 추가 후 병합 셀 높이는 독립 행의 2,000 + 2,800 + 2,800과 같은 7,600 HWPUNIT였다. 양형식 삭제 후 기존 병합은 한 행으로 축소됐고 생존 셀과 표 높이는 각각 2,000 HWPUNIT였다. Ctrl+Z/Y 후 일반·병합 셀 배치, 같은 형식 사본 재열기와 원본 파일 바이트를 대조했다. HWP 추가와 불일치 입력의 추가·삭제가 거절됐으며, 불일치 입력은 레이아웃과 리비전 및 Undo 이력도 유지됐다.

변경은 테스트와 근거에 한정했다. 외부 한글 앱은 미실행이다.
