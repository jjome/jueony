# NR-18 N016 Win32 본문 누름틀 선택 복원

기준 커밋은 `4da304fdde12b57c26363e1d490f3ef8b18be66f`이며 작업 브랜치는 `codex/nr18-n016-input-field-4da304fd`이다.
검증 소스 커밋은 `ce278bf6131633aec70e572582d86a618a17be87`이다.

기존 누름틀 값 편집 메뉴에서 단순 본문 누름틀의 선택 방향과 캐럿을 복원한다. 업무, 정규 파일 경로, 저장된 파일의 내용 지문, 구역·문단·컨트롤·필드 ID, 필드 바이트 범위와 현재 값의 지문이 모두 일치해야 한다. 값은 지문만 저장한다. 각주·미주와 같은 저장 절차를 쓰고 누름틀의 종류와 전용 상태 파일 `.input-field.json`으로 구분한다. 보기 상태는 문서 편집이나 Undo 기록을 만들지 않는다.

## 검수 경계

- HWP·HWPX 각각 합성 문자열 `가😀나다`로 전체 선택, 부분 선택, 역방향 선택, 접힌 캐럿을 검사한다. 격리 Win32 창을 닫고 새 테스트 프로세스에서 기존 편집 메뉴를 호출한다. 모달 취소 후 원래 누름틀, 본문 포커스, 원본 바이트를 비교한다.
- 같은 내용의 다른 파일, 같은 파일의 다른 업무, 같은 경로에 교체된 같은 길이의 값, 본문에서 누름틀 바깥의 캐럿, 빈 값의 복원을 거절하는지 검사한다.
- 겹친 범위와 틀린 필드 ID는 두 형식을 읽은 엔진에서 검사한다. 기존 누름틀 값 변경·취소·Undo/Redo 및 각주·미주·머리말의 재시작 선택 검사를 회귀로 실행한다.

복합 셀·중첩 누름틀, 외부 한글 앱과 물리 키보드·IME는 미실행이다.

격리 Win32 순차 실행에서 누름틀 3개, 각주·미주 2개, 머리말·꼬리말 1개가 통과했다. 필드 엔진 단위 검사 2개도 통과했다. 최종 로그는 아래 재현 명령의 `*-verified.log` 네 파일이다.

## 재현

Windows GNU Rust 1.93.1, 준비 엔진 `51a97fdb577378f1`, 기존 로컬 Cargo 캐시를 사용한다. 임시 업무 프로필과 합성 HWP·HWPX 파일을 생성한다.

```powershell
$out = 'build/rhwp-wrap/n016-input-field'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'profile/roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'profile/local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$common = '--offline','--locked','--jobs','2','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target'
foreach ($filter in @('window_input_field_test','view_win32_preserves','story_selection_restarts_with_original_owner')) {
    cargo test @common --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native $filter -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/$filter-verified.log"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
cargo test @common --manifest-path engine/rhwp-wrap/Cargo.toml --lib rhwp::fields::tests -- --nocapture 2>&1 | Tee-Object "$out/rhwp-fields-verified.log"
exit $LASTEXITCODE
```
