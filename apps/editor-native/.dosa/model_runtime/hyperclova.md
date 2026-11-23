# HyperCLOVA X 연결

이 문서는 [HyperCLOVA X 어댑터 코드](../../src/model_runtime/hyperclova.rs)에 대응한다. 네이버 클라우드 CLOVA Studio의 공식 `https://clovastudio.stream.ntruss.com/v3/chat-completions/{model}`에 HTTPS로 접속한다. [CLOVA Studio 공통 헤더](https://api.ncloud-docs.com/docs/ai-naver-clovastudio-summary)

## 자기 계약과 사용 계약

- `ModelSelection::hyperclova`는 정확한 `HCX-005`, `HCX-DASH-002`, `HCX-007`을 받는다. `ModelSelection::destination`과 HTTP 전송은 같은 호스트 및 경로 구성 코드를 사용한다. [텍스트·이미지 모델](https://api.ncloud-docs.com/docs/clovastudio-chatcompletionsv3) · [HCX-007 추론 모델](https://api.ncloud-docs.com/docs/clovastudio-chatcompletionsv3-thinking)
- 전용 DPAPI 슬롯으로 가져온 CLOVA Studio API 키를 단일 Bearer 헤더에 넣는다. 승인한 프롬프트를 한 개의 사용자 메시지로 전송한다. 출력 한도 2,048 토큰은 HCX-005와 HCX-DASH-002에서 `maxTokens`, HCX-007에서 `maxCompletionTokens`로 보낸다. HCX-007은 `thinking.effort`를 `none`으로 설정한다. [DPAPI 키 보관](../model_credentials.md)
- 따로 승인한 참고 인용문은 같은 사용자 메시지의 두 번째 `text` 블록으로 전송한다. [인용 데이터 형식](reference_data.md)
- JSON 응답은 정상 상태 코드와 완료된 assistant 텍스트를 확인하고 도구 호출을 거부한다. 잘린 출력, 빈 응답 및 높은 위험을 뜻하는 AI 필터 점수 0을 서로 구분한다. 제공자 상태 오류는 형식 검증을 거친 코드만 전달한다. [응답 필터와 종료 상태](https://api.ncloud-docs.com/docs/clovastudio-chatcompletionsv3) · [CLOVA Studio 상태 코드](https://api.ncloud-docs.com/docs/clovastudio-troubleshoot)

## 로컬 IPR

1. 선택한 공급자와 모델을 대상으로 외부 전송 승인을 확인한다.
2. 모델별 JSON을 만들어 공통 WinHTTP에 보내고 전체 시간과 취소를 적용한다.
3. 상태, AI 필터 및 종료 상태를 검사한 뒤 완료 텍스트를 반환한다.

Windows 검증은 합성 키와 로컬 서버로 세 모델의 경로, Bearer 인증, 출력 토큰 필드, 한글 입력, 종료 상태 및 취소를 확인한다.
