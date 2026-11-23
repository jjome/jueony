# 승인한 참고 자료의 모델 요청 형식

이 문서는 [워커용 인용 데이터 타입](../../src/model_runtime/reference_data.rs)에 대응한다. [인용문 승인 계약](../reference_transfer.md)과 [모델 실행 계약](mod.md)을 연결한다.

## 자기 계약과 사용 계약

- UI는 사용자가 승인한 인용문을 현재 업무·인덱스·모델에 대해 다시 검증한다. 그 결과를 즉시 `ModelReferenceData::from_approved`에 소비하여 모델 워커로 넘길 소유 데이터를 만든다.
- 인용 데이터는 단발성이다. 공급자, 모델 ID와 공식 주소는 JSON 작성 전에 다시 검사한다. 요청에는 프롬프트에 대한 외부 연결 승인도 필요하다. 불일치는 데이터 전송 전에 오류로 반환한다.
- 모델에 보이는 두 번째 텍스트 블록은 `jueony_reference_data` 타입의 JSON 기록이다. 승인한 자료 이름, 문서 내부 위치, 0부터 시작하는 UTF-8 바이트 범위와 원문을 JSON 문자열과 숫자로 담는다. 인용문을 JSON 지시 구문처럼 만드는 문자열도 원문 필드의 값으로 들어간다. 첫 번째 블록은 사용자가 승인한 프롬프트다.
- 모든 블록의 대화 역할은 사용자다. 인용 JSON은 128 KiB까지 인코딩할 수 있다. 디버그 출력은 인용 개수만 표시한다.

## 공급자 형식

| 연결 | 사용자 데이터 블록 |
| --- | --- |
| OpenAI | 사용자 메시지의 `content`에 `input_text` 두 개 |
| Claude | 사용자 메시지의 `content`에 `text` 두 개 |
| Gemini | 사용자 `contents` 항목의 `parts`에 `text` 두 개 |
| HyperCLOVA X | 사용자 메시지의 `content`에 `text` 두 개 |

지원 형식은 각 공급자의 공개 계약을 따른다. [OpenAI Responses](https://developers.openai.com/api/reference/resources/responses/methods/create) · [Claude Messages](https://platform.claude.com/docs/en/api/messages/create) · [Gemini GenerateContent](https://aistudio.google.com/api-reference/generate-content/generate-content) · [HyperCLOVA X](https://api.ncloud-docs.com/docs/clovastudio-chatcompletionsv3) · [HCX-007](https://api.ncloud-docs.com/docs/clovastudio-chatcompletionsv3-thinking)

Windows x64 GNU 오프라인 고정 의존성에서 런타임 20개와 실제 WinHTTP 루프백 13개가 통과했다. 합성 HWP·HWPX 인용문에 시스템 명령처럼 보이는 텍스트를 넣고 네 공급자의 사용자 데이터 블록만 확인했다. 실제 계정 요청은 보내지 않았다. `build/rhwp-wrap/reference-wire-probe/localhost.log` SHA-256은 `cdf7996bb7f9cdc5e249168a1c1abbfb2ee5103fdd7de130ba8ec722c49b6832`, `local-unit.log`는 `6dcc6c773d31fbcba6159acef1bf988af9aa59002f12d61f80c43b6471c952ab`다.
