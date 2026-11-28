# NR-26 120차 지정 Win32 검수

정규 엔진 259 `41f7050456583572`, 동결 앱 `1d1f9eeec0b6ac821dc8f1172e703b6f0cba594e`. 최초의 비교는 Git 속성에 따라 달라진 줄끝을 원시 지문으로 비교해 컴파일 전에 중단됐다. 동결 Git blob과 파일을 정규화해 같은 입력임을 확인했다. 새 Windows GNU locked/offline/jobs 1 격리 EXE의 SHA-256은 `1ec839ade2298a95922488c678c2a700c684c3a8f6eb178e62872145876ac398`이다.

첫 실행의 네 exact는 `0x80070005`로 제품 동작에 도달하기 전에 격리 데스크톱 단계에서 중단됐다. 같은 봉인 EXE를 이전 승인된 격리 실행 방법으로 재실행했다. 원시 `build/nr26/preserved-batch120-approved-hwnd`의 `results.json` SHA-256은 `dcce486b1b0838c9b5d0f564c0ccae3bb54e658b397e3c413e26517116be8e23`이다.

## N029 승인된 셀 편집과 명명 이력

`window::history_comparison::tests::agent_approved_named_history_keeps_cell_owner_when_body_text_matches`는 부모와 격리 자식 각각 실제 1건, 종료 0이었다. HWP와 HWPX에서 같은 문구를 가진 본문과 2행 2열 셀 중 셀만 승인 편집했다. 편집 문서를 저장하고 명명 저장본과 비교한 뒤 정확한 구역·쪽·셀 주소로 이동했다. 승인 취소, 승인 후 업무 전환에 따른 차단, 업무 변경 뒤 오래된 이동 거절, Undo/Redo와 저장 이력 바이트 보존을 함께 확인했다. 현재 문서와 명명 저장본은 각각 기록한 해시로 구분됐다. 비교 창 자체의 [118차 구조 구분 검증](nr-26-batch118-application.md#n029-본문과-표-셀의-같은-문구)에 승인 이력 경로를 더했다.

## R12 모델 호출 경계의 현재 실측

같은 승인 실행에서 N032 읽기 재계획 exact는 통과했다. `native_agent_candidate_menu_bounded_calls`는 합성 TCP 접속의 `10054`에서, `native_agent_candidate_menu_delayed_document_identity`는 요청 시 리비전이 현재인지 대조하는 단언에서 중단됐다. 두 실패는 최초 데스크톱 접근 오류 이후 실제 시험의 별도 결과다. 동일 엔진의 기존 소스에서 같은 표적을 대조하고 있으며 R12 호출 경계 변경은 보류했다.
