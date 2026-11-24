# NR-17 G068 복구 렌더와 새 승인 검증

고정 기준은 `b138a0c8fc4fdd13d5e6006afb83105830055cc4`이다. 기존 `Preview::restore_untitled`는 초안을 다른 문서 ID로 열고 그 문서의 첫 페이지를 게시한다. `ApprovedAgentTools::apply_checked`는 편집기, 문서 ID 및 리비전을 먼저 비교한다. 같은 형식 사전 검사는 복구 화면을 참조하지 않고 새 편집기에서 사본을 열고 편집한 뒤 저장 재열기 페이지를 비교한다. 기존 페이지 캐시는 각 엔진 인스턴스가 소유한다. 별도 렌더 경로를 추가할 필요가 없는지 두 경계에서 검사했다.

- 도메인 회귀는 HWP·HWPX에서 새 편집 사본의 저장 위치에 읽을 수 있는 예전 복구 바이트를 제공한다. 옛 사본은 정상적으로 열리고 복구 페이지와 일치하지만 새 편집 페이지와는 불일치하므로 `PreflightReadback`으로 거절된다. 활성 문서의 직렬화 바이트와 페이지가 유지되고 Undo가 생기지 않는다.
- Preview 회귀는 디스크에 두 형식의 복구 초안을 게시한 뒤 저장소를 다시 열어 복구한다. 원본에서 승인한 결과는 새 복구 문서에서 `StaleDocument`이고, 복구 직후의 승인은 같은 문서의 후속 수동 편집 뒤 `StaleRevision`이다. 두 실패 후 현재 페이지·커서·선택을 대조한다. 새 승인만 활성 문서의 렌더를 갱신하고 한 번의 Undo와 Redo로 수동 편집 상태와 승인 결과를 오간다. 새 경로에 같은 형식으로 저장해 별도 Preview로 다시 열고 원본·게시된 초안 바이트를 대조한다.

고정 엔진 `51a97fdb577378f1`과 준비 매니페스트의 패치 254개를 검증했다. `TEMP`와 `TMP`는 이 worktree의 `build/g068/profiles`를 가리킨다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/g068/target --bin jueony-editor-native --no-run
```

빌드한 `src/main.rs` 테스트 바이너리에 `agent_review::tests`와 `preview::tests::g068`를 각각 `--nocapture`로 전달한다. 이 검증은 네이티브 제품 도메인과 Preview를 실행한다. 실제 Win32 입력·포커스와 외부 공급자, 실제 프로필, OS 비정상 종료는 이 실행 범위에 포함하지 않는다.

Agent 22건과 Preview 1건이 통과했다. 빌드·실행 로그와 양형식 원본·복구본·저장 사본 SHA-256은 `build/g068/build.log`, `build/g068/agent_review-tests.log`, `build/g068/preview-tests-g068.log`에 기록했다. 두 경계에서 기존 구현이 기대대로 동작해 회귀와 근거만 추가했다.
