# NR-21 G086 합성 후보 WinHTTP 왕복

기준 `d7d7deb924feb9f8cce30c34ee01d4c56969a975`. 시험은 WinHTTP의 OpenAI 텍스트 응답 경로에 후보 배열을 합성한다. 후보 배열의 JSON 해석, 전송 전 캡처 대조와 비교 창 연결은 하니스에만 있다. 정규 메뉴·공식 모델 연동은 추가하지 않았다.

지정 준비 엔진 `14adbbf83c779371`의 패치 255개 이름과 해시가 기준과 일치했다. 준비 소스를 격리 작업 트리로 복사했고 양쪽 매니페스트 SHA-256은 `6a05192acc56c0fcdec2d5bcdb51fef90b3da093968852c1cf4dd8c486b21b23`이었다.

재현 필터는 Windows GNU에서 `native-isolated-desktop-tests,model-loopback-tests`를 켠 뒤 `native_agent_candidate_winhttp_roundtrip -- --ignored --nocapture`다. 합성 프로필과 임시 HWP/HWPX를 사용한다. 두 형식에서 전송 미승인, 중복, 대기 중 취소·문서 편집, 편집 승인 거절과 정상 적용을 검사한다.

고정 기준의 메뉴 ID 1637 충돌 때문에 검수 빌드에만 `ff477bdc65f9fa9b0dd056b67cb1cdee18892417`의 `document_menu.rs` 보정을 적용했다. 기능 커밋은 계속 `d7d7deb9` 기준이며 메뉴 보정을 포함하지 않는다.

```powershell
$tools = 'C:/Users/jjome/Documents/work/projects/jueony/jueony/.tools'
$target = 'x86_64-pc-windows-gnu'
$rust = "$tools/rustup/toolchains/1.93.1-$target"
$env:CARGO_HOME = "$tools/cargo"
$env:RUSTC = "$rust/bin/rustc.exe"
$env:PATH = "$tools/downloads/llvm-mingw-20261117-ucrt-x86_64/bin;$env:PATH"
$env:LIBRARY_PATH = "$rust/lib/rustlib/$target/lib/self-contained"
$profile = Join-Path $PWD 'build/rhwp-wrap/n045-app/g086-wire-profile'
$env:APPDATA = Join-Path $profile 'roaming'
$env:LOCALAPPDATA = Join-Path $profile 'local'
$env:TEMP = Join-Path $profile 'temp'
$env:TMP = $env:TEMP
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA,$env:TEMP | Out-Null
Remove-Item Env:JUEONY_INSTITUTION_POLICY -ErrorAction SilentlyContinue
$env:CARGO_TARGET_DIR = Join-Path $PWD 'build/rhwp-wrap/g086-wire-target'
& "$rust/bin/cargo.exe" test --offline --locked -j 4 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests native_agent_candidate_winhttp_roundtrip -- --ignored --nocapture --test-threads=1
```

## 독립 검증

`Test-NativePreparedEngine.ps1`을 격리 준비 엔진과 기존 정식 준비 소스 `source-14adbbf83c779371`에 실행했다. ID `14adbbf83c779371`, 패치 255개, 소스 파일 2,117개를 확인했다. 출력은 `build/rhwp-wrap/n045-app/g086-wire-engine.log`에 보관했다.

기존 독립 비교창 하니스 `native_agent_local_candidate_review`는 이전 고정 바이너리에서 1건 통과했다. 당시 출력 `build/rhwp-wrap/n045-app/g086-final-app.log`는 합성 WinHTTP 추가 시험의 결과와 별개다.
