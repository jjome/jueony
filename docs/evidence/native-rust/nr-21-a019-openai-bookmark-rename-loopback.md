# NR-21 A019 OpenAI 합성 이름 변경

기준은 `eb79cc63fb82dc91b634d3d7681990945a1d0cb4`이다. A018의 OpenAI 요청·응답 검사기를 재사용하고, 격리 시험 빌드에만 `OpenAiResponses::generate_bookmark_rename_loopback`을 추가했다. 일반 A018 함수 이름, 스키마, 공식 목적지와 N045 구현은 그대로 사용한다. A019 배포 메뉴와 공식 전송 경로는 추가하지 않았다.

격리 Win32 하니스가 현재 본문 책갈피에서 이름 변경을 명시적으로 호출한다. 기존 OpenAI 요청·전송 모달과 N045를 거친 뒤 로컬 WinHTTP로 `rename_body_bookmark` 함수 하나를 요청한다. 슬롯 0과 새 이름에 해당하는 문자열 `name`만 받는다. 제품이 캡처한 기존 이름·주소·문서 리비전은 로컬 검토 대상에 보관하고 프롬프트나 인수에 넣지 않는다. 응답이 유효한 경우에만 기존 A019 내부 승인 포트로 전달한다.

재현은 Windows GNU Rust 1.93.1 및 준비 엔진 캐시로 빌드한 `build/rhwp-wrap/n045-app/a019-wire-tests.exe`에서 아래 필터를 실행한다.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'build/rhwp-wrap/a019-wire-target'
Remove-Item Env:JUEONY_INSTITUTION_POLICY -ErrorAction SilentlyContinue
foreach ($filter in @('native_openai_bookmark_rename_loopback', 'native_openai_bookmark_release_menu', 'native_institution_policy_guards_model_menu_dispatch', 'native_openai_rewrite_wire_integration')) {
    cargo test --offline --locked -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' $filter -- --ignored --nocapture
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
```

실계정·운영 키·외부 호스트는 사용하지 않는다. A019 제품 메뉴, 실서비스 응답 호환성, 실제 기관망, 전체 릴리스는 미검증이다.

HWP·HWPX 각각 12개가 통과했다. 전송 거절 및 읽을 수 없는 기관 정책은 연결 전에 중단됐다. 정상 사례는 합성 허용 정책을 통과했다. 기존 이름·주소 지정, 허용 밖 슬롯, 이름 배열·복수 호출·A018 함수명은 wire 디코딩에서 거절했다. 동명은 비교 창을 열지 않았고, 비교 창 취소 및 승인 뒤 캐럿 변경은 적용을 막았다. 정상 변경은 동일 형식 사본 검사 후 적용됐고, 별도 엔진으로 저장 결과를 재열어 주소와 새 이름을 확인했다. Undo 한 번으로 기존 이름을 복원했다.

| `build/rhwp-wrap/n045-app` 로그 | SHA-256 |
| --- | --- |
| `a019-wire-app.log` | `0ae3adf1dfe54595be7acf40e7559f4ba3ce23df1de41187f347cd845d99a9fe` |
| `a019-wire-policy.log` | `60c5ba3695f0b02364a04c8e8381e50eb8b4354c9748ca422ef57543bedc2b78` |
| `a019-wire-internal.log` (A018 배포 메뉴 회귀) | `9f26db644366fc2e9692ff6e1a1808493942c2dc3293d9e61d9c4f41d5d95bd4` |
| `a019-wire-rewrite.log` | `6a767f34114dc8672ba6d1e14ed0158df0cac466eee93bd40e2217c562696830` |
| `a019-wire-ids.log` | `c45982580868e7e7e6308a32e7a6662f795bbb78b1c7f8e9ef10176f33d96f5a` |
