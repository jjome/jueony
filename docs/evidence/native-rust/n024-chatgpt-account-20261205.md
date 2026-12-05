# N024 ChatGPT 계정 연결 (2026-12-05)

기준 `315db3d3e` 위의 작업트리. 이번 작업은 N024의 "타 공급자 지원"에서 OpenAI 쪽을 구현했다. N024의 세 축은 계속 부분이다. 실제 ChatGPT 계정 로그인과 요금제 응답, 실제 등록 프로젝트의 Gemini 연결은 아직 확인하지 않았다.

## 공급자별 판정 (2026-12-05 공식 문서 재확인)

| 공급자 | 판정 | 근거 |
|---|---|---|
| OpenAI | "Sign in with ChatGPT"는 오픈소스 도구와 로컬에서 실행하는 개인 프로젝트에 신청 없는 등록(`dynamic_agent_client`)을 연다. 요금제 사용에는 `store: false`와 `stream: true`가 필요하고 `max_output_tokens`는 받지 않는다. 도구는 namespace 또는 `additional_tools` 입력으로만 받는다. Jueony 이용허락은 오픈소스가 아니므로, 개인 로컬 개발판으로만 쓰고 배포 제품의 자격은 별도로 확인한다. | [Quickstart](https://developers.openai.com/siwc/quickstart) · [오픈소스·로컬 경로](https://developers.openai.com/siwc/token-sharing-open-source) · [제약](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations) · [오류](https://developers.openai.com/siwc/token-sharing-open-source/errors-and-recovery) · [세션](https://developers.openai.com/siwc/token-sharing-open-source/profiles-and-sessions) · [OIDC 설정](https://auth.openai.com/.well-known/openid-configuration) |
| Claude | 약관이 제3자 앱의 Claude.ai 로그인 제공과 Free·Pro·Max·Ultra 자격으로 사용자 요청을 보내는 것을 금지한다. Claude Platform OAuth는 고객 조직의 API 사용료를 청구하는 Linked billing 베타다. 조직 관리자 승인과 자체 신원 제공자의 client assertion이 필요하므로 개인 데스크톱 로그인 경로가 아니다. API 키 연결을 유지한다. | [법적 조건](https://code.claude.com/docs/en/legal-and-compliance) · [OAuth apps](https://platform.claude.com/docs/en/manage-claude/oauth-apps/overview) |
| Gemini | 기존 Google 데스크톱 OAuth를 유지한다. 실제 등록 프로젝트 검증이 남았다. | [기존 판정](n024-windows-auth-dpapi-c52bc7f6.md) |

이음오피스(Apache-2.0)도 ChatGPT를 같은 공식 경로로 직접 연결하고, Claude는 사용자가 설치한 Claude Code 프로그램을 실행한다(결정 0081·0117). Gemini 쪽은 Antigravity CLI의 ACP를 쓴다(결정 0170·0192).

## 구현

- `AI › ChatGPT 계정 연결…`(2243)과 `AI › ChatGPT 계정 연결 해제…`(2244). 연결 전에 요청 권한과 네 주소(로그인·토큰·해제·Responses)를 보여 준다. 기관 전송 정책이 있으면 연결·갱신·사용을 하지 않는다.
- 로그인: PKCE S256, 임의 state·nonce, `resource=https://api.openai.com/v1`. 첫 등록에는 `dynamic_agent_client`, 설치 ID(`urn:uuid:`), `agent_name_hint=Jueony`를 보낸다. 127.0.0.1 일회용 수신 `/auth/callback`, 10분 만료. 다시 로그인하면 저장한 발급 client ID를 쓰고, 콜백이 다른 ID를 대면 거절한다.
- 토큰 교환·갱신·해제: `auth.openai.com`의 `/api/accounts/oauth/token`·`/revoke` 고정 주소. `chatgpt.tokens.use.direct`가 없는 로그인은 저장하지 않는다. 회전된 refresh token은 암호문 지문 확인 뒤 저장한다. 종료 오류(`invalid_grant`, `refresh_token_reused` 등)를 받으면 기록을 지우고, 일시 오류에서는 기록을 유지한다.
- 저장: `chatgpt-account-v1.dpapi`(토큰·발급 client ID)와 `chatgpt-agent-v1.dpapi`(설치 ID·발급 client ID), 현재 사용자 DPAPI. 보호 데이터 상한을 4 KiB에서 8 KiB로 올렸다.
- 요청: OpenAI 키가 저장돼 있으면 그 키를 우선 쓴다. 키가 없을 때만 계정 토큰을 쓰며, 이 토큰은 `post_event_stream` 하나로만 나간다. 일반 텍스트 요청은 `stream: true`, `store: false`, 메시지 목록 입력으로 보내고 `response.completed`를 읽는다. 도구·책갈피·구조화 편집·다른 공급자·본문 후보 비교는 연결 전에 `AccountUnsupported`로 거절하고 API 키를 입력하라고 안내한다.

## 시험

합성 토큰과 127.0.0.1 모의 서버만 썼다. 실제 OpenAI 주소에는 요청하지 않았다.

- `cargo check --all-targets`: `model-loopback-tests` 단독, `model-loopback-tests,native-isolated-desktop-tests` 조합 모두 오류 없음.
- 라이브러리 필터 실행(`chatgpt openai google_account model_credentials winhttp oauth live_diagnostics`): 90 통과. 이 가운데 ChatGPT 관련 31건은 로그인 링크, 콜백의 발급 client 처리, 루프백 수신, 교환·갱신·해제 폼, 종료·일시 오류 구분, DPAPI 왕복·지문 경합·설치 ID 유지, 스트림 해석과 오류 코드 분류다.
- 루프백 WinHTTP 경계(`--include-ignored`, `chatgpt provider_boundary openai model_runtime::tests`): 80 통과. 계정 토큰이 `Authorization: Bearer`와 `Accept: text/event-stream`으로 Responses에 가고 응답 문장을 읽는다. 도구 요청과 다른 세 공급자는 연결 없이 거절된다.
- 편집기 바이너리의 ChatGPT 시험 5건: 확인 창 주소·권한 문구, 고정 로그인 주소 밖의 브라우저 실행 거절, 창 종료 정리, 갱신 실패의 폴더별 1회 보고, 빈 키 폴더.
- 전체 회귀(`scripts/native-verification/windows-local/safe-tests.ps1 -Steps EditorFeatures`, `model-loopback-tests,native-isolated-desktop-tests`): 2,085 통과, 0 실패, 464 무시, 빌드 오류 0, 51.4분.
- 실제 Win32 메뉴를 거친 연결·해제 흐름의 격리 데스크톱 시험은 아직 없다. Google 흐름에는 있다.

## 남은 일

1. 실제 ChatGPT Plus/Pro 계정으로 로그인하고, 짧은 일반 요청의 응답·한도 오류·연결 해제를 확인한다.
2. 요금제 경로의 도구 형식(namespace·`additional_tools`)을 실제 계정으로 확인한 뒤 편집 도구에 넓힐지 정한다.
3. 다른 사람에게 배포하기 전에 OpenAI에 배포 제품의 자격을 확인한다.
