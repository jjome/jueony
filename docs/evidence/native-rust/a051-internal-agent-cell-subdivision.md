# A051 내부 Agent 셀 분할 승인

기준은 `c3a3efbd3335d2613b5775719bcba6f52cc4d00a`, 작업 ref는 `codex/a051-agent-c3a3efbd`다. 구현은 `8c7cdd3863495d7e9c4e28c9e73bc3eff643da6a`다.

앱이 현재 HWPX 비병합 셀, 문서와 리비전, 캐럿, 1×2·2×1·2×2 중 한 조합을 캡처한다. 합성 응답이 있으면 슬롯 0 하나만 받는다. 승인 창을 표시하기 전에 같은 형식 사본을 열고 분할·저장·재열어 레이아웃과 첫 셀 내용을 비교한다. 승인된 메시지를 적용할 때 원본과 현재 셀을 다시 검증한다. 기존 표 메뉴와 실제 provider는 그대로 사용한다.

## 재현

준비 엔진 `51a97fdb577378f1`, Windows GNU Rust 1.93.1 및 기존 오프라인 캐시를 사용한다.

```powershell
$out = 'build/rhwp-wrap/a051-agent'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
foreach ($filter in @('native_agent_a051_subdivision_approval','native_a051_subdivision_menu','native_agent_replace_primary_roundtrip')) {
    cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native $filter -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/$filter.log"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
```

정규 provider와 실제 계정, 외부 한글 앱, 물리 입력은 미실행이다.

표적 3건 통과. 합성 Win32 검토에서 세 조합, 선택적 슬롯 응답, 중복 슬롯, 취소, 승인 후 다른 셀로 이동, 병합 셀 및 HWP 거절을 확인했다. 승인한 HWPX 사본을 다시 열어 첫 셀과 조각 개수를 확인했고 한 번의 Undo 후 추가 Undo가 리비전을 바꾸지 않았다. 기존 수동 메뉴와 병합 주 셀 교체 승인 회귀도 통과했다.
