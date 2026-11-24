# A051 Win32 지정 행·열 셀 분할

기준 `9efc550d98d41ecabf23e64c9c6795ff9807674a`, 브랜치 `codex/a051-win32-9efc550d`.
구현 `7ca4fdedf5ecafde754bad12a31cea4d68c2e880`.

표 메뉴에서 **셀을 지정한 행·열로 나누기…**를 열고 `1x2`, `2x1`, `2x2` 중 하나를 입력해 확인한다. 확인 직전 캡처한 탭과 문서 리비전, 루트 셀 주소와 캐럿을 재확인한다. HWPX가 아니거나 캡처된 셀이 달라지면 거절한다. 기존 A051 엔진이 형식, 분할 가능한 셀과 표의 범위를 검사한다. 기존 병합 셀 명령과 균등 분배의 진입점은 그대로다.

## 재현

Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1` 및 기존 오프라인 캐시를 사용한다. 다음 실행은 합성 파일과 작업트리 안의 격리 프로필을 사용한다.

```powershell
$out = 'build/rhwp-wrap/a051-win32'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$common = '--offline','--locked','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target','--features','native-isolated-desktop-tests,model-loopback-tests'
foreach ($filter in @('native_a051_subdivision_menu','win32_menu_ids_match_only_genuine_menu_commands')) {
    cargo test @common --bin jueony-editor-native $filter -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/$filter.log"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
cargo test @common --test native_cell_subdivision 2>&1 | Tee-Object "$out/native_cell_subdivision.log"
exit $LASTEXITCODE
```

Agent 전송, 외부 한글 앱, 실제 사용자 파일 및 물리 입력은 범위 밖이다.

표적 검사 3건 통과. 격리 Win32에서 실제 2×2 입력, 취소, 명시 확인, 포커스 복귀, 저장·재열기 및 한 Undo를 확인했다. 다른 셀로 이동한 뒤 적용과 오래된 리비전의 적용은 Preview에서 거절됐고, HWP 메뉴는 원본을 유지했다. 세 가지 조합은 편집 API와 HWPX 사본 검사에서 통과했다.
