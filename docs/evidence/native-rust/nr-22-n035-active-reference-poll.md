# NR-22 N035 연결 HWP/HWPX 전경 갱신 검토

기준은 80ce5841e723bfbe2e8875604343f5902248040d다. 실험 커밋 376e4bf7c44ef448b75404127f10a1ff730b427d에서 5초 타이머가 UI 스레드에서 최대 32 MiB를 읽고 SHA-256을 계산했으며, 안정 판본의 재검색도 같은 스레드에서 실행했다. 이 커밋의 후속은 해당 자동 경로를 제거하고 기존 명시적 새로고침만 유지한다.

인용을 선택할 때 색인 원본의 같은 핸들에서 얻은 파일 ID를 함께 묶는다. 승인 전후에 사용자의 업무 범위를 다시 확인하고 파일 ID와 SHA-256이 일치하는지 대조한다. 동일 바이트의 다른 파일을 승인 중 같은 경로에 놓으면 전송 데이터 생성이 거절되어야 한다.

자동 갱신의 최소 선행 조건은 다음과 같다.

- 단일 작업에 프로필·업무 및 채팅 개정·승인된 폴더와 상대 경로·검색 요청 세대를 넘기는 소유 작업 입력이 필요하다. UI 수명에 묶인 자료 리더와 가변 색인을 직접 공유하면 닫기나 새 검색이 작업 완료에 종속된다.
- 작업자가 파일을 열고 해시를 계산하며 안정 스냅샷을 확인한 뒤 추출과 순위를 계산해야 한다. 동일 파일 ID·지문은 재추출하지 않는다. 동일 바이트의 새 파일 ID는 블록을 재사용하면서 전 세대 인용을 만료시킬 수 있어야 한다. 현재 ReferenceIndex::refresh는 가변 색인과 파서의 문서 핸들을 동시에 요구하므로, 비용 있는 파싱·검색을 옮기려면 준비된 결과를 전송하거나 작업자가 색인을 소유하는 경계가 필요하다.
- UI는 완료를 기다리지 않고 한 작업만 예약한다. 개정·연결·요청 세대·파일 ID 및 지문 검증이 모두 살아 있는 결과만 반영하고, 이후에도 현재 원본 재확인을 유지한다. 이 경계가 생기면 채널로 지연 reader를 정지한 동안 UI 명령이 진행되는지, 닫기·전환·철회·새 요청 이후 방출된 완료가 버려지는지 검증한다.

Windows GNU와 고정 256패치 엔진 2d33cc40da36477e에서 재현하는 표적이다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native linked_ -- --test-threads=1 --nocapture
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native approved_workspace_source_is_rechecked_for_external_changes -- --test-threads=1 --nocapture
```

Win32 원본 창 테스트는 합성 HWP와 HWPX를 수정한 뒤 실제 대화상자 프로시저에 WM_TIMER를 보내 추가 원본 읽기와 이전 결과 갱신이 없는지 확인한다. 이어 명시 새로고침, 공유 잠금, 삭제, 재추가 및 업무 전환을 확인한다. 승인 테스트는 내용 변경과 동일 바이트 파일 교체를 각각 검사한다. 지연 작업자 검증은 위 작업 경계가 마련될 때의 후속 검증이다.

Windows에서는 기존 `package-27e4b1bc` 256패치 캐시와 Rust 1.93.1을 사용했다. 물리 메모리 4,152,268 KiB에서, 이 작업트리의 `clipboard.rs`, `reference_approval.rs`, `reference_selection_dialog.rs`를 가져오는 하니스만 링크했다. `build/n035-active-refresh/refresh-tests.exe linked_ approved_workspace_source_is_rechecked_for_external_changes --test-threads=1 --nocapture` 결과는 13건 성공, 0건 실패, 16건 필터링, 2.24초였다. 출력은 `build/n035-active-refresh/test.log`에 있다. `git diff --check`도 통과했다.
