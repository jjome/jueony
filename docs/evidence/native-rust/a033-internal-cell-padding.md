# A033 셀 안 여백 내부 승인

기준 `87e666c8e7d408fb15c926f63af4493b3aa39da8`, 전용 ref `codex/a033-padding-87e666c8`. 준비 엔진 `14adbbf83c779371`, 패치 255개.

한 쪽의 단일 2×2 비병합 본문 표에서 선택한 셀의 왼쪽·오른쪽·위·아래 안 여백을 HWPUNIT로 검토한다. 표 기본값 상속 또는 셀 지정 상태를 비교에 표시한다. HWPX 사본에서 대상 여백과 전체 셀 치수를 확인하고 같은 형식으로 저장·재열기한 뒤 승인할 수 있다. 승인 적용 전에 대상, 리비전, 원본 지문을 대조한다. 기존 수동 셀 안 여백 포트의 형식 경계에 따라 HWP는 거절한다.

Windows Rust 1.93.1 GNU, LLVM MinGW, 기존 오프라인 캐시 및 폐기용 프로필에서 실행한다.

```powershell
$out = 'build/rhwp-wrap/a033-padding'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$env:CARGO_PROFILE_DEV_DEBUG = '0'
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --features native-isolated-desktop-tests --bin jueony-editor-native -- a033_cell_padding_approval a033_win32_cell_width_approval --include-ignored --nocapture --test-threads=1 2>&1 | Tee-Object "$out/approval.log"
exit $LASTEXITCODE
```

## 결과

엔진 매니페스트와 패치 SHA-256 255개가 일치했다. `approval.log`에서 내부 셀 안 여백과 기존 Win32 열 너비 회귀 두 건이 통과했다. HWPX의 1행 2열에 왼쪽 283, 오른쪽 567, 위 850, 아래 1134 HWPUNIT를 적용했다. 사본을 별도 편집기로 재열어 네 값, 나머지 세 셀의 여백, 표 기본값 및 모든 셀 치수를 대조했다. 취소, 다른 셀, 오래된 리비전, 음수, 좌우 합계가 셀 너비와 같은 값, 상한 초과를 검사했다. 한 Undo로 원래 여백이 돌아왔고 두 번째 Undo는 거절됐다.

HWP는 형식을 HWPX로 잘못 전달한 경우에도 거절됐다. 같은 HWP 원본을 재열어 레이아웃을 비교했고 Undo 이력 없이 두 형식의 원본 파일 바이트가 유지됐다. 여백 검토는 내부 합성 승인으로 실행했고 여백용 Win32 모달, 일반 provider 및 외부 한글 앱은 실행하지 않았다.
