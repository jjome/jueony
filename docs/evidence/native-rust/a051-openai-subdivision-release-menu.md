# A051 정규 Win32 OpenAI 비병합 셀 분할 메뉴

기준 `332ca5c72b38efdd9a3cacf24f6aefbd8fe7e6e5`, 로컬 ref `codex/a051-release-332ca5c7`.
구현 `d88724ac853ecc061cf600107841f033a41864c4`.

AI 메뉴의 OpenAI 비병합 셀 분할 제안은 1×2, 2×1, 2×2를 별도 명령으로 제공한다. 메뉴가 크기와 현재 HWPX 셀을 캡처하고 사본에서 지원 여부를 확인한다. 기존 OpenAI `gpt-4.1-mini` 전송 확인과 N045 정책을 거쳐 고정 문구와 슬롯 0 계약만 전송한다. 응답 후 별도 편집 확인, 동일 형식 사본 재열기, 현재 셀·문서·리비전 재확인을 적용한다. 수동 A051과 N003/N004 메뉴는 별도다.

## 재현

Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`, 오프라인 캐시를 사용한다. 합성 키와 로컬 루프백을 사용하며 프로필은 작업트리 안에 격리한다.

```powershell
$out = 'build/rhwp-wrap/a051-release'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$common = '--offline','--locked','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target','--bin','jueony-editor-native'
foreach ($filter in @('native_openai_a051_subdivision_release_menu','native_a051_subdivision_menu','win32_menu_ids_match_only_genuine_menu_commands','native_openai_split_primary_release_menu','native_openai_replace_primary_release_menu')) {
    $flags = @('--nocapture','--test-threads=1')
    if ($filter -match 'native_openai_(split|replace)_primary') { $flags += '--ignored' }
    cargo test @common --features native-isolated-desktop-tests,model-loopback-tests $filter -- @flags 2>&1 | Tee-Object "$out/$filter.log"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
cargo build @common 2>&1 | Tee-Object "$out/regular-build.log"
exit $LASTEXITCODE
```

운영 서버, 실제 계정·키, 외부 한글 앱, 물리 입력은 미실행이다.

최종 표적 검사 5건이 통과했다. 정규 메뉴의 세 조합, 양식 사본 재열기와 한 Undo, 전송·편집 취소, N045 거절, 중복·좌표 주입, 응답 대기 중 셀 변경을 검증했다. 기존 수동 A051, N003 및 N004와 Win32 메뉴 ID도 통과했다. 일반 빌드가 성공했고 실행 파일에서 세 메뉴의 UTF-16 표시 문자열을 확인했다. 새 메뉴 최종 로그는 `native_openai_a051_subdivision_release_menu-verified.log`이다. 접미사 없는 같은 이름의 로그에는 시험 픽스처의 숫자 타입을 고치기 전 컴파일 실패가 남아 있다.
