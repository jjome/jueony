# A036 OpenAI 단순 표 열 추가

기준 `f3117723f4c617c7d1a0ee07ea64d277ebf84dc4`, 전용 ref `codex/a036-wire-f3117723`.

메뉴 `1646`은 현재 선택한 본문 표 열 오른쪽에 빈 열 하나를 제안한다. 앱이 활성 탭과 셀, 리비전, 오른쪽 방향을 고정한다. 기존 열 삽입 포트가 선택 열 너비를 복제하고 폭 한도와 페이지 배치를 확인한다. 사전 검사는 같은 형식의 사본을 저장하고 다시 열어 확인한다. N045 정책 및 전송 동의 이후 모델에는 고정 문구와 슬롯 도구만 전송한다. 슬롯 `0` 응답이 오면 별도 편집 확인창을 표시하고 승인 직전에 대상과 원본 지문을 대조한다.

## 재현

Windows GNU Rust 1.93.1, LLVM MinGW, 고정 준비 엔진 `14adbbf83c779371`과 기존 오프라인 캐시를 사용한다. 신규 링크는 가용 물리 메모리 2 GiB 이상에서만 시작한다.

```powershell
$out = 'build/rhwp-wrap/a036-wire'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$common = '--offline','--locked','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target','--bin','jueony-editor-native'
cargo check @common 2>&1 | Tee-Object "$out/check.log"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
cargo test @common --features native-isolated-desktop-tests,model-loopback-tests -- win32_menu_ids_match_only_genuine_menu_commands native_openai_a036_simple_column_menu native_openai_a035_simple_row_menu --nocapture --test-threads=1 2>&1 | Tee-Object "$out/wire-final.log"
exit $LASTEXITCODE
```

## 결과

엔진 패치 SHA-256 255개 일치, 일반 `--bin` 체크 통과. 전역 메뉴 매핑, A036 모의 WinHTTP, A035 모의 WinHTTP 세 건이 통과했다. HWP/HWPX에서 전송과 별도 편집 승인을 거쳐 같은 형식 사본을 재열었으며 새 열의 폭, 빈 셀, 기존 내용·주소, 한 번의 Undo와 원본 바이트를 확인했다. 캡션 표는 양형식 모두 전송 전에 거절했으며 원본 바이트와 Undo 상태가 유지됐다. 행·주소 인수 주입, 중복, 취소, 오래된 셀·탭·리비전도 검사했다.

서식이 있는 HWPX 표를 HWP로 변환한 초기 입력은 사본 재열기 레이아웃이 일치하지 않아 `PreflightReadback`으로 거절됐다. HWP 승인 경로는 별도의 단순 합성 HWP 표에서 검증했다. 실제 공급자와 외부 한글 앱은 미실행이다.
