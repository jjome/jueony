# NR-14 G100 빈 본문 각주와 개체 경계

기준 `35045e6c4fad7d21a5883cfaa24563507a9c2a87`. 검증 소스 `dc73603194bdc687cdeb24d74c3eab46ff77f63a`. 로컬 ref `codex/nr14-g100-empty-35045e6c`.

빈 본문 문단에는 이동시킬 글자 오프셋이 없다. 저장 엔진과 동일하게 텍스트 좌표 이동을 생략하고 각주 슬롯, 원래 본문 소유 주소, 문서 리소스와 나머지 구역을 검사한다. 기존 G100의 고유한 `각주` 또는 `Footnote` 스타일 이름과 서식 참조 검사를 재사용한다. 빈 본문 미주 삽입은 기존대로 거절한다. [기존 G100 검증](nr-14-g100-win32-footnote-style.md)

**새 각주 삽입**은 즉시 한 번의 편집으로 기록한다. 빈 각주를 열어 편집을 취소하는 경우는 기존 **캐럿 위치의 각주 편집** 모달에서 검증한다. 셀과 글상자 등 개체가 선택된 상태에서는 본문 각주 명령을 거절한다. 개체를 포함하는 본문 문단 주소를 편집 포트로 전달해도 기존 구조 검사에서 거절한다.

## 결과

- 엔진에서 HWP·HWPX의 빈 두 번째 본문 문단을 검사했다. 한글 이름 단독과 대소문자가 섞인 영문 이름 단독으로 이동한 스타일 인덱스, 정확한 문단·글자 모양 참조, 기존 각주, 빈 본문과 복귀 주소가 저장·재열기에서 유지됐다. 체크포인트 복원 뒤 전체 인코딩 바이트를 대조했다.
- 격리 Win32에서 두 형식의 실제 빈 첫 문단에 각주를 삽입했다. 편집 모달을 취소한 뒤에도 본문 캐럿과 포커스, 삽입 리비전이 유지됐다. 중복 삽입 거절 후 한 단계 Undo로 각주가 사라졌고, Redo로 같은 주소가 복원됐다. 각주가 있거나 Undo로 제거된 파일을 각각 저장하고 다시 열었다.
- 셀과 글상자가 활성인 실제 창에서 **새 각주 삽입**을 실행해 입력이 거절됐는지 확인했다. 표·행·열과 개체 선택은 유지됐고 문서 리비전과 원본 파일, Undo 상태가 보존됐다. 편집 포트에 직접 전달한 복합 본문 소유 주소도 거절됐다.

엔진 4개와 Win32 9개가 통과했다. 셀·개체 경계는 정확한 주소를 확인하는 개별 재실행도 통과했다. 최종 로그는 `build/rhwp-wrap/g100-empty/`의 `*-verified.log` 및 `*-final.log`다.

## 재현

Windows GNU Rust 1.93.1 및 준비 엔진 `51a97fdb577378f1`, 격리 worktree와 시험 프로필을 사용했다.

```powershell
$out = 'build/rhwp-wrap/g100-empty'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'profile/roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'profile/local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$common = '--offline','--locked','--jobs','2','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target'
cargo test @common --manifest-path engine/rhwp-wrap/Cargo.toml --lib rhwp::notes::tests -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/engine-notes-verified.log"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
foreach ($filter in 'window_footnote_test','win32_menu_ids_match_only_genuine_menu_commands') {
    cargo test @common --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native $filter -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/$filter-verified.log"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
$filter = 'native_add_footnote_rejects_cell_and_object_owners_in_both_formats'
cargo test @common --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native $filter -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/$filter-final.log"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
```

셀·복합 개체는 삽입 거절 경계를 검사했다. 독립 한글 앱과 물리 키보드·IME는 `NOT_RUN`이다.
