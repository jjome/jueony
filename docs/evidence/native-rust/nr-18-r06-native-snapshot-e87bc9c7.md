# NR-18 R06 네이티브 업무·채팅 저장 포트

기준 `e87bc9c7344cf212c70d679b03be7c6d3210f118`. [R06 아키텍처 기록](../../features/16-architecture-and-validation.md#r06)의 IndexedDB 구현과 [마이그레이션 표](../../native-rust-migration.csv)의 네이티브 부분 상태를 대조했다. 네이티브는 하나의 JSON 스냅샷에 업무별 채팅·선택·폴더를 보존한다. `WorkspaceStore::apply`, `attach_folder`, `detach_folder`는 공용 writer 잠금과 저장 바이트 비교를 거쳐 현재 상태의 사본을 갱신하고 원자적으로 게시한다. 오래된 핸들은 변경 대상이 달라도 `StaleState`로 거절된다. 명시적으로 새로 읽은 후 다른 영역을 변경하면 최신 변경을 보존한다. 업무와 채팅의 표시 이름은 소유권 키가 아니며 동일 대상 경합은 ID와 스냅샷 비교로 검출한다.

공개 저장 포트 회귀에서 두 핸들을 열어 채팅을 게시한 뒤 오래된 업무 이름·폴더 쓰기를 거절한다. 새로 읽어 업무 이름을 바꾸고 같은 업무에 대한 오래된 이름 쓰기를 거절한다. 다시 읽어 폴더를 추가한 뒤 오래된 폴더 해제를 거절한다. 각 거절 직후 저장 바이트를 대조하고, 새 저장 핸들에서 업무 A의 활성 채팅과 메시지·이름·폴더를 확인한다. 업무 B 전체와 채팅·폴더 교차 조회 거절, 양쪽 원본 바이트를 확인한다. 수정이 필요한 저장 동작은 발견되지 않았다.

[기존 Win32 채팅 이름 변경 및 새 프로세스 재열기](r06-stale-workspace-chat-save.md), [폴더 창의 오래된 업무 거절](nr-18-r06-folder-manager-b98046b8.md), [12차 Win32 통합](nr-26-58651aa91-batch12-integration.md)은 대화상자와 업무 전환의 보완 근거다. 이번 실행은 저장 포트의 변경 조합과 재열기까지 입증한다. 기존 Win32 검수를 다시 실행하거나 두 GUI 창에서 동시에 쓰지는 않았다.

Windows GNU의 공식 257패치 `ccf528d99a449241` 29차 캐시에 있는 제품 RLIB를 사용했다. 동일 엔진의 공식 릴리스 `7942101f`와 비교한 `apps/editor-native/src/workspaces` 소스 차이는 없었다. RLIB SHA-256은 `500804641080c071850c76c794a81fc373b4cadb9bf60e2e639040199dd127cd`다. 새 통합 테스트만 직접 링크해 1건 통과, 실패 0건(0.14초)이었다. `build/rhwp-wrap/r06-port-e87bc9c7/run.ps1`, `run.log`에 재현과 결과가 있다.

```powershell
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --test native_workspace_snapshot_r06 -- --exact native_r06_stale_and_refreshed_writes_preserve_workspace_slices
```
