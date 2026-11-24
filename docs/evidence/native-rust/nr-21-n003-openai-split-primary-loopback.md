# NR-21 N003 OpenAI 합성 셀 분할

기준은 `8b06b04652f4c22429a1571f452077825a5a148b`이다. 기존 N003 내부 승인 포트와 편집기 캡처를 그대로 사용한다. 새 wire 진입점은 격리 Win32와 모델 루프백 기능이 켜진 시험 빌드에만 들어가며 목적지는 `127.0.0.1`로 고정된다. 제품 메뉴와 다른 공급자에는 변경이 없다.

시험은 Win32에서 셀을 클릭한다. 일반 셀은 거절되고, 기존 어댑터가 지원하는 최상위 가로 병합의 주 셀 하나만 캡처할 수 있다. 전송 검토와 N045 검사 뒤 OpenAI `gpt-4.1-mini`에 `split_primary_merged_cell` 단일 함수를 등록한다. 응답은 정수 슬롯 0만 허용한다. 셀 주소·좌표·본문·문서 경로는 모델 요청 인수에 포함하지 않는다. 응답에 주소·좌표 등 여분 필드가 있거나, 슬롯 자료형 또는 값이 잘못됐거나, 호출이 두 개면 거절한다.

정상 응답만 N003 편집 모달로 전달한다. 로컬 서버가 요청을 읽고 응답을 멈춘 동안 문서에 다른 편집을 한 사례에서 오래된 응답을 거절한다. 실제 편집 승인 뒤 기존 원본 및 같은 형식 사본 검사 후 적용한다. HWP·HWPX에서 분할한 사본을 저장·재열어 주 셀의 두 문단과 이웃 셀을 확인하며, Undo 한 번으로 병합 상태를 복원한다.

## 재현

Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`의 캐시를 사용했다. 준비 매니페스트의 패치 254개 이름과 SHA-256을 기준 worktree와 대조했다. 캐시 빌드에서는 래퍼가 rhwp와 동일한 `serde` 및 `serde_json` 아티팩트를 사용하도록 rhwp의 Cargo 지문을 기준으로 맞췄다. 실제 실행 파일은 `build/rhwp-wrap/n045-app/n003-wire-tests.exe`다. Windows 비활성 데스크톱, 격리 프로필, 임시 문서·정책과 합성 키만 사용한다.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'build/rhwp-wrap/n003-wire-target'
Remove-Item Env:JUEONY_INSTITUTION_POLICY -ErrorAction SilentlyContinue
foreach ($filter in @('native_openai_split_primary_loopback_approval', 'native_openai_bookmark_release_menu', 'native_openai_bookmark_rename_release_menu', 'native_institution_policy_guards_model_menu_dispatch')) {
    cargo test --locked --offline -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' $filter -- --ignored --nocapture
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
cargo test --locked --offline -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' native_agent_split_primary_approval_preserves_both_formats -- --nocapture
```

실 OpenAI 서버·실계정·운영 키는 사용하지 않는다. 일반 출시 빌드 및 생산용 메뉴, 복합·중첩 병합 셀, 실제 기관망은 이 검증 범위 밖이다.

## 결과

HWP·HWPX 각각 11개 사례가 통과했다. 전송 승인 거절, N045 정책 파일 오류, 잘못된 모델에서는 로컬 연결도 열리지 않았다. 실제 셀 클릭의 결과와 응답 좌표·주소 주입, 잘못된 슬롯 타입·값, 중복 호출을 대조했다. 응답을 보류한 동안 사용자가 먼저 문서를 편집한 경우 승인 창이 열리지 않았고 사용자 편집을 보존했다. 정상 응답의 편집 검토를 취소하면 적용 큐가 비었으며, 승인하면 분할된 같은 형식 사본을 재열 수 있었고 Undo 한 번으로 원래 병합을 복원했다. 두 형식 모두 원본 파일 바이트를 보존했다.

| `build/rhwp-wrap/n045-app` 로그 | SHA-256 |
| --- | --- |
| `n003-wire-app.log` | `06de67dad8c1d28fbc6d7cce9a6cd0e4dff02639fde47e9fdf2d76b32616e56f` |
| `n003-wire-policy.log` | `fe93c43c1fee0507a4c3ea18ac4dc61e74246f005a9bd0f74c04ee9172b6ff64` |
| `n003-wire-internal.log` (A018 메뉴 회귀) | `3ca763c86d0dbc74f699969f48472a9bc19e98474d8d2a51ea966a011899d001` |
| `n003-wire-rename.log` (A019 메뉴 회귀) | `98bb07c9722cf8c033778de2aa61356d41aa2caabc88d3d81340d99e926bdfe9` |
| `n003-wire-delete.log` (N003 내부 승인) | `e363a3637dfc5399fec0dfb7e263a43bdcf3c7b14d38226ec072a893590a609a` |
