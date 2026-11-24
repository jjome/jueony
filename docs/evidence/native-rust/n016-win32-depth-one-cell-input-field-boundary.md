# N016 Win32 깊이 1 표 셀 누름틀 소유 경계

기준은 `03e358da82632600fc8c45cd665bff10f6096fa8`이며 작업 브랜치는 `codex/n016-cell-input-field-03e358da`다.
수정과 검증 소스는 `e676eb1b7b49e2031cf3e1eb318bd86d089e164f`이다.

합성 문서는 본문 누름틀과 각주, 루트 표의 인접 두 셀을 포함한다. 두 셀에는 동일한 Unicode 값이 들어 있는 별도의 ClickHere 컨트롤을 배치한다. HWPX를 작성한 뒤 같은 문서를 HWP로 내보내 두 형식에서 같은 경계를 검사한다. 셀의 위치, 깊이 1 표, 컨트롤의 시작·끝 참조 및 셀 텍스트는 재열기 후 확인한다.

일반 셀 보기 저장 포트는 표 주소와 열을 구분한다. 두 셀의 텍스트가 같아도 단일 셀 블록은 각자의 경로에 남는다. 같은 길이의 다른 값으로 바꾼 합성 문서에서는 기존 파일 지문 검사가 이전 블록을 거절한다. 컨트롤이 있는 셀 문단은 일반 셀 텍스트 조회와 캐럿 저장에서도 거절된다.

본문 누름틀에서 출발해 셀을 누르면 이전 본문 누름틀이 계속 대상이 되는 결함을 재현했다. 텍스트 캐럿을 열 수 없는 루트 표 셀의 클릭은 해당 셀을 일반 블록으로 선택하고 본문 대상을 해제한다. 셀 보기가 활성화된 경우에는 각주·미주 편집 대상 조회도 거절한다.

Win32에서 본문 누름틀의 역방향 선택과 각주의 접힌 캐럿을 각각 저장한다. 두 셀을 실제로 클릭해 본문 누름틀 메뉴가 해당 위치를 거절하는지 확인한다. 창을 닫은 뒤 격리 새 프로세스에서 재열어 마지막 일반 셀 블록과 본문 누름틀·각주 선택을 각 위치에서 확인한다. 두 원본 바이트를 재시작 전후 비교한다.

누름틀 묶음 5개, 본문 각주·미주 재시작 2개, 표 병합/분할·채우기·Unicode 셀 편집 3개가 통과했다. 별도 CLI와 합성 시드가 필요한 G124 행정 문서 검사는 기본 실행에서 제외됐다.

## 재현

Windows GNU Rust 1.93.1, 준비 엔진 `51a97fdb577378f1`, 임시 업무 프로필을 사용한다. 준비 매니페스트의 패치 SHA-256 254개가 일치했다.

```powershell
$out = 'build/rhwp-wrap/n016-cell-input-field'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'profile/roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'profile/local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$common = '--offline','--locked','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target','--features','native-isolated-desktop-tests,model-loopback-tests','--bin','jueony-editor-native'
cargo test @common window_input_field_test -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/input-field-verified.log"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
cargo test @common view_win32_preserves -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/body-notes-regression.log"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
foreach ($filter in @('native_table_span_menus_edit_one_history_step_and_reopen_both_formats','native_table_fill_modals_cancel_and_apply_in_both_formats','table_cell_selection_edits_only_its_scoped_unicode_paragraph')) {
    cargo test @common $filter -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/$filter.log"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
```

셀 안의 누름틀 전용 값 편집과 범위 저장은 미지원이다. 복합 필드·깊은 중첩·외부 한글 앱·물리 입력은 이 검수 범위 밖이다.
