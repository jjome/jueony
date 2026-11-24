# NR-14 · NR-10 G024 Win32 점 책갈피 탐색

기준 `f9f2639df4c3726ee1ebd09d2b4ac774da92c226`. 검증 소스 `367426e6a289a9da94674aaf705ef5cd6327957f`. 로컬 ref `codex/nr14-g024-f9f2639d`.

기존 점 책갈피 조회와 추가·이름 변경·삭제를 사용한다. 정확한 이름으로 이동하는 대화상자와 본문 순서의 이전·다음, 방문 기록의 뒤로·앞으로를 Win32 메뉴에 연결했다. 인접 탐색은 현재 캐럿을 기준으로 문서 경계에서 멈춘다. 이름이나 위치에 두 소유자가 일치하면 이동을 거절한다.

방문 기록은 각 탭의 Preview에 보관한다. 같은 문서 버전의 전체 책갈피 주소를 다시 확인한 뒤 이동하며, 문서 편집이나 Undo로 버전이 바뀌면 이전 기록은 사용할 수 없다. 이동 자체는 문서 버전이나 편집 Undo를 변경하지 않는다.

## 결과

- 양형식 Win32 탐색과 방문 기록 검사 통과. 이름 대화상자 입력·취소, 실제 두 쪽 사이 이동, 문서 끝, 이름 변경 충돌, 삭제 후 이름과 이전 기록 무효화, 탭 전환 후 원래 캐럿·전체 control 주소·문서 버전, 포커스를 검사했다.
- 읽기 전 원본 파일과 이동 중 문서 버전이 보존됐고, 삭제 뒤 이동을 수행한 다음 한 단계 Undo로 같은 책갈피가 복구됐다. HWP·HWPX를 저장하여 다시 열고 이름과 전체 control 주소를 비교했다.
- 기존 추가·이름 변경·삭제의 양형식 Win32 검사, 메뉴 ID 검사, 엔진의 유니코드 앵커와 인접 구역 보존 검사를 개별 실행해 총 6개가 통과했다.
- 첫 통합 실행 `native_point_bookmark.log`의 기존 삭제 검사는 문서 검증을 지나 Win32 `CloseDesktop` 정리에서 실패했다. 같은 바이너리의 개별 삭제 재실행은 통과했다.

## 재현

Windows GNU Rust 1.93.1 및 고정 엔진 `51a97fdb577378f1`을 사용했다. 이전 G100에서 사용한 격리 worktree 캐시를 재사용하고 패치 254개의 해시를 다시 대조했다.

```powershell
$out = 'build/rhwp-wrap/g024'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'profile/roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'profile/local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$filters = @(
    'native_point_bookmark_navigation_and_history_isolate_tabs'
    'native_point_bookmark_add_roundtrips_both_formats'
    'native_point_bookmark_rename_roundtrips_both_formats'
    'native_point_bookmark_delete_roundtrips_both_formats'
    'win32_menu_ids_match_only_genuine_menu_commands'
)
foreach ($filter in $filters) {
    cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native $filter -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/$filter.log"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
cargo test --offline --locked --jobs 2 --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --lib point_bookmark -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/engine-point-bookmark.log"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
```

로그는 `build/rhwp-wrap/g024/`에 있다. 지원 범위는 본문 점 책갈피다. 범위 책갈피, 중첩·복합 소유, 독립 한글 앱 및 물리 키보드·IME는 `NOT_RUN`이다.
