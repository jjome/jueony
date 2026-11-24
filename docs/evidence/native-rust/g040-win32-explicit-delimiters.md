# G040 Win32 쉼표·세미콜론 변환

기준은 `680243b0166397d888677bf9fe382aef79837c73`이다. 로컬 ref는 `codex/g040-delimiters-680243b0`이다.
검증 소스는 `e324fe1415f266cc3320ab45e9f696bc3b409779`이다.

기존 표 메뉴에서 쉼표와 세미콜론을 변환 방향마다 직접 선택한다. 기존 탭 메뉴와 호출 포트도 유지한다. 문자열을 읽을 때 선택한 구분자만 열 경계로 해석하고 각 행의 열 수를 확인한다. 쉼표 또는 세미콜론 모드의 큰따옴표는 거절한다. 표에서 문자열로 바꿀 때 셀에 선택한 구분자나 큰따옴표가 있으면 원래 표를 유지한다. 다른 구분 문자는 일반 데이터다. 자동 추정이나 CSV 인용 규칙은 적용하지 않는다.

기존 단일 원자적 편집과 한 단계 Undo를 재사용한다. 한 쪽·한 구역의 평면 문단 또는 단일 문단의 기본 서식 비병합 셀로 한정한다. 테스트는 빈 값·Unicode·행 순서, 양방향 저장·재열기와 한 단계 Undo, 모호한 셀 값과 인용 거절, 기존 탭 메뉴를 확인한다.

## 재현

최종 실행은 변환 검사 3건과 메뉴 ID 검사 1건을 통과했다. 쉼표와 세미콜론 각각 HWP·HWPX의 양방향 Win32 메뉴와 재열기, Undo를 확인했다. 모호한 값을 가진 셀에서 변환을 거절한 뒤 값과 편집 이력도 확인했다.

준비 엔진 `51a97fdb577378f1`와 Windows GNU Rust 1.93.1 오프라인 캐시를 사용한다. 패치 해시 254개가 매니페스트와 일치했다. 임시 합성 파일과 격리 프로필을 사용한다.

```powershell
$out = 'build/rhwp-wrap/g040-delimiters'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'profile/roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'profile/local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$common = '--offline','--locked','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target','--features','native-isolated-desktop-tests,model-loopback-tests','--bin','jueony-editor-native'
foreach ($filter in @('window_table_conversion_test','win32_menu_ids_match_only_genuine_menu_commands')) {
    cargo test @common $filter -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/$filter-verified.log"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
```

외부 한글 앱 및 물리 입력은 미실행이다.
