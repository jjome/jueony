# N005 수동 표 셀 1×3 분할

기준은 `d82c1f1636730c830cfc631759e42d6b443659d2`이며 전용 로컬 브랜치는 `codex/n005-win32-third-d82c1f16`이다.
구현과 UI 회귀 검사 커밋은 `cb7f752a72480bddc762a1611f84682d3f9b0d39`이다.

Win32 표 메뉴의 셀 행·열 분할에서 `1x2`, `1x3`, `2x1`, `2x2`를 명시적으로 입력할 수 있다. 사용자가 대화상자를 열 때 탭과 문서 리비전, 정확한 셀 위치를 캡처한다. 적용 시 기존 HWPX 분할 엔진이 치수와 표 구조를 검사한다. A051의 OpenAI 메뉴가 허용하는 조합은 `1x2`, `2x1`, `2x2`이다.

## 오프라인 재현

기존 Windows GNU Rust 1.93.1 및 LLVM MinGW 도구와 오프라인 캐시를 사용한다. 준비 매니페스트 `build/rhwp-wrap/pinned-rhwp/.jueony-prepared.json`의 source ID는 `51a97fdb577378f1`이다.

```powershell
$out = 'build/rhwp-wrap/n005-win32-third'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$argsCommon = '--offline','--locked','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target'
cargo test @argsCommon --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native native_a051_subdivision_menu -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/manual.log"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
cargo test @argsCommon --test native_cell_subdivision -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/domain.log"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
cargo test @argsCommon --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native native_openai_a051_subdivision_release_menu -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/agent-regression.log"
exit $LASTEXITCODE
```

## 관측 결과

- `manual.log`의 Win32 검사 1건이 통과했다. 네 조합 모두 메뉴를 통해 적용하고 포커스가 원래 창으로 돌아옴을 확인했다. HWPX 저장 후 재열기에서 원래 Unicode 텍스트와 표 외곽을 확인했고 1×3 셋의 합계 폭은 원래 셀 폭과 같았다. 셀 이동과 리비전 변경, 입력 취소, 지원하지 않는 `3x1`, zone 및 HWP의 거절 경로를 검사했다. Undo 한 번으로 원래 네 셀로 돌아갔으며 두 번째 Undo는 리비전을 바꾸지 않았다.
- `agent-regression.log`의 기존 OpenAI A051 모의 Win32 검사 1건이 통과했다. 동일한 테스트 실행 파일에서 이 필터를 단독 실행했다.
- `domain.log`의 문서 검사 1건이 통과했다. 네 조합을 저장하고 재열어 이웃 셀 외곽, 원래 글자 굵기와 크기, 새 셀의 빈 값, 1×3의 높이와 폭 배분을 확인했다. 정확하지 않은 소유 주소와 오래된 리비전을 거절했다. 최소 치수 미달, zone 포함, HWP를 거절할 때 Undo 이력이 만들어지지 않았다.

범위 밖의 조합은 `3x1`과 일반 N×M이다. 외부 한글 앱, 물리 입력 장치 및 실 OpenAI 서버는 미실행이다.
