# NR-22 N035 · 검색창 변경 알림 연결

기준 `87899e26f8004a188ff4f5df1eed1c29c3bae3b7`. [작업자용 Win32 포트](nr-22-n035-linked-observer-port.md)를 명시 선택한 동일 부모의 HWP·HWPX·XLSX 세 개 이하가 있는 현재 검색창에 연결한다. 최초 수동 검색이 완료된 뒤만 감시를 시작한다. 경로 열기, 알림 대기, 취소 및 Win32 완료 회수는 별도 작업자가 소유한다. 창의 100 ms 타이머는 용량 1인 채널만 확인한다.

알림은 동일 세대의 기존 확인 작업을 예약할 수 있으며 실행 중 작업 한 건과 합쳐진 후속 한 건만 둔다. 두 안정 관측, 파일 ID·SHA, 단계별 64 MiB 읽기 한도, 원본과 승인 범위의 게시 직전 확인은 기존 확인 큐가 계속 담당한다. 변경 큐가 끊기거나 디렉터리 정체성이 달라지면 알림 타이머만 종료한다. 기존 5초 타이머는 계속 동작한다.

유휴 작업자는 100 ms 커널 대기마다 프로필을 새로 읽지 않는다. 유휴 범위 확인 간격은 1초이며, 선택 파일 알림 직전에는 항상 다시 확인한다. 창 닫기나 검색 세대 변경에서는 UI가 취소 플래그를 설정하고 즉시 반환한다. 다른 프로세스에서 프로필을 변경한 경우 작업자가 다음 범위 확인에서 알림을 폐기하며, 그 사이 기존 확인·인용 승인 가드가 계속 적용된다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- native_three_source_auto_refresh_keeps_order_and_recovers_from_budget_stop --ignored --test-threads=1 --nocapture
```

Windows 제품 테스트 바이너리 한 번 링크 후 실제 격리 HWND 표적 2건과 작업자·프로세스 재시작 회귀 3건이 통과했다. 동일 크기·시각의 XLSX 수정은 기존 5초 타이머를 호출하지 않고 알림과 작업자 완료만으로 발표됐다. 미선택 파일 이벤트는 결과에 영향이 없었다. 감시 중 폴더 이름을 바꾸고 빈 경로에 새 폴더를 만든 경우 이전 폴더의 알림으로 게시되지 않았고, 기존 타이머로 새 폴더의 원문을 확인했다. 예산 초과의 이전 인용 제거·수동 복구와 유휴 감시 중 승인 철회를 확인했다. 감시가 요청된 HWND의 닫기와 알림 큐 확인은 하니스에서 각각 1초 안에 반환했다. 다른 채팅에서 이전 XLSX 승인 거절은 기존 HWND 회귀로 확인했다.

실제 Win32 타이머 메시지를 직접 구동했으며 5초 실시간 간격, 프로필 읽기 횟수 계측, 커널 알림 버퍼의 강제 넘침은 실행하지 않았다. 유실 시의 타이머 경로는 이전 감시 경로가 옮겨져 새 경로에서 알림을 받지 못하는 경우로 검증했다.

- `build/nr22-n035-observer-ui/observer-ui.log` SHA-256 `b4d1ee1932cc515c6117a8041967a8888112c3c8502de0590d02934a71d5e125`
- `build/nr22-n035-observer-ui/observer-regressions.log` SHA-256 `6f6873ec69a99fe9c79dc9cad3407fe89606dd693fc1dd4a48f051f2c5392716`
