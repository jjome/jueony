# A035 OpenAI 단순 표 행 추가

기준 `87c71f8a34c4b402af26a86a91329b535f77951f`, 전용 ref `codex/a035-wire-87c71f8a`.

메뉴 `1645`는 선택한 본문 표 행 바로 아래 빈 행 하나를 제안한다. 앱에서 활성 탭, 현재 셀, 문서 리비전 및 삽입 행을 고정하고, 기존 A035 공개 포트로 같은 형식의 사본을 사전 검사한다. N045 정책과 전송 확인을 거치는 OpenAI 요청에는 고정 문구와 슬롯 도구만 포함된다. 슬롯 `0` 한 건을 받은 뒤 별도 Win32 편집 확인창을 연다. 적용 직전에 탭과 선택, 리비전 및 원본 지문을 대조한다.

## 재현

Windows GNU Rust 1.93.1, LLVM MinGW, 준비 엔진 `14adbbf83c779371`과 기존 오프라인 캐시를 사용한다. 새 링크는 가용 물리 메모리가 2 GiB 이상일 때 실행한다.

```powershell
$out = 'build/rhwp-wrap/a035-wire'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$common = '--offline','--locked','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target','--bin','jueony-editor-native'
cargo check @common 2>&1 | Tee-Object "$out/check.log"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
cargo test @common --features native-isolated-desktop-tests,model-loopback-tests -- win32_menu_ids_match_only_genuine_menu_commands native_openai_a035_simple_row_menu --nocapture --test-threads=1 2>&1 | Tee-Object "$out/wire.log"
exit $LASTEXITCODE
```

## 결과

준비 엔진 SHA-256 255개가 일치했다. 일반 바이너리 검사에 이어 가용 메모리 4,601,088 KiB에서 표적 링크를 시작했다. 전역 메뉴 매핑 및 격리 Win32 합성 WinHTTP 검사 두 건이 통과했다. A009 `1641`, A033 `1642`, A045 `1643`, A046 `1644`, G086 `1702`를 유지했다.

전송 취소와 N045 정책 부재, 행·주소 인수 주입, 중복 응답, 다른 셀·탭 및 편집 후 응답, 편집 승인 취소를 확인했다. HWP와 HWPX 각각에서 승인 뒤 3×2가 된 사본과 한 번의 Undo 뒤 2×2가 된 사본을 재열었다. 원래 표 주소와 내용, 빈 행 및 입력 파일 바이트를 확인했다. 실 provider와 외부 한글 앱은 미실행이다.
