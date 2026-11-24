# NR-17 G067 승인된 본문 편집의 재렌더 원복

고정 기준은 `24369ef1`이다. 기존 같은 형식 사본 사전 검사와 파일 게시 전 바이트 검증은 유지한다. 기준의 승인 본문 편집은 라이브 편집과 이력을 먼저 확정한 뒤 Preview 페이지를 계산했다. 커서 페이지와 첫 페이지가 모두 실패하면 새 본문은 남고 Preview 페이지가 비워질 수 있었다.

승인된 본문 묶음 편집의 기존 체크포인트 안에서 라이브 후보의 커서 페이지를 계산하고 검증한다. 첫 페이지 대체 경로도 실패하면 체크포인트를 복원한 뒤 오류를 반환한다. 성공할 때만 리비전과 Undo를 기록하고 검증된 페이지를 Preview에 전달한다. 실패 전의 Preview 페이지와 커서·선택·수정 상태는 유지된다.

회귀는 합성 HWP·HWPX를 열고 수동 편집 두 건을 만든 다음 한 건을 Undo해 양방향 이력을 준비한다. 실제 승인 사본 검사를 통과한 뒤 라이브 후보의 렌더에 승인 본문이 있는지 확인하고 두 페이지 검증을 모두 실패시킨다. 이전 본문·페이지·리비전·dirty·선택·커서·파일 연결과 원본 바이트를 확인한다. 이전 Undo와 Redo를 각각 실행한 뒤 새 승인으로 정상 재시도한다. 재시도는 한 단계로 Undo·Redo되고 같은 형식의 별도 사본을 다시 열어 같은 페이지를 확인한다.

검증 도구는 Windows GNU 오프라인 Cargo와 준비 엔진 `51a97fdb577378f1`이다. 준비 매니페스트와 패치 254개 해시를 확인했다. `TEMP`와 `TMP`는 worktree의 `build/g067-render/profiles`를 가리킨다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/g068/target --bin jueony-editor-native --lib --no-run
```

앱 테스트 바이너리에 `agent_review::tests`, `preview::tests::g067`, `preview::tests::g068`을, 라이브러리 테스트 바이너리에 `native_storage::tests`를 각각 `--nocapture`로 전달한다. Win32 화면 그리기 장치의 실제 실패나 체크포인트 복원 자체의 실패는 이 테스트 범위 밖이다.

Agent 22건, Preview G067·G068 각 1건, 저장소 15건이 통과했다. 로그는 `build/g067-render` 아래의 `build.log`, `agent_review-tests.log`, `preview-tests-g067.log`, `preview-tests-g068.log`, `native_storage-tests.log`에 있다.
