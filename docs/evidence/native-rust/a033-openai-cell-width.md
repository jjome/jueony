# A033 OpenAI 열 너비 제안

기준 `19c809bdc76e0396182d10ac86b4c2ee29db8c09`, 전용 ref `codex/a033-width-wire-19c809bd`. 준비 엔진 `14adbbf83c779371`의 패치 SHA-256 255개가 일치했다.

메뉴 ID `1642`에서 열 너비 하나를 mm로 받는다. 기존 셀 주소와 문서 리비전을 고정하고 HWP/HWPX의 지원되는 단일 2×2 비병합 본문 표에서 같은 형식의 사본을 사전 검사한다. N045를 거치는 외부 전송에는 고정 문구와 단일 슬롯 도구만 들어간다. 응답은 `{"slot":0}` 한 건만 허용한다. 승인 대화상자에는 로컬에 고정했던 문서, 셀 및 너비를 표시한다.

## 재현

Windows GNU Rust 1.93.1 및 LLVM MinGW, 기존 오프라인 캐시를 사용한다. 모의 WinHTTP는 로컬 루프백과 합성 키만 사용한다.

```powershell
$out = 'build/rhwp-wrap/a033-width-wire'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$env:CARGO_PROFILE_DEV_DEBUG = '0'
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native -- native_openai_a033_width_release_menu win32_menu_ids_match_only_genuine_menu_commands --nocapture --test-threads=1 2>&1 | Tee-Object "$out/wire-1642.log"
exit $LASTEXITCODE
```

## 결과

`wire-1642.log` 기준 두 건 통과. 메뉴 레지스트리 검사에서 ID 1642를 확인했다. 합성 WinHTTP에서 전송 취소와 N045 정책 부재는 발송되지 않았다. 실제 요청의 고정 문구와 단일 슬롯 스키마를 확인했다. 주소·색상·너비가 포함된 응답과 중복 호출을 거절했다. 전송 뒤 셀 이동 또는 탭 변경이 발생하면 편집 확인창을 열지 않았다. 편집 확인에서 취소하면 리비전을 유지했다.

HWP와 HWPX 각각에서 합성 단일 2×2 비병합 표의 지정 너비 44.097 mm를 승인했다. 각각 같은 형식 사본을 재열어 대상 셀 너비 12,500 HWPUNIT, 원래 높이와 텍스트를 확인했다. 한 번의 Undo 뒤 같은 형식으로 다시 저장하고 원래 너비를 확인했다. 두 번째 Undo는 리비전을 바꾸지 않았으며 원본 바이트는 유지됐다. 실 OpenAI, 외부 한글, 여백 및 기타 속성은 이번 검증 범위 밖이다.
