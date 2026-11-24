# NR-21 G086 및 A044/A045 동의 통합

기준은 `618855bc`다. `65330e38`까지의 G086 후보 세 커밋을 이식했다. 이식에서는 기존 A044 단색 배경과 A045 바탕쪽 선의 등록, 고정 목적지/스키마와 전송 동의, 별도 편집 승인 경로를 유지했다.

G086의 창 메시지 후 검사에 문단 엔진 조회가 포함돼 있었다. 이제 기존 캡처에서 UTF-8 범위가 검증됐던 동일 리비전에서 탭, 편집기, 문단, 캐럿·앵커 좌표를 비교한다. 최종 승인 경계에는 기존 스냅샷 검사를 유지했다. 중첩 메시지에서 미리보기나 탭을 빌릴 수 없으면 후보 호출을 보수적으로 취소한다. 예를 들어 대상이 바뀌지 않은 재진입도 미리보기를 확인할 수 없으면 취소될 수 있다.

토큰 소비와 UI 무효화는 같은 짧은 잠금에서 순서가 정해진다. WinHTTP 작업은 그 잠금을 넘겨받은 채 응답을 기다리지 않는다. UI는 기존 취소 플래그를 설정하고, 허가 전달에는 비차단 채널 전송을 사용한다. 작업 스레드는 `WinHttpSendRequest` 직전 기존 예산·취소 검사를 거치며, 25ms 간격을 상한으로 둔 콜백 대기를 빠져나올 때 핸들을 닫는다. 토큰 소비 후 실제 WinHTTP 호출까지 시간이 있을 수 있다. 이미 시작한 요청은 취소 대상이며 이미 전송된 바이트는 회수할 수 없다.

혼합 검수는 하나의 현재 Win32 시험 바이너리에서 각 표적을 독립 프로세스·폐기용 프로필로 실행한다. G086에서는 미리보기를 가변으로 빌린 상태에서 중첩 `WM_MOVE`를 보내 다음 요청이 없는지 확인한다. 진행 중 2번째 호출의 연결 종료와 A044/A045의 기존 전송·편집 동의 대조도 같은 바이너리에서 확인한다. 운영 연결은 사용하지 않았다.

정식 255패치 엔진 `14adbbf83c779371`의 기존 캐시와 Rust 1.93.1 Windows GNU를 사용한다. `build/rhwp-wrap/n045-app/g086-mixed/build-harness.ps1`과 같은 디렉터리의 로그를 참조한다.

```powershell
cargo check --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native
& $testBinary --ignored native_agent_candidate_menu_bounded_calls --nocapture --test-threads=1
& $testBinary --ignored native_openai_a044_solid_background_menu --nocapture --test-threads=1
& $testBinary --ignored native_openai_a045_master_line_menu --nocapture --test-threads=1
& $testBinary candidate_request_permit_is_revoked_before_consumption --test-threads=1
```

일반 Cargo 검사와 네 표적이 통과했다. 양형식 합성 사례는 G086 24개, A044 10개, A045 16개였으며, G086의 중첩 상태에서는 두 번째 전송과 비교창·Agent Undo가 없었다. A044/A045는 잘못된 인자, 편집 거절, 탭·리비전 변경 및 적용을 대조했고, A045는 추가로 전송 거절과 보호된 바탕쪽을 검증했다. 같은 실행 파일을 사용했으며 세 메뉴를 한 창에서 동시에 실행하는 검사는 하지 않았다.
