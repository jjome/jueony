# A038 OpenAI 빈 열 삭제

기준 `a3f2de1a0373295c23726eb32a7b238c345e83f3`, 전용 ref `codex/a038-wire-a3f2de1a`.

메뉴 `1652`는 현재 선택한 단순 본문 표의 빈 열 하나를 대상으로 한다. 앱이 탭·셀·열·리비전과 원본 지문을 고정한다. 기존 A038 공개 API로 폭과 한 쪽 배치를 검사하고 같은 형식의 사본을 재열어 검증한다. N045 전송 동의 뒤 모델에는 고정 문구와 슬롯 도구만 보낸다. 단일 슬롯 `0`을 받은 뒤 별도의 Win32 삭제 확인을 열며, 적용 직전 대상을 다시 대조한다.

## 재현

Windows GNU Rust 1.93.1, LLVM MinGW, 준비 엔진 `14adbbf83c779371`과 기존 오프라인 캐시를 사용한다. 가용 물리 메모리가 2 GiB 이상일 때만 새 링크를 시작한다.

```powershell
$out = 'build/rhwp-wrap/a038-wire'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$common = '--offline','--locked','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target'
cargo check @common --bin jueony-editor-native 2>&1 | Tee-Object "$out/check.log"
cargo check @common --test native_r10_context_boundary --test native_table_flow 2>&1 | Tee-Object "$out/types.log"
cargo test @common --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- win32_menu_ids_match_only_genuine_menu_commands native_openai_a038_empty_column_delete_menu native_openai_a037_empty_row_delete_menu --nocapture --test-threads=1 2>&1 | Tee-Object "$out/wire.log"
exit $LASTEXITCODE
```

## 결과

패치 SHA-256 255개가 일치했다. 일반 바이너리와 R10·표 통합 시험 타입 검사가 통과했다. 가용 물리 메모리 5,953,032 KiB에서 링크 후 전역 메뉴 매핑, A038, A037 모의 WinHTTP 총 세 건이 통과했다. 기존 ID를 유지했으며 이번 변경은 `1650`과 `1653`을 사용하지 않았다.

HWP와 HWPX 모두에서 내용이 있는 열, 마지막 열, 캡션 표와 보호 표를 전송 전에 거절했다. 전송 승인창이 열린 동안 리비전을 바꾸면 루프백 연결이 발생하지 않았다. 응답의 열·주소 주입, 중복, 오래된 셀·탭·리비전, 전송과 편집 취소도 검사했다. 승인 뒤 두 형식의 사본을 재열어 생존 폭 6,000 HWPUNIT, 주소, 내용과 한 쪽 배치를 확인했다. Undo 한 번을 적용한 뒤 원래 열 수와 빈 열을 같은 형식 사본에서 재확인했고 원본 바이트가 유지됐다. 실 provider와 외부 한글 앱은 미실행이다.
