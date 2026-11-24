# NR-21 G082 승인 결과와 Undo/Redo

고정 기준은 `ec676e5e05ef6142ba509ea21029af1a4a8b1383`이다. 제품 변경 없이 네이티브 통합 회귀를 추가한다.

## 기록 경계

- `ModelSession`의 메모리 내 승인 슬롯이 요청 ID, 검토·확정 상태, 문서 리비전, 선택 및 허용된 실제 대상 범위를 보유한다. 승인 ID가 맞는 적용 메시지에서 슬롯을 한 번만 소비한다.
- `WindowAgentReview::apply`는 승인 범위와 현재 문서를 대조하고 사본 검사를 거친 뒤 엔진 배치를 실행한다. `EditReceipt`의 문서 버전과 캐럿을 `Preview`가 사용해 실제 화면을 갱신한다. 검토 모달은 적용 전 비교를 보여 주며, 사용자에게 보이는 성공 안내는 실제 리비전 변경 뒤에 나온다. 실패나 미변경 결과는 해당 안내를 만들지 않는다.
- Undo/Redo의 문서 체크포인트는 열린 문서 엔진의 메모리에 있다. 명시적 저장으로 그 시점의 본문을 파일에 기록한다. 승인 세션과 엔진 receipt는 별도 영구 실행 기록으로 저장되지 않으며, 파일 재열기 뒤 Undo/Redo의 지속성은 이 계약에 포함되지 않는다.

## 테스트 범위

HWP와 HWPX에서 보호해야 할 뒤쪽 문구를 붙인 임시 문서를 연다. 실제 편집기 비교 모달에 합성 응답을 전달하고 확인한 후 Win32 적용 메시지를 처리한다. 단일 슬롯과 같은 문단의 겹치지 않는 두 슬롯을 검사한다. 두 슬롯은 앱의 합성 승인 포트로 입력하며 외부 공급자 메뉴의 요청 스키마를 확장하지 않는다.

- 승인 직후 적용 전에는 버전·원본을 유지하고 성공 안내를 표시하지 않는다. 성공한 단일·묶음 적용은 한 리비전을 만들고 선택 밖 문구를 보존한다.
- 첫 슬롯이 유효해도 둘째 슬롯이 승인 범위를 벗어나면 전체 응답을 거절한다. 승인 뒤 원본 파일을 잠가 기존 원본 보호 단계에서 적용에 실패하는 경우에도 원문과 Undo/Redo를 보존한다. 엔진 단위 회귀로 보호 대상 실패 시 앞선 변경이 원복되는 것도 대조한다.
- Undo 직후 원문을 복원하고 성공 안내를 지운다. 이미 사용한 적용 메시지를 다시 보내도 변경과 성공 안내가 재발하지 않는다. Redo 직후 선택 표시를 정리한 채 승인 결과를 복원한다. 각 이력 상태에서 실제 저장 메뉴와 별도 엔진 재열기를 대조하고 새 검토가 현재 본문을 읽는지 확인한다.

## 재현

엔진 `51a97fdb577378f1`의 준비 매니페스트를 기준 worktree의 패치 254개 이름 및 SHA-256과 대조했다. 실제 검증은 기존 Windows GNU 의존성과 Rust 1.93.1로 빌드한 `build/rhwp-wrap/n045-app/g082-tests.exe`에서 아래 필터를 사용했다. Cargo로 동일한 필터를 실행하는 예는 다음과 같다.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'build/rhwp-wrap/g082-target'
foreach ($filter in @('native_agent_receipt_history_and_save', 'native_agent_review_queue_integration', 'native_openai_rewrite_wire_integration')) {
    cargo test --offline --locked -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' $filter -- --ignored --nocapture
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
cargo test --offline --locked -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' 'agent_review::tests::' -- --nocapture
```

실제 계정·키·사용자 자료·외부망은 사용하지 않는다. 한글 제품 비교, 공급자가 반환하는 실제 명령, 복합 구조의 승인 편집, 전체 릴리스는 미검증이다.

## 결과

네 필터가 모두 통과했다. 로그는 worktree의 `build/rhwp-wrap/n045-app`에 있다.

| 로그 | 결과 | SHA-256 |
| --- | --- | --- |
| `g082-app.log` | HWP·HWPX 8개 Win32 사례 통과 | `663ee117c75e7a5aa9e9e6f2ceb663b3978a6884b9ddbe6709c5cd1a2319a14b` |
| `g082-atomic.log` | 승인·일괄 원복 단위 검사 21개 통과 | `8eb03fdc86cffcce236510067033cc835c5bbfc9da724050b533c7ccf4140369` |
| `g082-r12.log` | Win32 승인 큐 및 비교 모달 통과 | `23983604cf5846983ed1d773b04fcd9ad0cec17e852e86a9bb9d2ff95be4e44b` |
| `g082-wire.log` | OpenAI 합성 WinHTTP 전송·승인 통과 | `d49d856fc13d96ecaeddf3e83d4865935a4175245858e9ae3635d54af9668a21` |
