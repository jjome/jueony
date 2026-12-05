# OpenAI Responses 연결

이 문서는 [OpenAI 어댑터 코드](../../src/model_runtime/openai.rs)에 대응한다.

## 자기 계약과 사용 계약

- `OpenAiResponses::new`는 공식 OpenAI Responses 제공자를 선택한다. 사용자가 등록한 모델 문자열을 요청의 `model`에 넣고 일반 프롬프트는 `input` 문자열로 전달한다. 승인한 인용문을 동반하는 요청의 `input`은 사용자 메시지 안에 프롬프트와 인용문을 별도 `input_text`로 보낸다. [인용 데이터 형식](reference_data.md)
- 요청은 `POST /v1/responses`, `store: false`, `stream: false`, 출력 한도 2,048 토큰을 사용한다. 인증은 전송 계층에서 Bearer 헤더로 추가한다. [Responses 요청 형식](https://developers.openai.com/api/reference/resources/responses/methods/create)
- 완료된 응답의 assistant 메시지에서 텍스트 조각을 읽는다. 불완전 응답, 거절, 잘못된 응답 형식과 인증 또는 요청 한도 오류를 분류한다.
- 키가 연결된 ChatGPT 계정이면 일반 텍스트 요청을 `stream: true`, `store: false`, 메시지 목록 입력으로 보내고 출력 한도를 싣지 않는다. 이벤트 스트림의 `response.completed` 응답을 같은 해석기로 읽는다. 후보 비교와 도구 요청은 `AccountUnsupported`로 거절한다. [ChatGPT 계정 연결](chatgpt_account.md)

## 로컬 IPR

1. 승인 대상과 모델, 입력 크기 및 시간을 확인하고 JSON을 인코딩한다.
2. WinHTTP로 보내고 응답 상태를 분류한다.
3. 완료된 메시지에서 텍스트를 추출하고 결과 반환 직전에 취소와 시간을 다시 확인한다.
