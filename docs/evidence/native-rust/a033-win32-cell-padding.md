# A033 셀 안 여백 Win32 검토

기준 `356613b70f2b1fe3de8f553f2cf4c2d051c8308a`. 전용 ref `codex/a033-padding-win32-356613b7`. 고정 엔진 `14adbbf83c779371` 및 패치 255개를 사용한다.

내부 진입점은 현재 셀의 왼쪽·오른쪽·위·아래 제안 HWPUNIT를 받는다. 여백 전용 Win32 확인창에 문서명, 셀 위치, 현재 및 제안 네 방향을 표시한다. 승인 전에 탭과 셀 선택, 문서 리비전 및 원본을 다시 확인한다. 형식과 범위는 기존 내부 승인 및 수동 편집 포트의 제한을 적용한다. 외부 공급자와 신규 정규 메뉴는 후속 범위다.

## 오프라인 재현

Windows GNU Rust 1.93.1, LLVM MinGW 및 기존 Cargo 캐시를 사용한다.

```powershell
$out = 'build/rhwp-wrap/a033-padding-win32'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$env:CARGO_PROFILE_DEV_DEBUG = '0'
foreach ($property in 'padding','width') {
    cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --features native-isolated-desktop-tests --bin jueony-editor-native -- "a033_win32_cell_${property}_approval" --ignored --nocapture --test-threads=1 2>&1 | Tee-Object "$out/$property.log"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
```

## 결과

고정 엔진 패치 SHA-256 255개가 일치했다. 여백과 열 너비 Win32 표적은 독립 프로세스에서 각각 통과했다. 같은 프로세스에서 연속 실행하면 두 번째 테스트의 데스크톱 종료 검사 `CloseDesktop`이 실패해 독립 프로세스를 사용했다.

여백 모달에 파일명, 1행 1열 및 네 방향 현재·제안 HWPUNIT를 표시했다. 취소, 다른 셀, 검토 중 문서 편집, 음수·좌우 합계·상한 초과와 HWP를 거절했다. 승인한 HWPX 사본을 재열어 네 값, 이웃 셀 여백·표 기본값과 전체 셀 치수 및 텍스트를 확인했다. 한 Undo로 레이아웃을 복원했고 두 번째 Undo는 리비전을 바꾸지 않았다. 합성 HWP·HWPX 원본 바이트도 유지됐다.
