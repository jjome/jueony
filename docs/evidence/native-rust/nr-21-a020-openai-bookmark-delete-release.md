# NR-21 A020 OpenAI 점 책갈피 삭제 출시 경로

기준은 `8b24edc8df7e4d7af821152df8566f807f8fc966`이다. 일반 Windows의 **AI → OpenAI 점 책갈피 삭제 제안…** 메뉴가 기존 A018/A019의 OpenAI 설정, 전송 확인, N045 및 비동기 작업을 재사용한다. 현재 설정이 `gpt-4.1-mini`이고 일반 본문의 기존 점 책갈피 위에 캐럿이 있을 때만 시작한다. 기존 삭제 엔진으로 메모리 사본에서 지원 구조를 검사한다.

요청은 별도 함수 `delete_body_bookmark` 하나를 등록한다. 응답 인수는 `{"slot":0}`만 허용한다. 이름·주소·문서·파일 경로, 다른 슬롯, 복수 호출은 거절한다. 캐럿에서 캡처한 기존 책갈피와 문서 소유권은 로컬에 남는다. 응답 뒤 별도 편집 모달에서 명시 승인해야 기존 원본 확인과 동일 형식 사본 저장·재열기 검사 후 편집한다. 일반 빌드는 기존 고정 OpenAI 목적지, 격리 테스트 빌드는 주입된 로컬 포트만 사용한다.

## 재현

Windows GNU Rust 1.93.1과 검증한 준비 엔진 캐시를 사용했다. 실제 시험은 캐시 기반 `build/rhwp-wrap/n045-app/a020-release-tests.exe`를 비활성 데스크톱에서 실행했다.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'build/rhwp-wrap/a020-release-target'
Remove-Item Env:JUEONY_INSTITUTION_POLICY -ErrorAction SilentlyContinue
foreach ($filter in @('native_openai_bookmark_delete_release_menu', 'native_openai_bookmark_release_menu', 'native_openai_bookmark_rename_release_menu', 'native_institution_policy_guards_model_menu_dispatch')) {
    cargo test --locked --offline -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' $filter -- --ignored --nocapture
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
cargo test --locked --offline -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' native_agent_point_bookmark_delete_approval -- --nocapture
cargo test --locked --offline -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu win32_menu_ids_match_only_genuine_menu_commands
```

실계정·운영 키·외부 호스트는 사용하지 않았다. 실제 서비스의 응답 및 기관망은 미검증이다.

## 결과

HWP·HWPX 각 17개 사례가 통과했다. 책갈피 없는 캐럿, 범위 선택, 타 모델·공급자는 작업 시작 전에 거절했다. 전송 미승인·정책 파일 오류는 연결 없이 중단됐다. 승인 후 이웃 책갈피나 다른 탭으로 옮기면 삭제가 거절됐다. 정상 적용에서는 저장 전 원본 바이트가 유지됐으며, 저장·재열기 후 이웃 책갈피와 두 문단 본문이 보존됐다. Undo 한 번 뒤 저장·재열기에서 원래 두 책갈피를 확인했다.

시험 기능 없는 일반 최적화 실행 파일의 세 메뉴 레이블을 확인했다. 일반 실행 파일에서 테스트 포트 오류 문자열은 검출되지 않았고, 네트워크 요청은 실행하지 않았다. A018/A019 메뉴, A020 내부 승인, N045 및 메뉴 ID 회귀도 통과했다. 준비 엔진 `51a97fdb577378f1` 매니페스트의 254개 이름과 SHA-256을 고정 worktree와 대조했다.

| `build/rhwp-wrap/n045-app` 로그 | SHA-256 |
| --- | --- |
| `a020-release-app.log` | `5148da5d1f0ba01b9fb471d071a904a2e22bf7ffef4cfa1dc6f9f5404b757b20` |
| `a020-release-policy.log` | `3af04a48d188f90be9e012752c6b0fd7b8e931544f747b9afb456a06a5704dc1` |
| `a020-release-internal.log` (A018 메뉴) | `14579d3fab1d36842ff2e24d0bfdec6511421e82dab36cd7fe29f6e57b793ec5` |
| `a020-release-rename.log` (A019 메뉴) | `b94861e3670c65cb36ea012e304c3e779297cc97ed913477cc07104a2492519b` |
| `a020-release-delete.log` (A020 내부 승인) | `8a06663086dea1e263eaccc2613dc135623e995b0060edf56405dc1d27986727` |
| `a020-release-ids.log` | `665a497880b6f6afdd66d886b505d2973cb999539ca2f1f9d4f6fafa39a37405` |
| `a020-ordinary-build.log` | `9c5f121e9fb5186339dda7bc1ab39abef439f85fd79797aedf9c4b966a7c5182` |
| `a020-release-registration.log` | `143de3cae01d73391f03cf9f3e9fe622f37e85da61f4021e6399c89f719a026a` |
