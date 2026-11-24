# NR-21 G086 후속 전송의 대상 확인

기준 `2ed35d81`에 `18fe24e9`의 제한 호출 후보를 먼저 이식했다. 1702 메뉴의 합성 반복 경로에서 작업 스레드는 미리 승인된 횟수·누적 입력·전체 시간 안에서 실행한다. 두 번째 또는 세 번째 전송 전에 작업 ID와 연결된 단회 응답 채널로 현재 Win32 UI 상태를 확인한다. 원래 탭, 편집기, 선택 또는 문서 리비전이 달라졌으면 허용 응답을 주지 않고 후보 비교도 열지 않는다. 취소, 확인 대기 시간 소진, 채널 종료도 호출을 종료한다.

UI 확인과 작업 스레드의 WinHTTP 진입 사이에는 스케줄링 간격이 있다. UI가 허용을 보낸 뒤 전송 직전에 변경이 생기는 경계까지 막았다고 확인할 수 없어서 정규 1702의 반복 호출 활성화는 보류했다. 일반 실행은 기존 단일 응답 경로를 사용한다. 운영 접속은 실행하지 않았다.

정식 엔진 `14adbbf83c779371`의 동일 Windows GNU 캐시로 표적 하니스를 링크했다. 재현 스크립트와 로그는 `build/rhwp-wrap/n045-app/g086-dispatch`에 있다. 폐기용 프로필과 합성 문서만 사용한다.

```powershell
& $testBinary --ignored native_agent_candidate_menu_bounded_calls --nocapture --test-threads=1
& $testBinary bounded_body_candidate_input_budget_counts_all_rounds --test-threads=1
cargo check --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native
```

일반 Cargo 확인 및 누적 문자 예산 단위 검사가 통과했다. 최종 Win32 하니스는 HWP/HWPX에서 각각 10개 사례를 통과했다. 응답을 묶어 둔 채 선택 또는 리비전을 바꿨을 때 두 번째 요청이 없었고, 같은 본문·버전 값의 다른 탭으로 바꿨을 때 세 번째 요청이 없었다. 그 경우 비교창과 Agent Undo가 생기지 않았다. 최종 편집 거절과 승인 뒤 단일 적용·같은 형식 사본 재열기·Undo도 확인했다. 실행 로그는 `final/native_agent_candidate_menu_bounded_calls.log`, 일반 검사 로그는 `cargo-check.log`다.
