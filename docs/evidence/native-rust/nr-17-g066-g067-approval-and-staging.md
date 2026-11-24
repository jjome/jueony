# NR-17 G066·G067 승인 스냅샷과 부분 저장 거절

고정 기준은 `9d255e6e06766b96e3ba48f92356bef4ff174d3b`이다. 이미 승인 라운드와 편집기 ID, 문서·리비전, 선택 범위, 문단 해시를 확인한다. 묶음 편집은 네이티브 체크포인트로 원복하고 완료된 경우에만 Undo에 기록한다. 같은 형식의 임시 사본을 저장·재열기하는 G065 검사도 기준에 포함돼 있다.

승인 사본 검사 전후에 기존 파일 연결의 ID와 디스크 바이트를 다시 확인한다. 그 사이에 원본이 바뀌거나 사라지면 이전 승인을 적용하지 않는다. 읽기 권한이나 공유 잠금으로 확인할 수 없는 경우는 별도 오류로 표시한다. 새 문서와 원본에 연결되지 않은 복구본은 기존 승인 흐름을 따른다.

파일 저장소는 임시 파일을 동기화한 뒤 게시 전에 길이와 바이트를 읽어 확인한다. 동일 경로에 기존 파일이 있어도 짧거나 손상된 임시 파일로 교체하지 않는다. 원래의 게시 후 읽기 검증과 기준 파일 ID·해시 확인은 계속 적용된다. 외부 쓰기와 최종 교체 사이의 운영체제 수준 CAS나 게시 후 장치 오류의 원상 복구는 이 변경 범위 밖이다.

검증은 worktree의 `build/g066-g067/profiles` 임시 경로와 검증된 엔진 `51a97fdb577378f1`을 사용했다. 저장소 단독 하니스는 Windows GNU `rustc --test --edition=2024`로 현재 `storage.rs`와 기존 로컬 빌드의 `tempfile`·`sha2`를 링크했다. 테스트 15건이 통과했다. 부분 쓰기 후 권한 오류, 오류를 반환하지 않은 짧은 쓰기, 동일 길이의 잘못된 쓰기에서 원본 바이트와 저장 기준이 유지됐고 임시 파일이 정리됐다. 이후 같은 파일 연결에서 저장을 재시도해 성공했다. 로그는 `build/g066-g067/storage-targeted.log`에 있다.

오프라인 Windows GNU 앱 빌드와 앱 바이너리에서 Agent 21건, Preview 1건, 네이티브 저장소 15건이 통과했다. HWP·HWPX에서 승인 후 외부 저장, 사본 저장 중 외부 교체, 정상 저장한 사본의 8바이트 절단을 각각 재현했다. 오래된 승인이 거절됐고 파일 연결, 활성 본문, 수정 표시, 커서·선택 및 기존 Undo가 유지됐다. 중간 도구가 보호된 위치에서 실패하면 앞선 도구의 편집을 원복하는 기존 회귀도 통과했다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/g066-g067/target --lib --bin jueony-editor-native --no-run
```

위 빌드의 `src/main.rs` 테스트 바이너리에 `agent_review::tests`, `preview::tests::stale_disk_approval`을 각각 전달하고 `src/lib.rs` 테스트 바이너리에 `native_storage::tests`를 전달한다. 모두 `--nocapture`로 실행했다. 로그는 `build/g066-g067`의 `build.log`, `agent_review-tests.log`, `preview-tests-stale_disk_approval.log`, `native_storage-tests.log`에 있다. ModelSession·공유 Window 통합, 실제 외부 계정과 장치 장애는 이 실행에서 검증하지 않았다.
