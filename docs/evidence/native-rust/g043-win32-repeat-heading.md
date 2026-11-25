# G043 표 제목행 반복 Win32 저장 계약

기준 `15276f1222896905998329a23507923fd7d59c94`, 전용 ref `codex/g098-repeat-15276f12`.

기존 수동 제목행·쪽 나눔 메뉴에 있는 테스트를 확장했다. 두 쪽에 걸치는 기존 합성 12×2 표에서 반복을 켜고 끄며 설정과 표 셀을 같은 형식의 사본에서 확인한다. 반복 렌더링과 저장된 셀을 각각 검사한다. 병합, 분할 및 캡션 보호 검사는 기존 편집 포트를 사용한다.

## 재현

Windows GNU Rust 1.93.1, LLVM MinGW 및 공식 256패치 준비 엔진 `2d33cc40da36477e`의 오프라인 캐시를 사용한다. 신규 링크 전 가용 물리 메모리가 2 GiB 이상인지 확인한다.

```powershell
$out = 'build/rhwp-wrap/g098-repeat-15276f12'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$env:CARGO_PROFILE_DEV_DEBUG = '0'
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests native_table_pagination_menu_cancels_applies_and_reopens_both_formats -- --ignored --nocapture --test-threads=1 2>&1 | Tee-Object "$out/pagination.log"
exit $LASTEXITCODE
```

## 결과

공식 엔진 패치 SHA-256 256개가 일치했다. 가용 물리 메모리 3,980,752 KiB에서 시작한 오프라인 Win32 검사 1건이 통과했다. HWP와 HWPX에서 반복 켜기·끄기 각각의 단일 리비전 변경과 한 Undo, 같은 형식의 사본 재열기를 확인했다. 반복을 켜면 두 쪽에 제목이 보이고, 끄면 각 제목이 한 번씩만 보였다. 양쪽 설정과 Undo 사본에서 원래 12×2 셀 내용 및 범위 밖 주소를 검사해 제목행 사본이 저장되지 않았음을 확인했다. 원본 파일 바이트는 유지됐다.

두 형식에서 반복 표의 분할·새 병합과 기존 병합·캡션 표에 대한 반복 설정이 거절됐다. 거절 후 직렬화 바이트를 대조했고 병합·캡션 표는 Undo 이력도 생성되지 않았다. 변경 범위는 수동 메뉴 회귀 검사다. 외부 한글 앱은 미실행이다.
