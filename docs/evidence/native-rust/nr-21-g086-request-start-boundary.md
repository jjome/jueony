# NR-21 G086 요청 시작과 취소 경계

고정 기준 `47baa048922e73b448acf3af8d35a5b032a16133`에 기존 `011a46e6` 반복 하니스를 이식했다. 정규 1702는 기존 전송 확인·N045·최종 편집 승인 경로에서 최대 3회, 누적 입력 12,000자, 전체 120초를 표시한다. 합성 경로에서 두 번 또는 세 번의 설정을 검증한다.

UI는 현재 요청의 작업 ID, 탭, 편집기, 리비전 및 선택이 일치하는 경우에만 다음 호출의 단회 토큰을 전달한다. 작업 스레드가 토큰을 소비하는 시점이 시작 승인 경계다. UI가 관측한 변경은 같은 잠금에서 토큰을 무효화하고 기존 WinHTTP 취소 신호를 설정한다. 변경이 먼저 기록되면 이미 전달된 토큰도 소비할 수 없다. 소비가 먼저 끝났으면 진행 중인 연결에 취소를 전달한다. WinHTTP에는 실제 전송 직전에도 기존 취소 검사가 있다. 이미 보낸 바이트는 되돌릴 수 없다.

UI는 잠금으로 승인·무효화 상태만 다룬다. 네트워크 응답을 기다리는 작업은 별도 스레드가 담당한다. 제품 코드의 대상 확인은 입력·탭 변경 등 처리된 창 메시지 후와 다음 허가 직전에 실행된다.

정식 엔진 `14adbbf83c779371`의 기존 Windows GNU 캐시를 사용했다. 작업트리 `build/rhwp-wrap/n045-app/g086-consume`에 하니스 링크 스크립트와 로그가 있으며, 합성 입력과 폐기용 프로필만 사용한다.

```powershell
& $testBinary --ignored native_agent_candidate_menu_bounded_calls --nocapture --test-threads=1
& $testBinary candidate_request_permit_is_revoked_before_consumption --test-threads=1
& $testBinary bounded_body_candidate_input_budget_counts_all_rounds --test-threads=1
cargo check --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native
```

일반 Cargo 확인과 단위 표적 두 개가 통과했다. 합성 Win32 하니스는 HWP/HWPX 각각 11개 사례를 통과했다. 두 번째 요청을 서버가 받은 뒤 응답을 지연시키고 실제 왼쪽 화살표 입력으로 선택을 바꿨다. UI 처리 직후 취소가 설정됐고, 서버가 불완전 응답을 보내는 중 연결 종료를 관측했다. 세 번째 요청과 편집 검토는 없었다. 앞선 경합은 선택·리비전 변경 후 두 번째 요청이 없고, 다른 탭 전환 후 세 번째 요청이 없는 것을 확인했다. 동일 형식 재열기와 승인 변경 한 번 Undo도 유지됐다.

최종 하니스 로그는 `final/native_agent_candidate_menu_bounded_calls.log`, 일반 검사 로그는 `cargo-check.log`다. 실제 공급자나 운영 자격 증명으로 검증하지 않았다.
