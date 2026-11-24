# NR-14 N016 Win32 단순 본문 미주 선택 복원

기준 `24369ef1aa57756f4ab68792768e7095e7071950`. 검증 소스 `9fb2b0c867f06260c31132812c898c588838e2de`. 로컬 ref `codex/nr14-n016-endnote-24369ef1`.

단순한 본문 미주의 첫 문단을 편집 모달에서 다시 열 때 선택 범위와 캐럿을 복원한다. 업무 ID, 정규 파일 경로와 저장 파일의 내용 지문, 정확한 구역·본문 문단·컨트롤·미주 마커 위치를 확인한다. 상태 기록은 저장된 파일의 활성 본문 캐럿과 단순한 소유자에 한정한다.

각주와 미주의 보기 상태를 각각 `.footnote.json`과 `.endnote.json`에 저장한다. 기존 각주 파일을 읽을 수 있으며 미주 파일에는 종류가 명시된다. 상태 파일을 서로 바꿔 넣는 경우도 거절한다. 본문과 누름틀은 기존 경로를 사용한다.

## 결과

격리 Win32 창을 실제로 닫고 자식 프로세스에서 HWP·HWPX를 재열었다. HWP의 역방향 선택과 HWPX의 접힌 캐럿이 원래 업무·파일에서 복원됐다. 같은 파일의 별도 본문 문단에 있는 각주 선택은 미주와 독립적으로 복원됐다. 원래 소유 주소와 모달 취소 뒤 본문 위치·포커스가 유지됐다.

바이트가 같은 다른 경로와 같은 파일을 여는 다른 업무에서 저장한 미주 선택을 가져오지 않았다. 별도의 누름틀 문서도 두 형식에서 실제 편집 모달을 열고 취소했다. 누름틀 값·범위와 원본 바이트를 보존했고 선택은 해당 누름틀의 텍스트 길이 안에 있었다. 재시작 전후 미주·각주 원본 바이트를 대조했다.

저장소 단위 검사에서 미주와 각주의 종류를 바꾸거나 저장 파일의 내용 지문이 다를 때 복원을 거절했다. 혼합 주석 소유자도 거절됐고, 각주 기존 저장소와 업무 경계 회귀를 확인했다.

Win32 묶음 10개와 저장소 단위 검사 2개가 통과했다. 최종 로그는 `build/rhwp-wrap/n016-endnote/window_footnote_test-verified.log`와 `note-view-store.log`에 있다.

## 재현

Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`을 사용했다. 시험에서 임시 업무 프로필과 합성 파일만 열며 Win32 창을 닫은 후 자식 프로세스에서 같은 파일을 재연다.

```powershell
$out = 'build/rhwp-wrap/n016-endnote'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'profile/roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'profile/local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$common = '--offline','--locked','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target','--features','native-isolated-desktop-tests,model-loopback-tests'
cargo test @common --lib footnote_view::tests -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/note-view-store.log"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
cargo test @common --bin jueony-editor-native window_footnote_test -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/window_footnote_test-verified.log"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
```

표 셀·중첩·여러 문단 미주, 독립 한글 앱과 물리 키보드·IME는 이번 복원 검증 범위 밖이다.
