# NR-21 N031 · 승인 범위의 JSON 읽기 포트

기준 `14b84c5202e63c5749aa6e8d5537d8ab0f5cd808`. 제품 Win32의 선택 읽기는 로컬 관찰을 한 번 표시한다. 결합 배치 메뉴는 선택과 배치를 한 번씩 관찰해 한 요청을 보내며, OpenAI 읽기 제안은 단일 관찰과 별도 동의가 필요한 503 재계획 한 번을 제공한다. 로컬 Chat Completions 읽기 시드는 주소 또는 승인된 범위 입력을 한 번 전송한다. 이 메뉴들은 모델이 반환한 JSON으로 다음 문서 조회를 실행하지 않는다. 조회 8회와 누적 4,000 스칼라의 반복 경계는 `DocumentReadLoop`와 `ApprovedDocumentContext`에 있고, 이전 Win32 JSON 결합은 격리 시험 어댑터에 있었다.

이번 후보는 읽기 전용 JSON 계약을 정규 라이브러리의 `ScopedReadWire`로 옮기고 기존 합성 어댑터를 연결했다. 응답은 1,024바이트 이하의 주소 목록·범위 읽기·완료로 한정한다. 목록은 승인 문단만 노출하며 범위나 문단이 다른 관찰·요청을 거절한다. 주소와 실제 문자열의 스칼라 수가 달라도 관찰을 보내지 않는다. 일반 메뉴나 모델 호출 수명은 변경하지 않았다.

후속 메뉴 연결은 기존 선택 승인과 활성 업무·채팅·원본 지문·탭·문서 리비전 증거에서 이 포트를 구성할 수 있다. 각 관찰에는 현재 설정이 가리키는 정확한 목적지와 별도 전송 승인을 사용하고, 워커 전후에 동일 범위를 확인해야 한다. 가입되지 않은 목적지나 오래된 범위는 디코더·실행기로 전달하지 않는다. 재계획은 첫 503 이후 같은 관찰에 대한 별도 승인 1회만 허용한다. 현재 제품의 단일 흐름은 그대로 사용할 수 있다.

```powershell
& $libTestExe --exact document_read_loop::tests::scoped_read_wire_rejects_foreign_observation_and_oversized_valid_reply
& $windowTestExe --exact window::window_tabs_test::native_local_read_loop_uses_the_approved_active_document --include-ignored --test-threads=1 --nocapture
```

기존 양형식 격리 하니스는 조회·범위 거절·취소·리비전·허용/초과 예산을 대조하며 새 라이브러리 표적은 다른 관찰 차단과 유효 JSON의 정확 길이 경계를 검사한다. `git diff --check`를 통과했다. Cargo·링크·HWND, 외부 계정·요금 검사는 실행하지 않았다.
