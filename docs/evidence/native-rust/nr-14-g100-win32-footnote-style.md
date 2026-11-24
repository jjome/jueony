# NR-14 G100 Win32 새 각주 스타일

기준은 `0f7f45b512b254e3895abad343a2b91b3a0384d9`이며 로컬 ref는 `codex/nr14-g100-0f7f45b5`이다. 검사한 소스 커밋은 `c6704545252a2a841908d18eca1c1c49f77830b2`이다.

Win32 **새 각주 삽입** 메뉴를 현재 본문 캐럿에서 실행한다. 이전 본문 주석 구조 편집 후보 `cc2cba0a`와 `34c5a04a`의 삽입 및 보존 검사, 기존 편집 이력 기록을 재사용했다. 각주 삽입 후에는 기존 각주 편집 메뉴로 새 각주를 열 수 있다.

고정 엔진의 기존 G100 계약은 고유한 `각주` 또는 대소문자를 구분하지 않는 영문 `Footnote` 문단 스타일의 현재 인덱스를 새 각주 문단에 기록한다. 스타일 선언의 문단·글자 모양 참조는 실제 리소스를 가리켜야 한다. 본문과 기존 각주의 직접 서식 및 리소스는 그대로 보존한다. 엔진 원본과 기존 스타일 검사 패치는 그대로 사용했다. [기존 저장 검증](../state-storage-2026-10-16/verification-summary.json)

## 검사 결과

- `relocated-style.log` 통과. HWP·HWPX에서 기본 순서에서 이동한 각주 스타일을 한글 이름 단독과 영문 이름 단독으로 찾았다. 저장 후 재열기에서 새 각주의 정확한 스타일 인덱스, 선언의 문단·글자 모양 참조 및 본문 복귀 위치를 대조했다.
- `engine-fixtures.log`, `invalid-history.log` 통과. 이름 없음·이름 변경·중복·문자 스타일·스타일 인덱스 초과·문단 참조 오류·글자 참조 오류를 두 형식에서 검사했다. 각 조합에서 전체 인코딩 바이트와 엔진 체크포인트가 보존됐고, 저장된 합성 파일 14개를 편집 계층에서 열어 실패 시 새 Undo가 생기지 않으며 기존 Undo 및 대기 중인 Redo가 보존됨을 확인했다.
- `win32-final.log` 5개와 `menu-ids.log` 1개 통과. 격리 데스크톱의 실제 Win32 메뉴에서 각주를 삽입하고 같은 위치 재삽입을 거절했다. HWP·HWPX에서 캐럿과 편집기 포커스, 저장 전 원본 파일, 정확한 각주 소유 문단, 저장·재열기 및 한 단계 Undo·Redo를 확인했다. 기존 각주·미주 편집 모달과 다음·이전 이동, 메뉴 ID 검사도 통과했다.

## 재현

Windows GNU Rust 1.93.1을 사용한다. 준비 엔진의 base는 `1a76570e833917d15817415a53c09ad61ab3203f`이며, 검사에 사용한 소스 ID는 `51a97fdb577378f1`이다. 준비된 로컬 복사본의 패치 해시를 대조한 후 기준에 포함된 `native-preview-cached-page-tree.patch`를 적용하고 역방향 검사를 했다.

```powershell
$out = 'build/rhwp-wrap/g100'
New-Item -ItemType Directory -Force $out | Out-Null
$env:JUEONY_G100_FIXTURES = Join-Path (Resolve-Path $out) 'malformed'
$env:APPDATA = Join-Path (Resolve-Path $out) 'profile/roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'profile/local'
New-Item -ItemType Directory -Force $env:JUEONY_G100_FIXTURES,$env:APPDATA,$env:LOCALAPPDATA | Out-Null
$common = '--offline','--locked','--jobs','2','--target','x86_64-pc-windows-gnu','--target-dir',"$out/target"
cargo test @common --manifest-path engine/rhwp-wrap/Cargo.toml --lib named_footnote -- --nocapture --test-threads=1
if ($LASTEXITCODE) { exit $LASTEXITCODE }
cargo test @common --manifest-path engine/rhwp-wrap/Cargo.toml --lib inserted_footnote_uses_the_named_style_after_the_index_moves -- --nocapture --test-threads=1
if ($LASTEXITCODE) { exit $LASTEXITCODE }
cargo test @common --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests,model-loopback-tests --lib invalid_footnote_styles_leave_native_undo_and_redo_intact -- --ignored --nocapture --test-threads=1
if ($LASTEXITCODE) { exit $LASTEXITCODE }
cargo test @common --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native footnote -- --nocapture --test-threads=1
if ($LASTEXITCODE) { exit $LASTEXITCODE }
cargo test @common --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native win32_menu_ids_match_only_genuine_menu_commands -- --nocapture --test-threads=1
if ($LASTEXITCODE) { exit $LASTEXITCODE }
```

로그는 `build/rhwp-wrap/g100/`에 있다. 독립 한글 앱, 물리 키보드·IME, 표 셀·복합 개체, 빈 문단은 이 단위의 검증 범위 밖이다.
