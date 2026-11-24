# NR-21 N003 OpenAI 가로 병합 셀 분할 출시 경로

기준은 `e8a612e8d5a8c456975afa23a09ecfaee7d7f24f`다. 일반 Win32 메뉴 **AI → OpenAI 가로 병합 셀 분할 제안…**을 명령 ID 1614에 연결했다. 기존 내부 N003 검증이 지원하는 최상위 가로 병합 주 셀 한 개가 현재 선택되어야 한다. 일반 셀과 미지원 구조는 요청을 열지 않는다. 현재 모델은 OpenAI `gpt-4.1-mini`로 한정한다.

요청은 기존 데이터 전송 확인·N045·고정 OpenAI 대상·백그라운드 작업을 사용한다. `split_primary_merged_cell` 함수의 인수는 정수 슬롯 0 하나뿐이다. 현재 셀의 주소·좌표·텍스트와 파일 이름은 wire에 자동으로 넣지 않는다. 편집기·문서 리비전·선택·셀 주소는 로컬에서 보관하며, 응답의 주소나 좌표를 거절한다. 현재 캡처와 재대조하고 별도 편집 승인을 받은 뒤 동일 형식 임시 사본을 저장·재열기해야 적용한다. 수동 분할과 기존 A018/A019/A020 메뉴는 유지한다.

## 재현

Windows GNU Rust 1.93.1과 준비 엔진 캐시로 `build/rhwp-wrap/n045-app/n003-release-tests.exe`를 빌드했다. 이 빌드는 기존 WinHTTP 루프백 포트만 주입한다. 모든 모달과 클릭은 비활성 데스크톱에서 합성 키, 임시 프로필과 HWP·HWPX 문서로 실행했다.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'build/rhwp-wrap/n003-release-target'
Remove-Item Env:JUEONY_INSTITUTION_POLICY -ErrorAction SilentlyContinue
foreach ($filter in @('native_openai_split_primary_release_menu', 'native_institution_policy_guards_model_menu_dispatch', 'native_openai_bookmark_release_menu', 'native_openai_bookmark_rename_release_menu', 'native_openai_bookmark_delete_release_menu')) {
    cargo test --locked --offline -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' $filter -- --ignored --nocapture
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
foreach ($filter in @('native_agent_split_primary_approval_preserves_both_formats', 'win32_menu_ids_match_only_genuine_menu_commands')) {
    cargo test --locked --offline -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' $filter -- --nocapture
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
```

실계정·운영 키·외부 제공자 통신은 사용하지 않았다. 실제 OpenAI 응답, 기관망, 복합·중첩 병합 셀은 미검증이다.

## 결과

HWP·HWPX 각각 13개 사례가 통과했다. 일반 셀은 요청을 열지 않았고, 다른 공급자·모델, 전송 미승인 및 N045 정책 오류는 연결 전에 차단됐다. 응답 보류 중 실제 수동 **셀 나누기** 메뉴로 문서를 편집하자 늦게 도착한 제안은 검토 모달을 열지 않았다. 유효한 제안도 편집 검토를 취소하면 적용되지 않았다. 정상 승인에서는 원본 바이트를 유지하고 같은 형식의 저장 사본을 재열어 주 셀의 두 문단과 이웃 셀을 확인했다. Undo 한 번으로 병합 상태를 복원했다.

시험 기능 없이 최적화 링크한 `n003-release-editor.exe`에서 분할과 세 책갈피 메뉴 레이블을 확인했다. 일반 실행 파일에서는 로컬 포트 오류 문자열이 검출되지 않았다. 일반 실행 파일에서 전송을 실행하지 않았다.

| `build/rhwp-wrap/n045-app` 로그 | SHA-256 |
| --- | --- |
| `n003-release-app.log` | `e2c5022df4c5750524f8fd5d0a846bdb81f9eb2f5a936a41c75ebcb106eae3d0` |
| `n003-release-policy.log` | `2e001d37486a2c8e98e76d8198327d36b23456932708ef4f3e394ba9317154d0` |
| `n003-release-internal.log` (A018) | `dc2e2cb1fe22896bf1adf9b515448a9c883e9195d9b9079e79c2f2747df3db2f` |
| `n003-release-rename.log` (A019) | `e2fdb010cc2054b9627588753eb9ca48c56ee99bfc1041bbe9f70efb10fd2e26` |
| `n003-release-a020.log` | `36f50a84c8fe18bccde6a0a0a680804f446981979c9bafe5f18d0d5bb3a24296` |
| `n003-release-delete.log` (N003 내부 승인) | `0c27cd14b36c938c3ae71e30c530ef295e25ceb302a6e71163a06dfba5529167` |
| `n003-release-ids.log` | `5234b4bebc59cad18a226e915fd07f2423a57aae1c1c3750a198b1cd6264fe70` |
| `n003-ordinary-build.log` | `d58dce60aa28712a2fbe6cc1f522a42cb7a8fb4ac939699161c84a3f41a1f0ce` |
| `n003-release-registration.log` | `08e6c581b98d3712b128b73dbd4751d604642b026358f9d02088e4d9c04793c1` |
