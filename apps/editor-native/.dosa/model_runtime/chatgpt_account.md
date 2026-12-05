# ChatGPT 계정 연결

이 문서는 [계정 연결 코드](../../src/model_runtime/chatgpt_account.rs), [브라우저 복귀 수신](../../src/model_runtime/chatgpt_oauth.rs), [DPAPI 기록](../../src/model_credentials_chatgpt_account.rs), [창 메뉴 처리](../../src/window_chatgpt_account.rs), [요청 연결](../../src/model_job_chatgpt_account.rs)에 대응한다. OpenAI의 "Sign in with ChatGPT"로 편집기를 사용자 ChatGPT 계정의 에이전트로 등록하고, API 키 대신 그 계정의 ChatGPT 요금제로 OpenAI 텍스트 요청을 보낸다. OpenAI가 오픈소스 도구와 로컬에서 실행하는 개인 프로젝트에 연 경로이며, 배포 제품의 자격은 별도로 확인한다. [Sign in with ChatGPT](https://developers.openai.com/siwc/quickstart) · [오픈소스·로컬 경로](https://developers.openai.com/siwc/token-sharing-open-source) · [요금제 사용 제약](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations)

## 자기 계약과 사용 계약

- 메뉴 `AI › ChatGPT 계정 연결…`은 요청 권한(`openid profile email offline_access resource.invoke chatgpt.tokens.use.direct`)과 네 주소(로그인, 토큰, 해제, `https://api.openai.com/v1/responses`)를 보여 주고 승인을 받은 뒤에만 시작한다. 기관 전송 정책이 있으면 연결·갱신·사용을 하지 않는다.
- 첫 연결은 `client_id=dynamic_agent_client`, 이 프로필의 설치 ID(`ext_agent_host_id`, `urn:uuid:` 형식), `agent_name_hint=Jueony`로 등록한다. 콜백이 돌려준 발급 client ID와 설치 ID는 `chatgpt-agent-v1.dpapi`에 남아 연결을 해제해도 다음 로그인에서 다시 쓴다. 다시 로그인할 때 콜백이 다른 client ID를 대면 거절한다. client secret은 없다.
- 로그인 링크는 PKCE S256, 임의 state와 nonce, `resource=https://api.openai.com/v1`을 싣는다. 복귀는 127.0.0.1의 일회용 포트 `/auth/callback`에서 한 번만 받고 10분이 지나면 닫는다. 오류 콜백 뒤에는 교환하지 않는다.
- 토큰 교환·갱신·해제는 `https://auth.openai.com/api/accounts/oauth/token`과 `/revoke` 두 고정 주소에만 보낸다. 요금제 권한(`chatgpt.tokens.use.direct`)이 없는 로그인은 저장하지 않는다. ID 토큰은 저장하지 않는다.
- access token·refresh token·발급 client ID는 `chatgpt-account-v1.dpapi`에 현재 Windows 사용자 DPAPI로 보호해 저장한다. 공급자 키 슬롯은 계정 토큰 저장을 거절한다. 저장·삭제는 시작할 때 본 암호문 지문과 같을 때만 한다.
- OpenAI 요청은 저장된 OpenAI API 키가 우선이다. 키가 없고 계정이 연결돼 있으면 계정 토큰을 쓴다. 계정 토큰은 `winhttp::post_event_stream` 하나로만 나간다. 이 경로는 `stream: true`, `store: false`, 메시지 목록 입력만 보내고 `max_output_tokens`·도구·구조화 출력을 싣지 않는다. 응답은 `response.completed` 이벤트의 응답 객체를 기존 해석기로 읽는다.
- 계정 토큰이 JSON 경로(도구·책갈피·구조화 편집, 다른 공급자)로 가면 연결 전에 `AccountUnsupported`로 거절하고 "이 기능에는 OpenAI API 키를 입력하세요"라고 안내한다. 본문 후보 비교도 출력 한도를 보낼 수 없어 같은 오류로 거절한다.
- 요금제 오류 코드는 형식만 분류한다. 한도 초과는 요청 한도, 자격 없음·해제된 연결은 인증 오류, 지원하지 않는 기능은 `AccountUnsupported`다. 오류 문구는 요청을 되풀이할 수 있어 싣지 않는다.
- 창 스레드는 유효 기간만 본다. 만료 5분 전부터 작업 스레드 하나가 갱신하고, 회전된 refresh token을 지문 확인 뒤 저장한다. `invalid_grant`·`refresh_token_reused` 등 종료 오류면 기록을 지우고 다시 연결하라고 안내한다. 일시 오류는 기록을 유지한다.
- 연결 해제는 refresh token과 client ID로 해제 주소에 요청하고 200을 확인한 뒤 기록을 지운다. 확인하지 못하면 이 PC의 기록만 지울지 묻는다.

## 로컬 IPR

1. 정책·업무 범위를 확인하고 승인 창을 띄운다. 승인하면 설치 ID를 준비하고 수신 포트를 연 뒤 기본 브라우저를 연다.
2. 작업 스레드가 돌아온 code를 한 번 교환한다. 취소·거절·만료에서는 수신 포트를 닫고 기록을 만들지 않는다.
3. 창 스레드가 소유 범위와 저장소 지문을 다시 확인하고 발급 client ID와 토큰 기록을 게시한다.

시험은 합성 토큰만 쓴다. 저장소·응답 해석은 임시 폴더와 실제 DPAPI에서, 브라우저 복귀·교환·갱신·해제와 스트림 요청은 `model-loopback-tests`의 127.0.0.1 모의 서버로 돈다. 실제 ChatGPT 계정 로그인과 요금제 응답은 사용자가 확인한다.
