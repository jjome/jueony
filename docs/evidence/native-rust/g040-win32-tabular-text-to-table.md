# G040 Win32 탭 구분 문자열을 표로

기준은 `5cf1225d8aca62a5e3a62ba875397a9b652552ef`이며 작업 브랜치는 `codex/nr14-g040-table-conversion-5cf1225d`다.
검증 소스는 `7511990786b2888b06b7e45bc960e0c60370c62d`다.

표 메뉴의 **탭 구분 문자열을 표로**는 한 쪽, 한 구역의 평면 본문에서 선택한 완전한 문단을 변환한다. 탭은 열을, 문단은 행을 구분한다. 각 행의 열 수가 같아야 한다. 앞·중간·끝의 빈 셀과 Unicode를 포함한다. 초기 범위는 최대 32행과 32열이며 문단당 최대 4096 UTF-8 바이트다. 필드·그림 등 본문 컨트롤, 지원 밖 서식·주석·원시 레코드, 부분 문단, 열 수 불일치를 거절한다.

래퍼의 기존 쓰기 포트에서 문자열 제거, 빈 문단 병합, 표 생성, 셀 값 쓰기를 한 번의 원자적 편집으로 실행한다. 행·열 수와 결과 쪽 수를 검사하며, 실패하면 래퍼 체크포인트로 복원한다. 표 아래에는 기존 표 생성 방식에 따른 빈 문단이 생긴다. 앱은 한 리비전과 한 Undo만 기록한다. Win32의 여러 문단 선택을 그리는 읽기 포트는 탭이 든 일반 문단을 허용한다.

격리 Win32 신규 검사 1건과 표 병합·분할 및 메뉴 ID 회귀 2건이 통과했다. HWP·HWPX에서 2×3 표의 정확한 타입과 셀 6개, 빈 셀과 Unicode, 이웃 문단을 저장·재열기 뒤 비교했다. 한 번 Undo한 결과를 다시 저장·재열어 원래 문단과 탭을 비교했고 두 번째 Undo에는 편집 이력이 없었다. 열 수가 다른 입력, 각주가 섞인 입력, 부분 문단은 거절하고 파일과 리비전을 유지했다.

## 반대 방향

기존 행·열 삭제 포트는 직접 표의 일부 구조를 편집한다. 표를 텍스트로 바꾸려면 정확한 본문 표 주소와 셀 순서·텍스트를 모두 읽고, 같은 트랜잭션에서 원본 표 컨트롤과 소유 슬롯만 제거한 뒤 문단과 탭을 보존해야 한다. 해당 전환 계약과 메뉴는 이번 범위에서 구현하지 않았다. CSV 인용, 쉼표·세미콜론, 문단 내부 줄바꿈, 병합·중첩 표도 범위 밖이다.

## 재현

Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`을 사용한다. 준비 매니페스트의 패치 SHA-256 254개가 일치했다. 임시 합성 HWP/HWPX를 생성하고 격리 Win32 데스크톱에서 검수한다.

```powershell
$out = 'build/rhwp-wrap/g040-table-conversion'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'profile/roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'profile/local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$common = '--offline','--locked','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target','--features','native-isolated-desktop-tests,model-loopback-tests','--bin','jueony-editor-native'
foreach ($filter in @('native_tabular_text_conversion','win32_menu_ids_match_only_genuine_menu_commands','native_table_span_menus_edit_one_history_step_and_reopen_both_formats')) {
    cargo test @common $filter -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/$filter.log"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
```

외부 한글 앱과 물리 입력은 미실행이다.
