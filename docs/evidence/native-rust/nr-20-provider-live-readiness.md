# NR-20 실계정 시험 준비 조건

이 목록은 현재 앱의 공식 서버 고정 경로와 자격증명 방식을 기준으로 한다. 이번 통합에서는 키 조회와 외부 요청 없이 Windows 로컬 루프백만 사용했다. [기존 인증·목적지 정책](nr-20-connection-policy.md)

| 제공자 | 계정 소유자가 승인 전에 확인할 항목 |
| --- | --- |
| OpenAI | Responses API가 허용된 프로젝트와 그 프로젝트에 속한 Bearer 키. 일반 응답과 함수 호출을 지원하는 정확한 모델 ID, `api.openai.com:443` 직접 연결. |
| Claude | 단일 Workspace에 범위가 지정된 API 키와 Messages 모델 ID. 해당 모델의 도구 사용 권한, 앱의 `x-api-key` 및 `anthropic-version: 2026-10-21` 조합, `api.anthropic.com:443` 직접 연결. |
| Gemini | Generative Language API가 활성화된 프로젝트와 해당 API의 키. 앱이 허용하는 정확한 모델 ID, 함수 호출 가능 여부, `generativelanguage.googleapis.com:443` 직접 연결. |
| HyperCLOVA X | CLOVA Studio 테스트 권한 또는 승인된 서비스 앱과 Bearer 키, `clovastudio.stream.ntruss.com:443` 직접 연결. HCX-005는 일반·도구 경로, HCX-007과 HCX-DASH-002는 앱의 일반 텍스트 경로로 확인한다. |

감독자가 제공자별 호출 횟수·비용 한도와 망 범위를 먼저 확정한다. 호출에는 비민감 합성 문서와 발췌만 사용한다. 키는 권한을 가진 사용자가 앱에 직접 입력하고 시험 기록에는 모델, 목적지, 상태, 시간만 남긴다. 기관별 주소나 프록시 전용 망은 별도 연결 정책이 필요하다.

실계정 검증 순서는 일반 응답, 도구 제안 검토 취소, 도구 승인·Undo, 승인한 발췌의 단일 전송이다. 취소 검증에서 로컬 소켓이 닫힌 시점과 제공자 측 처리·과금 여부는 각각 기록한다.

## 실계정 영수증 판독

PowerShell 7에서 공급자와 일반·도구 호출이 가능한 모델을 지정한다. 공급자별 명령과 기관 정책 파일 예시는 [실계정 실행 절차](impl-nr20-accounts-20261201.md)에 있다.

~~~powershell
./scripts/Invoke-NativeLiveProviderCheck.ps1 -Provider openai -Model <프로젝트에_허용된_모델_ID> -Suite accounts
~~~

- 실행 폴더의 `results.jsonl`에서 공식 TLS 연결의 2xx 최소 응답, 예상 모델, 공급자 요청 또는 응답 ID의 SHA-256을 확인한다. 영수증은 응답 글자 수와 지문을 남긴다. 공급자 지원 기록과 대조하려면 같은 ID의 UTF-8 바이트를 SHA-256으로 해시한다.
- GPT·Claude는 응답의 `model`, Gemini는 `modelVersion`을 사용한다. 별칭은 공급자 콘솔 또는 명세에서 예상 버전을 별도로 확인한 뒤 그 버전 문자열의 UTF-8 SHA-256을 `-ExpectedReportedModelSha256`으로 지정할 수 있다. [OpenAI Responses](https://developers.openai.com/api/reference/resources/responses/methods/create) · [Claude Messages](https://platform.claude.com/docs/en/build-with-claude/working-with-messages) · [Gemini GenerateContentResponse](https://ai.google.dev/api/generate-content#GenerateContentResponse)
- HyperCLOVA X v3는 요청 URL에 모델을 지정한다. 기관망에서 승인된 모델 URL과 정책 지문, 정책 밖 경로의 로컬 거절, 권한 없는 모델에 대한 공급자 거절, 차단 대상 주소, 관리 요청 취소를 확인한다. 구조화 호출용 모델은 `-ToolModel HCX-005`로 지정할 수 있다. [CLOVA Studio Chat Completions v3](https://api.ncloud-docs.com/docs/clovastudio-chatcompletionsv3)
- `receipt.json`의 `accountEvidenceScope`가 이번에 검사한 N025~N028 항목을 가리킨다. `INCOMPLETE`이면 `accountEvidenceGaps`의 항목을 확인한다. 취소나 시간 제한보다 먼저 응답이 도착한 경우에도 해당 조건이 남는다. `http_response_observed=false`는 HTTP 응답 헤더를 받지 못했다는 뜻이다. 루프백과 일반 개발망에서 얻은 결과는 해당 환경의 검증 기록에만 반영한다.

## 2162ff69 통합 검증

- Content-Type 커밋 `dc9d08ae03a78195c9f598dca402e28066d63d14`에서 구조화 응답의 비 JSON 미디어 유형을 거부했다. 실제 Win32 메뉴에서 네 공급자 오류가 문서, 검토 큐, Undo와 승인 채팅을 보존했고 정상 도구 회귀도 통과했다. `nr20-2162ff69-media-win32.log`의 SHA-256은 `30c9f44aabbac1c938abd2e45dce0265e1f257b0bf0741827a94282174b4fb58`다.
- 별도 판본·근거 부족 후보에서는 PDF 구본, DOCX 확정본, XLSX 재공고에서 각각 승인한 발췌와 위치만 실제 루프백 JSON에 들어갔다. 근거 부족과 원본 교체는 요청을 막았다. 첫 실행에는 Poppler 환경 변수가 빠져 판본 회귀를 중단했다. 로컬 자료와 Poppler를 지정한 순차 재실행에서 네 공급자 및 단일·혼합 형식 회귀를 포함해 13개 통과, 0개 실패였다. `nr20-2162ff69-evidence-win32-retest.log`의 SHA-256은 `bfedee2fc56694613624cf46f87916b6664fa31ada63576bcc39f6e79e0468ee`다.

검증은 고정 의존성과 Windows GNU `rustc --test` 빌드를 사용했다. 로그는 `build/rhwp-wrap`에 있다. [판본 검사와 Poppler 환경](nr-22-targeted-validation.md)
