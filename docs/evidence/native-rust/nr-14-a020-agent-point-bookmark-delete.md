# NR-14 A020 내부 점 책갈피 삭제 승인

기준은 `51f9ca1187da1deb2822d87fdb4275bfe1e4f96a`이며 작업 브랜치는 `codex/nr14-a020-bookmark-delete-51f9ca11`이다.
구현과 Win32 검증 소스는 `05e8ec8c63562af573e28c16484c31414e3edaf5`이다.

내부 승인 요청에는 슬롯 0 하나를 받는다. 대상 탭, 문서 버전, 본문 UTF-8 위치, 컨트롤 주소와 기존 이름은 앱이 현재 캐럿의 점 책갈피에서 캡처한다. 비교 창은 삭제할 이름과 위치를 표시한다. 명시 승인으로 등록된 메시지는 적용 전에 현재 캡처와 대조한다.

기존 수동 삭제 엔진을 같은 형식의 임시 사본에서 호출한다. 사본 저장·재열기에서 책갈피 목록과 레이아웃을 대조하고 디스크 원본이 바뀌었는지 다시 확인한다. 그 뒤 활성 문서에서 한 번 삭제한다. 실제 저장은 기존 저장 명령을 사용한다. 승인 호출은 합성 내부 경로이며 일반 공급자 메뉴나 N045 설정을 추가로 노출하지 않는다.

격리 Win32에서 HWP·HWPX 각각 8개 사례를 확인했다. 잘못된 슬롯, 복수 호출, 미승인 적용 메시지, 취소, 다른 책갈피로 옮긴 캐럿, 탭 전환, 수동 이름 변경 뒤 오래된 리비전을 거절했다. 성공 사례에서는 명시 저장 뒤 사본을 다시 열어 남은 책갈피의 이름·주소·위치와 두 본문 문단을 대조했다. 한 번의 Undo 뒤 다시 저장하고 열어 원래 목록을 복원했으며 추가 Undo 항목은 없었다. 별도로 보관한 원본 파일의 바이트도 대조했다.

내부 삭제 1건과 기존 회귀 7건이 통과했다. 기존 회귀는 A018·A019 내부 승인, A018 일반 메뉴, A019 로컬 구조 응답, N045 기관 정책, 수동 삭제, Win32 메뉴 ID를 포함한다. 로그는 아래 재현 명령이 기록한다.

## 재현

Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`을 사용한다. 준비 매니페스트의 패치 SHA-256 254개가 일치했다. 합성 문서·격리 프로필과 로컬 루프백을 사용한다.

```powershell
$out = 'build/rhwp-wrap/a020-bookmark-delete'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'profile/roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'profile/local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$common = '--offline','--locked','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target','--features','native-isolated-desktop-tests,model-loopback-tests','--bin','jueony-editor-native'
cargo test @common native_agent_point_bookmark_delete_approval -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/internal-delete.log"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
foreach ($filter in @('native_agent_point_bookmark_approval','native_agent_point_bookmark_rename_approval','native_openai_bookmark_release_menu','native_openai_bookmark_rename_loopback','native_institution_policy_guards_model_menu_dispatch')) {
    cargo test @common $filter -- --ignored --nocapture --test-threads=1 2>&1 | Tee-Object "$out/$filter.log"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
foreach ($filter in @('native_point_bookmark_delete_roundtrips_both_formats','win32_menu_ids_match_only_genuine_menu_commands')) {
    cargo test @common $filter -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/$filter.log"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
```

범위 책갈피와 복합 소유, 외부 공급자 실계정·한글 앱·물리 입력은 이번 검증 범위 밖이다.
