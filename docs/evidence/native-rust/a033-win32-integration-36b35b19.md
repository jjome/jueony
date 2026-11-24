# A033 Win32 통합 재검증

기준 `36b35b1979d4db95d6d9c50ec99335d3b1907d2c`, 로컬 ref `codex/a033-win32-36b35b19`. 이전 확인창의 소스 커밋 `f8b28c747c1df25c33c3049e77e4958e6284d247`을 옮긴 결과는 `10e12e8e198b33872c1ee61895c8c7a719071e41`이다.

공용 Agent 등록은 기준 대비 A033 모듈 가시성 한 줄만 바뀌었다. 기존 A049 표 결합, N007 제목행 및 다른 등록은 유지했다. 메뉴 ID 1700 보정은 기준에 이미 포함돼 있다. 준비 엔진 `14adbbf83c779371`의 패치 SHA-256 255개가 모두 일치했다.

## 재현

Windows Rust 1.93.1 GNU, LLVM MinGW 및 기존 오프라인 캐시를 사용한다.

```powershell
$out = 'build/rhwp-wrap/a033-revalidate'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$env:CARGO_PROFILE_DEV_DEBUG = '0'
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --features native-isolated-desktop-tests --bin jueony-editor-native -- a033_win32_cell_width_approval a049_seal_rejects_another_editor_with_identical_bytes --include-ignored --nocapture --test-threads=1 2>&1 | Tee-Object "$out/win32.log"
exit $LASTEXITCODE
```

## 결과

Windows 에디터 바이너리 테스트 타깃과 해당 빌드의 Agent 콜사이트가 컴파일됐다. `win32.log` 기준 2건 통과, 0건 실패.

- `a033_win32_cell_width_approval`은 실제 격리 Win32 모달의 문서 이름·셀·기존/제안 너비, 취소, 오래된 셀 및 리비전, mm 범위 거절을 확인했다. 합성 HWP·HWPX 사본 재열기, 다른 열과 행 높이 및 텍스트 유지, 원본 바이트, 한 Undo도 확인했다.
- `a049_seal_rejects_another_editor_with_identical_bytes`는 바이트가 같아도 다른 편집기에서 표 결합 승인을 거절했다.

네트워크 provider와 외부 한글 앱은 실행하지 않았다. 전체 테스트 스위트와 별도 출시 빌드는 이번 검증 범위에 포함하지 않았다.
