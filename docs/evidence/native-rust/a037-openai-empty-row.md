# A037 OpenAI 빈 행 삭제

기준 `f186ac5715eb3af118eb00e488adbc523b0977e9`, 전용 ref `codex/a037-wire-f186ac57`.

메뉴 `1651`은 현재 선택한 단순 본문 표의 빈 행 하나를 대상으로 한다. 앱이 탭·셀·리비전과 원본 지문을 고정하고 기존 A037 API로 같은 형식의 사본을 편집하고 재열어 검사한다. N045를 거치는 모델 요청에는 고정 문구와 슬롯만 들어간다. 단일 슬롯 `0` 응답 이후 별도의 Win32 삭제 확인을 받으며, 적용 직전 대상과 리비전을 다시 대조한다.

## 재현

Windows GNU Rust 1.93.1, LLVM MinGW, 준비 엔진 `14adbbf83c779371` 및 기존 오프라인 캐시를 사용한다. 가용 물리 메모리 2 GiB 이상에서만 새 링크를 시작한다.

```powershell
$out = 'build/rhwp-wrap/a037-wire'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$common = '--offline','--locked','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target'
cargo check @common --bin jueony-editor-native 2>&1 | Tee-Object "$out/check.log"
cargo check @common --test native_r10_context_boundary 2>&1 | Tee-Object "$out/r10.log"
cargo test @common --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- win32_menu_ids_match_only_genuine_menu_commands native_openai_a037_empty_row_delete_menu native_openai_a035_simple_row_menu --nocapture --test-threads=1 2>&1 | Tee-Object "$out/wire.log"
exit $LASTEXITCODE
```

## 결과

고정 엔진 패치 SHA-256 255개 일치. 일반 바이너리와 R10 시험 대역의 타입 검사가 통과했다. 가용 메모리 3,397,292 KiB에서 표적 링크를 시작했다. 전역 메뉴 매핑, A037, 기존 A035의 Win32 모의 WinHTTP 총 세 건이 통과했다. 이 기준의 다른 메뉴 ID는 유지했으며 병행 작업의 A050 `1649`와 A041 `1650`은 사용하지 않았다.

양형식에서 내용 있는 행, 마지막 행, 반복 머리행을 전송 전에 거절했다. 전송 취소와 정책 부재, 행·주소 주입, 중복 응답, 오래된 셀·탭·리비전 및 편집 승인 취소는 삭제를 적용하지 않았다. 승인 뒤 같은 형식의 2×2 사본에서 표 주소와 생존 셀을 확인했고, 한 번의 Undo 뒤 3×2 사본을 다시 열었다. 원본 바이트는 유지됐다. 실제 공급자와 외부 한글 앱은 미실행이다.
