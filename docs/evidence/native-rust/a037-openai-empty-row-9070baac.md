# A037 1651 통합 재검증

기준 `9070baaca931f420e6dd21e49e5a989e30039641`, 전용 ref `codex/a037-wire-9070baac`, 기능 커밋 `70fa2b4f4aad965b5c0d257f26fe6ced56868256`.

`window.rs`의 공용 명령 분류 두 곳에서 기존 A050 `ReplacePrimaryChar`와 A037 `DeleteEmptyRow`를 유지했다. 메뉴에는 A037 `1651`만 추가했다. A050 `1649`, A008 `1648`, G086 `1702`, 인쇄 범위 변경은 기준의 상태를 유지한다. A041 `1650`은 별도 후보 범위다.

## 재현

Windows GNU Rust 1.93.1, LLVM MinGW, 고정 준비 엔진 `14adbbf83c779371`, 기존 오프라인 캐시를 사용한다. 새 링크 전 가용 물리 메모리 2 GiB 이상을 확인한다.

```powershell
$out = 'build/rhwp-wrap/a037-wire-9070baac'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$common = '--offline','--locked','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target'
cargo check @common --bin jueony-editor-native 2>&1 | Tee-Object "$out/check.log"
cargo check @common --test native_r10_context_boundary 2>&1 | Tee-Object "$out/r10.log"
cargo test @common --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- win32_menu_ids_match_only_genuine_menu_commands native_openai_a037_empty_row_delete_menu --nocapture --test-threads=1 2>&1 | Tee-Object "$out/wire.log"
exit $LASTEXITCODE
```

## 결과

고정 엔진 패치 SHA-256 255개 일치. 일반 Windows 바이너리 체크와 R10 타입 체크가 통과했다. 링크는 가용 메모리 3,539,936 KiB에서 시작했다. 전역 메뉴 고유성·매핑 및 A037 양형식 모의 WinHTTP 두 건이 통과했다. HWP·HWPX에서 별도 전송·삭제 승인, 지원 범위 밖과 오래된 대상 거절, 원본 바이트, 사본 재열기 및 한 Undo를 확인했다. 다른 기능의 개별 회귀와 실제 provider는 미실행이다.
