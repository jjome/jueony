# NR-20 제공자 연결 정책과 실계정 검증 입력

2026-11-24 · R09, G078, G079, G131 및 N024–N028의 연결 경계 점검

## 대화와 설정의 연결 계약

- 현재 Window는 제공자별 마지막 모델과 세션 키를 메모리에 보관한다. 저장한 키는 같은 제공자의 Windows 사용자 DPAPI 슬롯에서 읽는다. 업무 채팅에는 응답의 모델 출처를 기록하지만 채팅별 연결 설정 복원은 연결되지 않았다.
- 작업자는 승인된 `ModelSelection`과 `NetworkConsent`를 소유한다. 승인은 제공자와 모델 ID의 정확한 조합으로 비교한다. 호스트, HTTPS 443, API 경로는 런타임이 제공자와 모델에서 결정한다. WinHTTP는 프록시, 자동 리디렉션, 쿠키 및 내장 인증을 비활성화한다.
- 공용 Window 통합은 저장한 제공자 식별자와 모델 ID를 먼저 `ModelSelection`으로 검증하고, `destination()`로 생성한 주소를 승인 화면에 표시해야 한다. 제공자나 모델이 바뀌면 새로 승인받고, 변경된 제공자에 해당하는 키 슬롯을 선택한다. 알 수 없는 식별자는 설정 오류로 처리한다. `ApiKey` 값 자체에는 제공자 타입이 없으므로 호출 경계에서 슬롯 선택을 유지해야 한다.
- 기관별 서버를 지원하려면 승인 및 자격증명 범위에 기관 origin을 포함하고, 키를 읽기 전에 허용 서버를 확인하는 별도 계약이 필요하다. 현재 공식 서버 고정 구현에서 기관 주소와 프록시 전용 망은 사용할 수 없다.

## 독립 검증

- 네 생성자 모두에서 스킴, 사용자 정보 구분자, 슬래시·역슬래시, 인코딩된 경로, 쿼리, 프래그먼트, CRLF가 들어간 주소 형태를 거부한다. 제공자와 모델이 바뀌면 기존 승인을 재사용할 수 없고, 선택한 제공자와 전송 대상이 다르면 WinHTTP를 열기 전에 종료한다.
- 현재 Windows 사용자 임시 디렉터리의 합성 키로 제공자별 DPAPI 슬롯, 교차 슬롯 복호화 거부, 손상 파일 보존, 재시작 복원 및 쓰기 잠금을 확인한다. 다른 Windows 사용자나 기관 PC는 별도 환경 검증이다.
- 합성 WinHTTP 오류 매핑에서 연결 실패, DNS 실패, TLS 오류는 원본 숫자 코드만 반환하며 시간 초과는 `TimedOut`으로 분리된다. 실제 DNS·방화벽·TLS 환경은 기관 PC에서 확인한다. 사용자 화면은 인증 오류, 한도 초과, 연결 오류 및 취소를 각각 표시할 수 있다.

기존 Cargo 지문과 일치하는 의존성을 읽어 현재 소스를 Windows GNU `rustc --test`로 재컴파일했다. `nr20-policy-test.exe model_runtime`은 25개 통과, 13개 제외, `nr20-policy-test.exe model_runtime --include-ignored`는 합성 WinHTTP를 포함해 38개 통과했다. 재현용 Cargo 명령은 [제공자 합성 회귀](nr-20-provider-loopback.md)에 있다. 로컬 로그는 `build/rhwp-wrap/nr20-connection-policy-winhttp.log`이며 SHA-256은 `ef43796d66966c0e07a6bb8f30ce1f73253dd7ec70516a699b697fa93b6e4ed4`이다.

## 공식 인증과 승인 후 필요한 입력

| 제공자 | 현재 어댑터의 인증 | 승인된 테스트에 필요한 정보 |
| --- | --- | --- |
| GPT | Responses에 `Authorization: Bearer` | 대상 OpenAI API 프로젝트와 Responses 권한, 접근 가능한 정확한 모델 ID. [OpenAI 인증](https://developers.openai.com/api/reference/overview#authentication) |
| Claude | Messages에 `x-api-key`, `anthropic-version: 2026-10-21` | Claude Console의 단일 Workspace 범위 API 키 및 모델 ID. 범위 미지정 키에 필요한 Workspace 헤더는 현재 어댑터에 없다. 공식 API는 현재 Bearer도 지원한다. [Claude 인증](https://platform.claude.com/docs/en/manage-claude/authentication) |
| Gemini | Gemini Developer API에 `x-goog-api-key` | Generative Language API가 활성화된 프로젝트, Gemini authorization API 키, 정확한 모델 ID. [Gemini 키 유형](https://aistudio.google.com/docs/api-key) |
| HyperCLOVA X | Chat Completions v3에 CLOVA Studio API 키를 `Authorization: Bearer`로 전송 | 테스트 키 또는 등록된 서비스 앱의 서비스 키, 지원 모델 ID, 기관에 배정된 접속 주소와 망 정책. [CLOVA Studio 공통 인증](https://api.ncloud-docs.com/docs/ai-naver-clovastudio-summary) |

공통 입력은 감독자가 승인한 호출 횟수와 비용 한도, 개인정보가 없는 짧은 테스트 문장, 허용 서버 및 테스트 Windows 환경이다. 키 값은 자격을 가진 사용자가 승인된 앱 입력창으로 제공한다. 로그에는 제공자, 모델, 테스트 환경, 상태와 시간만 남긴다. HTML 로그인 세션과 브라우저 계정 연결은 N024에서 별도로 검증한다.
