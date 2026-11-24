# NR-21 G080 미저장 본문 문맥

기준은 `772b110387a5c769f6a4b2cc5b5c821d76ad6f66`이다. 재작성 메뉴는 열린 Preview의 현재 리비전과 단일 본문 선택을 캡처한다. 응답 검토에서 문서 버전과 선택을 검사하고, R12 승인 큐가 적용될 때 활성 문서·리비전·범위를 다시 검사한다. 이 회귀는 테스트 등록과 독립 테스트 모듈만 추가한다.

## Windows 검증

합성 HWP와 HWPX는 디스크에 `disk-only`를 담는다. 실제 Window 문자 입력으로 `live-selection unselected-neighbor`로 바꾸고 앞 문구만 선택한다. 실제 앱 뷰에서 저장 버전과 다른 리비전, 미저장 상태, 전체 문단, 선택 경계를 확인한다. 이후 원본을 Windows 공유 모드 0으로 잠그고 재열기가 실패하는 것을 확인한다. 잠금은 요청과 응답 검토 동안 유지한다. 이 방법은 모델 문맥에 디스크 원본 읽기·쓰기가 필요하지 않음을 검증하며, 파일 접근 시도 자체를 추적하지는 않는다. 잠금을 해제한 뒤 모든 사례에서 원본 바이트를 비교한다.

| 시나리오 | 확인 대상 |
| --- | --- |
| 전송 미승인 | 실제 전송 확인 거절 후 worker 미시작, 루프백 연결 없음, 리비전 유지 |
| 응답 후 선택 변경 | 리비전이 같아도 변경 검토·적용을 거절 |
| 다른 탭 | 요청 중 전환 제한. 검토 승인 후 적용 메시지보다 먼저 탭을 전환하면 두 문서 모두 보존 |
| 승인 후 사용자 편집 | 대기 중인 적용 거절, 새 편집 보존, Undo는 사용자 편집만 복원 |
| 원본 잠금 유지 후 적용 | 원본 변경 여부를 확인할 수 없다는 기존 안내와 함께 적용 거절. 미저장 버전 보존 |
| 명시 승인 및 적용 | 대기 큐 처리 전에는 미저장 원문 유지. 잠금을 해제하고 적용하면 기존 원본 검증 및 사본 검사를 거쳐 선택만 교체. Undo로 기존 미저장 텍스트 복원 |

전송을 승인한 사례에서는 실제 WinHTTP 루프백 요청의 본문이 `live-selection`과 재작성 지시만 담고, 이전 디스크 본문·선택 밖 문구·파일 이름은 전송하지 않는지 비교한다. 응답은 단일 슬롯 0의 합성 구조 호출을 사용한다.

## 재현

준비 엔진 `51a97fdb577378f1`의 매니페스트에 있는 254개 패치 이름과 SHA-256을 기준 worktree와 대조했다. 기존 Windows GNU 캐시와 Rust 1.93.1을 사용해 `rustc --test`로 네이티브 앱 테스트 바이너리를 빌드했다. Cargo로 같은 필터를 실행하는 명령은 다음과 같다.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'build/rhwp-wrap/g080-target'
$filters = @('native_openai_dirty_snapshot_context', 'native_institution_policy_guards_model_menu_dispatch', 'native_agent_review_queue_integration', 'native_openai_rewrite_wire_integration')
foreach ($filter in $filters) {
    cargo test --locked --offline -p jueony-editor-native --target x86_64-pc-windows-gnu --bin jueony-editor-native --features 'native-isolated-desktop-tests,model-loopback-tests' $filter -- --ignored --nocapture
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
```

실제 실행은 worktree의 `build/rhwp-wrap/n045-app/g080-tests.exe`에 위 필터를 전달했다. Windows 비활성 데스크톱, 임시 작업 공간, 합성 키와 로컬 루프백만 사용한다. 실제 계정·기관망·외부 서비스, 다른 공급자의 미저장 문맥, 여러 문단 및 보호 영역, 전체 릴리스 빌드는 검사 범위 밖이다.

## 결과

네 필터 모두 통과했다. HWP와 HWPX에서 각각 여섯 가지 사례를 실행했다. 로그는 worktree의 `build/rhwp-wrap/n045-app`에 있다.

| 로그 | 결과 | SHA-256 |
| --- | --- | --- |
| `g080-app.log` | G080 12개 사례 통과 | `bfd84345c01748d60576351eae40bbf9acbb89f880e21cf267be67d53437f6fb` |
| `g080-policy.log` | N045 통과 | `6e130a5492fddd2d6a5129ae53052c1388feaae23cf43c120341111fc0766494` |
| `g080-r12.log` | R12 네이티브 승인 큐 통과 | `fa3bcc5812749846628e85808e28c1c6e0ec7922e21a0dd0d78b25b2ce0f2952` |
| `g080-wire.log` | OpenAI 전송·승인 회귀 통과 | `6f0299626c00389cc73d53d1c77643ebdeb84c66cbd5ef6df550f7132c5b6382` |
