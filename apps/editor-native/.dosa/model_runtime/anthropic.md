# Claude Messages 연결

이 문서는 [Claude 어댑터 코드](../../src/model_runtime/anthropic.rs)에 대응한다.

## 자기 계약과 사용 계약

- `AnthropicMessages::new`는 Claude의 공식 TLS 주소 `https://api.anthropic.com/v1/messages`를 사용한다. `ModelSelection::anthropic`으로 선택하고 승인한 모델 ID를 전달한다. [Messages 요청 형식](https://platform.claude.com/docs/en/api/messages/create)
- 전송은 Console의 워크스페이스 범위 API 키를 `x-api-key` 헤더에 넣고 `anthropic-version: 2026-10-21`을 사용한다. API 키는 Claude Messages 슬롯에서 가져온다. [인증 헤더](https://platform.claude.com/docs/en/api/overview#authentication) · [API 버전](https://platform.claude.com/docs/en/api/versioning) · [DPAPI 키 보관](../model_credentials.md)
- 요청은 사용자가 승인한 텍스트를 유일한 사용자 메시지로 보내며 출력 한도를 2,048 토큰으로 설정한다. 완료된 비스트리밍 응답의 텍스트 조각을 연결하고, 잘린 응답이나 거절을 각각 분류한다. 도구 실행이 필요한 응답은 거부한다. [Claude 중단 이유](https://platform.claude.com/docs/en/build-with-claude/handling-stop-reasons)
- 따로 승인한 참고 인용문은 같은 사용자 메시지의 두 번째 `text` 블록으로 보낸다. [인용 데이터 형식](reference_data.md)

## 로컬 IPR

1. 모델과 공급자 범위에 맞는 전송 승인을 확인한다.
2. 단일 메시지를 JSON으로 작성하고 공통 WinHTTP 전송의 시간 제한과 취소를 사용한다.
3. assistant 메시지의 완료 여부를 확인한 후 텍스트를 반환한다.

Windows 검증에서는 합성 키와 루프백 서버를 사용해 요청 경로, 헤더, 한글·이모지 프롬프트, 상태 분류와 취소를 확인한다.
