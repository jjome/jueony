# G040 Win32 표를 탭 구분 문자열로

기준은 `a9741abaf109d03f29804e6949d8295a74478a87`이며 브랜치는 `codex/g040-table-to-text-a9741aba`다.
검증 구현은 `6ffd12cdf691ccc0cda224d78105179b83681e46`이다.

표 메뉴에서 본문 표의 셀을 지목하고 **표를 탭 구분 문자열로**를 실행한다. 한 쪽 평면 문서의 정확한 루트 표 주소를 사용한다. 래퍼에서 비병합 그리드와 모든 셀의 한 문단을 확인한 뒤 표 컨트롤 하나를 제거하고, 행 순서대로 문단을 생성한다. 빈 셀은 탭의 위치를 유지한다. 기존 문자열→표 진입점도 유지한다.

섹션 원시 스트림을 보존해 재구성할 수 있는지 확인한다. 적용 뒤 생성된 각 문단과 원래 호스트의 나머지 컨트롤을 대조하고 주변 섹션 모델과 문서 리소스를 확인한다. 실패 시 하나의 래퍼 체크포인트로 복구한다. 성공 시 네이티브 앱은 한 리비전과 한 Undo만 기록한다.

지원 범위는 한 쪽·한 구역, 1–32행과 2–32열의 단일 문단 기본 서식 셀이다. 병합·캡션·중첩·셀 속성이나 포맷 손실이 의심되는 대상은 거절한다. 기존 네이티브 표 생성이 남긴 후속 빈 문단은 주변 구조의 일부로 보존한다. 외부 한글 앱, 물리 입력 및 별도 그림·캡션 픽스처는 미실행이다.

최종 표적 검사 3건이 통과했다. 합성 HWP·HWPX 2×3 표를 실제 셀 클릭과 메뉴로 변환해 저장 재열기에서 두 행, 맨 앞·중간·끝 빈 셀, Unicode, 이웃 문단을 확인했다. 한 번의 Undo를 저장·재열어 셀 여섯 개를 복원했고 두 번째 Undo는 리비전을 바꾸지 않았다. 잘못된 컨트롤 주소와 병합 표의 거절 뒤 원본 바이트를 대조했다. 기존 문자열→표 및 Win32 메뉴 ID 검사도 통과했다.

## 재현

Windows GNU Rust 1.93.1, 기존 캐시, 준비 엔진 `51a97fdb577378f1`을 사용한다. 준비 매니페스트의 패치 SHA-256 254개가 일치했다. 실행은 합성 입력과 격리 Win32 데스크톱에 한정한다.

```powershell
$out = 'build/rhwp-wrap/g040-table-to-text'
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
