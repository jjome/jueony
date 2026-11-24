# NR-21 A020 OpenAI 점 책갈피 삭제 합성 wire

기준은 `04aab35521a0d90daa69c49c2e2b9a48471ba3d6`이다. `c1c9ea2847ee1f349595458bd1ecb04d9f2d5ad5`의 [내부 승인 근거](nr-14-a020-agent-point-bookmark-delete.md)와 구현을 독립 후보에 가져왔다.

격리 Win32 하니스가 일반 본문의 기존 점 책갈피 위 캐럿을 캡처하고 삭제 요청을 명시적으로 선택한다. 기존 OpenAI 요청·전송 검토와 N045 검사를 통과한 뒤 로컬 WinHTTP에서만 `delete_body_bookmark` 한 건을 요청한다. 인수는 `{"slot":0}`뿐이다. 기존 이름·문서 주소·리비전·캐럿은 로컬 캡처에 보관하며, wire가 이를 지정하거나 여러 호출을 반환하면 거절한다. 완료된 합성 응답은 기존 내부 편집 검토에 넘긴다. 비교 모달에서 이름과 위치를 확인하고 명시 승인한 경우에만 동일 형식 사본 검사 후 적용한다.

삭제 wire API는 격리 데스크톱 및 루프백 시험 기능에서만 빌드된다. 출시 메뉴나 공식 삭제 전송 경로는 추가하지 않았다. 기존 A018·A019 스키마와 N045 구현을 유지했다.

## 재현

Windows GNU Rust 1.93.1과 준비 엔진 캐시를 사용한 실행은 `build/rhwp-wrap/n045-app/a020-wire-tests.exe`에서 재현할 수 있다.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'build/rhwp-wrap/a020-wire-target'
Remove-Item Env:JUEONY_INSTITUTION_POLICY -ErrorAction SilentlyContinue
foreach ($filter in @('native_openai_bookmark_delete_loopback', 'native_openai_bookmark_release_menu', 'native_openai_bookmark_rename_release_menu', 'native_institution_policy_guards_model_menu_dispatch')) {
    cargo test --offline --locked -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' $filter -- --ignored --nocapture
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
cargo test --offline --locked -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' native_agent_point_bookmark_delete_approval -- --nocapture
```

실계정·운영 키·사용자 프로필·외부 호스트는 사용하지 않았다. 일반 출시 빌드, 실제 서비스 응답과 기관망은 미검증이다.

## 결과

HWP·HWPX에서 각각 11개 사례가 통과했다. 전송 거절과 N045 정책 파일 오류 시 리스너 연결이 없었다. 합성 허용 정책은 정상 요청을 통과시켰다. 이름·주소·다른 문서 지정, 슬롯 1, 복수 호출과 다른 도구 이름은 응답에서 거절됐다. 편집 모달을 취소하거나 승인 후 다른 책갈피로 캐럿을 옮겨도 기존 책갈피는 그대로였다. 정상 삭제는 저장 전 원본 바이트를 보존했고, 저장·재열기에서 두 문단의 본문과 이웃 책갈피를 보존했다. Undo 한 번으로 기존 점 책갈피를 복원했다. 합성 A018·A019 출시 메뉴, 내부 A020 승인, N045 회귀도 통과했다.

준비 엔진 `51a97fdb577378f1`의 매니페스트 254개 패치와 SHA-256을 기준 worktree와 대조했다.

| `build/rhwp-wrap/n045-app` 로그 | SHA-256 |
| --- | --- |
| `a020-wire-app.log` | `5cbb7ec8f019c77da9302da3eea481437e183f555e2c8cdb01a193b2be9d7a84` |
| `a020-wire-policy.log` | `1345b3389d2025b772951bb6bc32896c69d10ccd6a94fae889be59156d2951c1` |
| `a020-wire-internal.log` (A018 메뉴) | `bf42143ebe314c0fd475c48516452694cc4f9646430c1e9ad5ff27e64fb1ff4e` |
| `a020-wire-rename.log` (A019 메뉴) | `c287c161a6d8b0327c1aaff54ef0ba1cfa88e7c6162e2101db81762fdcf7b5fe` |
| `a020-wire-delete.log` (A020 내부 승인) | `8383322b0d31918cfcafa2988c00ac35bddde9db6e270d33ac51aaf352d21f0f` |
