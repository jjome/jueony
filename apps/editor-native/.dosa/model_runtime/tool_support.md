# 모델 도구 지원과 에이전트 허용 주소 (G131)

이 문서는 [도구 지원 표](../../src/model_runtime/tool_support.rs)와 [에이전트 턴 포트](../../src/agent_ports.rs)에 대응한다.

## 자기 계약과 사용 계약

- `supports_tool`은 선택한 모델에 보낼 수 있는 도구 요청을 정한다. 엄격 함수 호출(에이전트 단계, 구조화 편집)은 검증한 OpenAI `gpt-4.1-mini`만, 본문 교체 도구는 OpenAI·Claude·Gemini와 HyperCLOVA X HCX-005만 받는다. 로컬 OpenAI 호환 모델에는 텍스트만 보낸다. `require_tool`은 지원하지 않는 모델을 `InvalidModel`로 거절한다.
- `StrictToolPort::supports_strict_tool`은 포트가 그 모델에 엄격 도구를 보낼 수 있는지 답한다. OpenAI 어댑터는 위 표로 답하고, 기본값은 허용이다. `StrictTurnPort`는 매 턴 요청을 만들기 전에 묻고, 지원하지 않으면 연결 없이 거절한다.
- `ApprovedModel::with_transmission_policy`는 실행을 승인한 시점의 기관 전송 정책 스냅샷을 묶는다. 텍스트·엄격 도구·로컬 턴 포트는 매 턴 보내기 직전에 정책 파일을 다시 읽어 바이트가 같고 이 모델 주소와 보내는 자료 유형을 여전히 허용할 때만 보낸다. 아니면 `ConsentRequired`로 거절한다. 정책이 없으면 추가 검사가 없다.
- 창은 에이전트 실행(본문 포함)과 N012 글자 스타일 정의(요청만)에서 스냅샷을 묶고, `model_launch`는 엄격 도구를 지원하지 않는 모델에 엄격 도구 포트를 만들지 않는다. 에이전트 실행은 그런 모델에서 텍스트 턴으로 진행한다.
