# NR-20 공급자별 로컬 판정

기준 main은 86798a66e981a9f527b99ab66ff2c1918e5ed69a다. 제품 구현은 기존 경로를 사용하며 이 작업은 G131의 미지원 모델 연결 차단을 직접 검사하는 회귀를 추가한다.

| 항목 | 공식 HTTPS 목적지와 전송 경계 | 로컬 판정 근거 |
| --- | --- | --- |
| G074 OpenAI | api.openai.com/v1/responses, Bearer | Responses 일반 요청의 합성 직렬화와 승인된 채팅 모델, Win32 구조화 편집 검토·취소·Undo를 검사한다. selected_model_bearer_and_korean_prompt_cross_real_winhttp 및 native_openai_rewrite_wire_integration. |
| G075 Claude | api.anthropic.com/v1/messages, x-api-key 및 버전 헤더 | 모델·버전 헤더와 정상 텍스트, 거절 시 부분 응답 폐기, Win32 도구 검토·취소를 검사한다. claude_messages_sends_exact_model_prompt_version_and_key_over_winhttp, claude_refusal_does_not_return_partial_text 및 native_claude_rewrite_winhttp_integration. |
| G076 Gemini | generativelanguage.googleapis.com/v1beta/models/{model}:generateContent, x-goog-api-key | 검증된 모델 경로, 일반 응답, 안전 필터, Win32 구조화 결과와 취소를 검사한다. gemini_uses_only_the_exact_validated_model_route_and_google_key_header 및 native_gemini_rewrite_winhttp_integration. |
| G077 HyperCLOVA X | clovastudio.stream.ntruss.com/v3/chat-completions/{model}, 단일 Bearer | HCX-005·HCX-007·HCX-DASH-002 일반 요청과 HCX-005 구조화 검토를 검사한다. hyperclova_v3_uses_exact_routes_model_limits_and_single_bearer_key 및 native_hyperclova_rewrite_winhttp_integration. |

공통 설정 경계는 model_dialog.rs의 모델·키 입력과 목적지 확인, chat_record.rs 및 workspaces/store.rs의 채팅·리비전 재검증, model_job.rs의 공급자별 작업자 선택이다. 키 저장은 model_credentials.rs의 Windows DPAPI와 제공자 슬롯을 사용한다. 앱 하니스에는 합성 키를 주입하며, 별도 임시 디렉터리 테스트에서 슬롯 분리, 교차 슬롯 복호화 거부, 재시작과 교체·삭제를 검증한다. 이 두 검증은 실제 프로필의 저장 확인창에서 디스크까지의 종단 검증과 구별한다.

G131의 로컬 도구 경계는 model_runtime의 응답 디코더, window_agent_review.rs의 적용 큐, HyperClovaChatCompletions::supports_body_tools다. 새 회귀에서는 HCX-007과 HCX-DASH-002로 승인된 도구 요청을 직접 호출해 InvalidModel과 소켓 미연결을 검사한다. 공식 주소는 winhttp.rs에서 고정하고 리디렉션을 막는다. 기존 테스트는 목적지 일치, 경로 주입·교차 제공자 차단 및 요청 중단 시 연결 닫기를 검사한다.

운영 계정, 외부 호출, 브라우저 OAuth, 설치 패키지, 실제 사용자 프로필 및 기관 정책 배포는 별도 검증 범위다. 기관 origin 변경이나 공용 Window 변경은 이번 범위에 포함하지 않았다. [실계정 준비 조건](nr-20-provider-live-readiness.md)

## 실행 결과

Windows GNU 1.93.1에서 고정 엔진 51a97fdb577378f1의 254개 패치 해시를 확인했다. build/rhwp-wrap/check-target에서 Cargo --locked --offline으로 소스를 빌드했다. 모의 요청은 루프백, 키 테스트는 임시 디렉터리를 사용했다.

- provider-runtime-retest.log: model_runtime 필터 52개 통과. 최초 실행은 Poppler 경로 누락으로 PDF 참고자료 검사 1개만 실패했다. 로컬 경로를 지정한 재실행에서는 52개 모두 통과했다.
- provider-win32-test.log: 네 제공자 도구 통합, 모델 설정과 채팅 전환, 손상 응답과 이전 승인 거부 등 7개 통과. native-isolated-desktop-tests와 model-loopback-tests를 활성화했다.
- provider-policy-win32-test.log: 같은 Win32 바이너리의 native_institution_policy_guards_model_menu_dispatch 1개 통과. 설정된 정책이 모델 메뉴를 막는 경계를 합성 파일로 확인했다. 기관 정책 배포나 폐쇄망 환경은 미검증이다.

G074–G077은 위 설정·승인 및 합성 전송 범위에서 확인됐다. G131은 기본 공식 주소 제약, 미지원 HCX 모델 차단, 합성 구성의 앱 정책 검사 범위에서 확인됐다. 로그는 이 worktree의 build/rhwp-wrap에 있다.
