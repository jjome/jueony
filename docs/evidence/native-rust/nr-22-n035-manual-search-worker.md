# NR-22 N035 수동 검색 작업자 검증

기준은 `a702a5b93368fc6cf1f5126c3ec8a5a22bee4b24`이다. 테스트용 단일 자료 작업자가 선택된 `NativeSources`의 소유권을 받아 읽기, SHA-256, 파싱, 색인 및 검색을 수행한다. 편집기와 문서 핸들은 작업 스레드에서 생성하고 폐기한다. 작업 완료는 길이가 1인 채널로 가져오며 대기 중에도 메시지 큐를 처리할 수 있다.

완료를 수락할 때 요청 세대가 다르면 파일을 다시 읽기 전에 거절한다. 이어 기존 프로필·업무/채팅 개정과 연결 폴더 검사를 사용하고, 승인된 상대 경로에서 다시 얻은 SHA-256 및 파일 ID를 비교한다. 합성 HWPX 시험은 실제 파일을 읽은 reader를 채널로 지연시킨 상태에서 Win32 스레드 메시지 두 건을 처리한다. 정상 인용 한 건, 이전 세대의 재읽기 없는 거절, 동일 바이트의 다른 파일 거절, 대화상자 수명 종료를 모사한 수신자 폐기, reader 지연 중 폴더 연결 철회를 확인한다. 이미 시작된 OS 읽기는 중단시키지 않으며 폐기 이후의 완료는 전달하지 않는다.

제품 대화상자는 기존 수동 경로를 유지한다. 이 작업자 시험의 최종 원본 대조는 전체 파일 읽기를 동반하므로 UI 메시지 처리기에서 호출하면 지연이 다시 발생한다. 제품 연결에는 작업 스레드에서 최종 검증하고 게시까지 원본과 연결 경로를 고정할 읽기 전용 핸들 경계, 현재 요청 세대 및 스코프를 확인하는 UI 완료 처리, 대화상자 종료 시 수신자 폐기가 필요하다. 실제 제품 대화상자 닫기와 자동 갱신은 이번 검증에 포함되지 않았다.

고정 256패치 엔진 `2d33cc40da36477e`와 Windows GNU 캐시에서 재현한다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native linked_worker_keeps_message_queue_live_and_rejects_stale_completion -- --test-threads=1 --nocapture
```

기존 `package-27e4b1bc` 캐시, Rust 1.93.1, 링크 전 가용 메모리 6,472,336 KiB에서 작업트리의 `clipboard.rs`, `reference_approval.rs`, `reference_selection_dialog.rs`를 가져오는 표적 하니스만 링크했다. Windows에서 `build/n035-worker/worker-tests.exe linked_worker_keeps_message_queue_live_and_rejects_stale_completion --test-threads=1 --nocapture`를 실행해 1건 성공, 0건 실패, 29건 필터링, 0.07초를 확인했다. 로그는 `build/n035-worker/test.log`에 있다.
