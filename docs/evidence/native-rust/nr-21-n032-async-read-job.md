# NR-21 N032 비동기 ModelJob 경계

기준 `c214161ae2746bd8dff1db5bc6afb86319ead722`. 기존 N032 모델 단계를 요청 시작 전과 반환값 소비 전에 같은 `prepare_model_plan`으로 검사할 수 있게 분리했다. 성공적인 사전 확인은 관찰과 조회 예산을 그대로 둔다. 두 단계 모두 취소, 원래 편집기·리비전, 활성 탭과 첫 단계/재계획 허가를 적용한다. 기존 로컬 단계 API는 그대로 사용한다.

합성 앱 내부 하니스에서 사용자가 승인한 본문 선택을 처음과 재계획 호출 직전에 대조하고, N045를 확인한 경우에만 localhost `ModelJob`을 시작한다. 전경은 `is_finished`가 거짓이면 즉시 대기로 돌아간다. 응답 대기와 연결은 작업 스레드에서 수행한다. 대상이나 취소가 바뀌면 전경 확인에서 즉시 작업에 취소를 보내고, 반환 관찰을 버린다. 완료된 합성 모델의 `confirm` 외에는 읽기 단계에 전달하지 않는다.

HWP/HWPX 합성 서버가 응답을 보류한 상태에서 전경 확인이 대기로 돌아오는지 검증한다. 첫 503 후 허가 없는 재요청은 만들지 않고, 명시 재계획 뒤에만 같은 입력을 한 번 더 보낸다. 별도 사례는 대기 중 취소·선택·탭·리비전 변경으로 끝난다. 정규 메뉴나 등록 ID, 운영 공급자 연결, 문서 쓰기 기능을 추가하지 않았다. 리비전 변경은 검수용 로컬 편집으로만 만든다.

정식 엔진 255패치 캐시와 Rust 1.93.1 Windows GNU를 사용했다. `build/rhwp-wrap/n045-app/n032-async-boundary`에 링크 명령과 로그가 있다.

```powershell
& $testBinary --ignored n032_pending_worker_is_polled_without_waiting_in_the_foreground --nocapture --test-threads=1
& $testBinary --ignored n032_explicit_replan_uses_only_the_approved_local_span --nocapture --test-threads=1
```

두 표적 모두 통과했다. 비동기 표적은 각 형식 5개 사례에서 미완료 작업을 기다리지 않고 반환하고, 허가 후 동일한 전송 본문과 대기 중 취소 신호를 확인했다. 이전 N045·재계획 표적은 각 형식 8개 사례가 통과했다. 두 표적은 전경의 호출 계약을 검증하며 실제 메뉴·창 이벤트 연결은 후속이다.
