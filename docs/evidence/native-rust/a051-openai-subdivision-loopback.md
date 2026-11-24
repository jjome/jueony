# A051 OpenAI 합성 루프백

기준 `c7b792f923b47560d9b0c8b58e158552729f210a`, 전용 브랜치 `codex/a051-wire-c7b792f9`.
검증 소스 `5c51e5b06e9b134f04ecd23e518b373417040c21`.

합성 OpenAI Responses의 도구 `split_table_cell_into`는 완료된 호출 하나와 `{"slot":0}`만 허용한다. 현재 셀, 좌표, 문서 버전, 분할 조합은 내부 승인 대상에 남는다. 전송 확인과 N045 정책 검사 후 로컬 WinHTTP 요청을 보내며, 응답을 받은 뒤 별도 편집 확인과 기존 HWPX 사본 검수가 진행된다. 일반 메뉴 및 실제 제공자 실행 경로에는 등록하지 않았다.

## 재현

Windows GNU Rust 1.93.1, 기존 오프라인 캐시, 준비 엔진 `51a97fdb577378f1`을 사용한다. 인증 값은 합성 문자열이며 네트워크는 로컬 루프백이다.

```powershell
$out = 'build/rhwp-wrap/a051-wire'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
foreach ($filter in @('native_openai_a051_subdivision_loopback','native_agent_a051_subdivision_approval','native_a051_subdivision_menu')) {
    cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native $filter -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/$filter.log"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
```

외부 제공자와 운영 키, 외부 한글 앱, 물리 입력은 미실행이다.

격리 Win32 표적 3건이 통과했다. 합성 wire에서 세 조합의 HWPX 사본 및 Undo 후 사본을 다시 열었다. 전송 취소, N045 정책 파일 부재, 좌표·크기 주입, 중복 호출, 응답 뒤 다른 셀 선택, 편집 승인 취소, HWP·중첩 셀을 거절했다. 성공 사례는 한 번의 Undo로 네 셀을 복원했고 원본 바이트를 유지했다. 내부 승인과 일반 수동 메뉴도 회귀를 통과했다.
