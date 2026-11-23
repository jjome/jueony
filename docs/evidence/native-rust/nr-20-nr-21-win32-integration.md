# NR-20·NR-21 Win32 모델과 도구 검토 통합

기준은 main `81d2abc5`, 채팅 모델 후보 `641a2f4f`, 도구 검토 후보 `c8aa9fb8`다. 병합 커밋 `7e21afd1c21b861bafbfba142ef10b5bc5352d73`에서 `preview.rs`의 셀 뷰 타입과 도구 검토 타입을 함께 보존했다.

## 검증

격리 Win32 데스크톱의 실제 편집기 창에 메뉴 명령 메시지를 보냈다. Gemini와 Claude 메뉴가 합성 요청을 시작하고 각 선택을 별도 채팅에 기록했다. 업무와 채팅 관리 메뉴의 네이티브 목록에서 채팅을 전환했고, 일반 모델 메뉴에서 원래 채팅의 모델을 다시 불러왔다. 전송 확인이 열린 동안 두 번째 저장소 인스턴스가 모델을 변경했을 때 작업자가 시작되지 않았음을 확인했다.

본문 다듬기 메뉴는 일반 모델 경로를 통해 현재 채팅의 새 모델을 사용했다. 합성 제공자의 응답을 받은 뒤 실제 타이머 처리에서 도구 검토 대화상자를 열었다. 취소 시 문서와 적용 큐가 유지됐고, 승인 시 실제 큐 메시지가 편집을 적용했다. Undo 메뉴가 원본 본문을 복원했다. 테스트 전용 주입점은 임시 업무 디렉터리와 로컬 더미 제공자를 사용하며 사용자 자격증명 조회를 건너뛴다.

실행은 Windows GNU 1.93.1과 고정 엔진을 사용했다. 캐시된 엔진 의존성을 읽어 현재 통합 소스의 래퍼, 라이브러리 및 바이너리 테스트를 `rustc`로 컴파일했다. 배포용 새 빌드 및 실계정 연결은 별도 범위다. 고정 엔진이 준비된 동일 환경에서 다음과 같이 재현할 수 있다.

```powershell
$cargoArgs = '--offline','--locked','-j','2','--manifest-path','apps/editor-native/Cargo.toml',
  '--target-dir','build/rhwp-wrap/nr20-target','--target','x86_64-pc-windows-gnu',
  '--bin','jueony-editor-native','--features','native-isolated-desktop-tests'
foreach ($filter in 'native_model_agent_menu_integration','native_agent_review_queue_integration','chat_record') {
    cargo test @cargoArgs $filter -- --include-ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
```

| 필터 | 결과 | `build/rhwp-wrap/` 로그 | SHA-256 |
| --- | --- | --- | --- |
| `native_model_agent_menu_integration` | 1 통과 | `nr20-agent-menu-test.log` | `ebd17bc7a185d22761b6df6cb97ec965e67cbd095c11861920f9a45e486d882d` |
| `native_agent_review_queue_integration` | 1 통과 | `nr20-agent-queue-regression.log` | `5ae208d5dfa713a949e6b3b3f466b4d931698cf5851bea5a9477ba26e194121a` |
| `chat_record` | 2 통과 | `nr20-chat-regression.log` | `fb5692e2d798592256521c75d61903842146ff3dafaa791f7df5474f686fcd7f` |
