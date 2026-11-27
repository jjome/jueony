# NR-21 N031 · 63차 시드 제안의 합성 구역 수정

고정 기준 `e8888da99c66c9a88f0aa1a348fbdc61f2ff77f4`. 63차 원시 stderr의 SHA-256은 `9cf4101fe592a3ebf8fdf1486b1677650fdf1177451b6c01b7064b762e62feee`다. 루프백 수신기가 두 번째 연결을 기다리다 WinSock 10035를 냈고 후속 모달 드라이버의 단계는 2가 아닌 0이었다. 원시 로그를 그대로 두었다.

고정 시험은 활성 문서의 두 번째 구역(인덱스 1)을 선택하고 주소 시드의 동일 구역을 검증한다. 그러나 새 양성 응답은 인덱스 0의 문단을 제안했다. `ApprovedReadSeed::proposed_paragraph`는 승인 목록 밖 주소를 걸러내므로 번호 창에 초깃값이 생기지 않는다. `drive_seed_followup`는 이 경우 초깃값 0을 직접 입력하지 않고 단계 0에서 기다리다가 취소한다. 단계 0은 모달 응답 성공 횟수이며, 모달이 열리지 않았다는 증거가 아니다. 초기 시드 응답의 표시와 기존 승인 대조를 지나므로 이 실패를 정책·자격증명·모듈 시작 실패로 분류할 근거가 없다.

양성 시료의 응답 구역을 1로 바꾸고, 재전송된 시드에 해당 주소가 있는지와 제품의 제안 슬롯을 모달 구동 전에 확인한다. 기존 초깃값을 실제 HWND에서 읽는 검사, 별도 전송 확인, 정확한 localhost 포트·payload, 자동 연결 0건·후속 1건과 원본 보존은 유지한다. 제품 변경은 없다.

```powershell
& $testExe --exact window::window_model_agent_test::window_local_chat_test::n030_seed_menu_sends_only_active_section_addresses_to_reviewed_loopback --include-ignored --test-threads=1 --nocapture
```

`git diff --check`를 통과했다. Cargo·링크·HWND 재실행은 통합 슬롯에 남겼다.
