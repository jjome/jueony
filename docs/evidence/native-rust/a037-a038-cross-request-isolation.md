# A037·A038 삭제 확인 격리 검수

기준 `6fb35164`, 전용 ref `codex/a037-a038-isolation-6fb35164`.

같은 Win32 창에서 HWP는 A037에서 A038 순서로, HWPX는 A038에서 A037 순서로 모의 응답을 받는다. 첫 삭제 확인을 취소하고 새 탭에서 두 번째 요청을 연다. 이전 작업의 완료 타이머 메시지를 새 응답 대기 중, 실제 두 번째 확인 HWND가 열린 동안, 두 번째 취소 뒤에 다시 전달한다. 새 요청 ID, 확인 HWND, 문서 리비전, 파일 바이트와 Undo 상태를 대조한다.

## 재현

Windows GNU Rust 1.93.1, LLVM MinGW, 고정 엔진 `14adbbf83c779371`과 기존 오프라인 캐시를 사용한다. 링크는 가용 물리 메모리가 2 GiB 이상일 때 시작한다.

```powershell
$out = 'build/rhwp-wrap/a037-a038-isolation'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$env:CARGO_PROFILE_DEV_DEBUG = '0'
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- native_openai_a038_empty_column_delete_menu native_openai_a037_empty_row_delete_menu native_openai_a035_simple_row_menu native_openai_a036_simple_column_menu --nocapture --test-threads=1 2>&1 | Tee-Object "$out/wire.log"
exit $LASTEXITCODE
```

## 결과

고정 엔진 패치 SHA-256 255개 일치. 가용 메모리 6,318,048 KiB에서 링크를 시작했다. `wire.log` 기준 네 표적 모두 통과했다. 교차 순서 두 건에서 이미 소비한 작업의 완료 메시지를 다시 보내도 대기 중인 새 작업 ID와 실제 삭제 확인 HWND가 유지됐다. 취소 후 열린 확인창이나 남은 요청·검토는 없었으며 두 문서 모두 리비전과 파일 바이트가 유지됐다. Undo도 리비전을 바꾸지 않았다. 기존 A035 `1645`와 A036 `1646`의 양형식 모의 WinHTTP 회귀에 성공했다.

제품 코드와 메뉴 레지스트리는 기준과 동일하다. 실제 공급자와 외부 한글 앱은 미실행이다.
