# NR-26 120차 지정 Win32 검수

정규 엔진 259 `41f7050456583572`, 동결 앱 `1d1f9eeec0b6ac821dc8f1172e703b6f0cba594e`. 최초의 비교는 Git 속성에 따라 달라진 줄끝을 원시 지문으로 비교해 컴파일 전에 중단됐다. 동결 Git blob과 파일을 정규화해 같은 입력임을 확인했다. 새 Windows GNU locked/offline/jobs 1 격리 EXE의 SHA-256은 `1ec839ade2298a95922488c678c2a700c684c3a8f6eb178e62872145876ac398`이다.

첫 실행의 네 exact는 `0x80070005`로 제품 동작에 도달하기 전에 격리 데스크톱 단계에서 중단됐다. 같은 봉인 EXE를 이전 승인된 격리 실행 방법으로 재실행했다. 원시 `build/nr26/preserved-batch120-approved-hwnd`의 `results.json` SHA-256은 `dcce486b1b0838c9b5d0f564c0ccae3bb54e658b397e3c413e26517116be8e23`이다.

## N029 승인된 셀 편집과 명명 이력

`window::history_comparison::tests::agent_approved_named_history_keeps_cell_owner_when_body_text_matches`는 부모와 격리 자식 각각 실제 1건, 종료 0이었다. HWP와 HWPX에서 같은 문구를 가진 본문과 2행 2열 셀 중 셀만 승인 편집했다. 편집 문서를 저장하고 명명 저장본과 비교한 뒤 정확한 구역·쪽·셀 주소로 이동했다. 승인 취소, 승인 후 업무 전환에 따른 차단, 업무 변경 뒤 오래된 이동 거절, Undo/Redo와 저장 이력 바이트 보존을 함께 확인했다. 현재 문서와 명명 저장본은 각각 기록한 해시로 구분됐다. 비교 창 자체의 [118차 구조 구분 검증](nr-26-batch118-application.md#n029-본문과-표-셀의-같은-문구)에 승인 이력 경로를 더했다.

## R12 모델 호출 경계의 현재 실측

같은 승인 실행에서 N032 읽기 재계획 exact는 통과했다. `native_agent_candidate_menu_bounded_calls`는 합성 TCP 접속의 `10054`에서, `native_agent_candidate_menu_delayed_document_identity`는 요청 시 리비전이 현재인지 대조하는 단언에서 중단됐다. 두 실패는 최초 데스크톱 접근 오류 이후 실제 시험의 별도 결과다. 동일 엔진의 기존 소스에서 같은 표적을 대조하고 있으며 R12 호출 경계 변경은 보류했다.

## G099 역할별 두 문단 투영

분리한 HWP·HWPX 시료를 정규 259 래퍼로 검증했다. 처음 패치는 테스트 헬퍼의 let chain이 Rust 2021에서 컴파일되지 않았다. 시험 코드의 조건을 그대로 두고 `match`로 옮긴 보정 패치 SHA-256은 `d6534cb2b209001d0f2615e3b1637780ea0d62380e8f7085878c935f856b46a6`이다.

보정판의 실제 7건 중 양형식 직속 머리말·꼬리말, 논리 방향과 구분자, 범위 밖 내용, 복합 본문 소유자 거절 등 5건이 통과했다. HWP·HWPX 루트 각주 2건은 모두 쪽의 각주 소유자와 본문 표지, 문단별 스타일과 기하를 찾았다. 렌더러에서 확인한 두 문단 문자열은 `1) 가🙂`와 `라😀끝다`였고, 시험의 엄격한 전체 텍스트 대조에서 중단됐다. 해당 두 각주 시험의 제품 투영 호출과 원본 보존 단언은 미도달이다. 자동 번호와 원시 본문을 정확히 대조하는 후속 시험을 준비한다.

봉인 EXE SHA-256 `5756c2cfd5548547dad63ab4a9e765cc332ed12cb38c63ddb659fd095e3a38bf`. 원시 `build/nr26/preserved-batch120-g099`, `results.json` SHA-256 `5f28ba149d95b719444e596408806e62176b249ae6179b5fd99438c283d039a5`.

## 120차 실제 실행 집계

격리 앱 2/4, R04 라이브러리와 파일 3/3, N007 래퍼 2/2, G099 보정 래퍼 5/7으로 지정 16건 중 12건이 통과했다. R04 입력 오류는 같은 동결 소스의 양형식 파일 시험에서도 1건 종료 0이었다. [R04 투영과 입력 오류](nr-02-r04-invalid-table-dimensions.md) · [N007 다쪽 투영과 거절](nr-12-n007-native-scope.md#120차-두-쪽-표의-원본과-반복-투영)

정규 엔진 2,118개 파일과 각 폐기 사본의 입력 및 이전 원시 지문을 단위별로 확인했다. 로컬 최종 영수증 `build/nr26/preserved-batch120-approved-hwnd/final-receipt.json`의 SHA-256은 `3d3ae2a9c66239f71ff89a869ff70b0109379ef7b0060a28a8c8e4c224b17f2e`다.
