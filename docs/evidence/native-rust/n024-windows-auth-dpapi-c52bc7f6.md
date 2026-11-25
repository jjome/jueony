# NR-20 N024 Windows 인증 및 DPAPI 경계

기준 `c52bc7f6601ace0baa4b2089d726d5725b9ea3f4`. Rust 제품은 선택한 모델·공식 목적지에 대한 메모리 전송 승인과 Windows 현재 사용자 DPAPI의 제공자별 키 슬롯을 사용한다. 업무 채팅 설정은 모델 선택을 보관한다. 기존 런처의 Google 데스크톱 인증 구현과 Rust 네이티브 제품의 키 경로는 별도 제품 진입점이다.

- OpenAI Responses는 Bearer API 키 경로를 사용한다. 공개 API 인증 문서는 workload identity 토큰도 별도 계약으로 다룬다. [OpenAI API 인증](https://developers.openai.com/api/reference/overview#authentication)
- Claude Messages의 버전 헤더와 `x-api-key`는 공식 지원된다. Claude Platform OAuth는 등록된 앱과 redirect, 등록된 issuer의 서명된 클라이언트 증명을 쓰는 조직 연동이다. [API 인증](https://platform.claude.com/docs/en/manage-claude/authentication) · [Claude Platform OAuth](https://platform.claude.com/docs/en/manage-claude/oauth-apps/overview)
- Gemini의 정적 키와 Google 데스크톱 OAuth는 공식 경로다. 브라우저 흐름에는 등록된 데스크톱 클라이언트, Generative Language API가 활성화된 프로젝트와 승인된 사용자 동의가 필요하다. [Gemini API OAuth](https://aistudio.google.com/docs/oauth) · [Google 데스크톱 OAuth](https://developers.google.com/identity/protocols/oauth2/native-app)
- HyperCLOVA X v3는 CLOVA Studio 콘솔에서 발급한 Bearer API 키를 사용한다. 서비스 앱에는 별도 서비스 등록이 적용된다. [CLOVA Studio 인증](https://api.ncloud-docs.com/docs/en/ai-naver-clovastudio-summary)

이번 수정은 저장소 공개 생성자에서 최종 디렉터리 항목이 Windows reparse point이면 정규화 전에 거절한다. 폐기 프로필 아래 합성 다른 디렉터리와 Junction을 만들고, Junction을 저장소로 열 수 없는지와 대상 암호문이 유지되는지 확인했다. 기존 직접 경로의 DPAPI 암호문 읽기와 제공자별 슬롯, 재실행 회귀도 통과했다. 실제 다른 Windows 계정에서의 복호화는 미실행이다. 등록된 브라우저 앱, 승인된 redirect·권한과 실계정 검수 환경이 없어 OAuth 구현·호출은 이번 작업에 포함하지 않았다.

`build/n024-dpapi/check.ps1`은 실제 Rust 저장 모듈과 런타임 인증 타입을 기존 로컬 의존성으로 좁게 링크한다. `credential-tests.exe --test-threads=1`을 폐기 TEMP/AppData로 실행했다. 초기 샌드박스에서 Junction 생성이 접근 거부됐고, 작업트리 내부 합성 경로만 사용한 승인된 재실행은 종료 0, 9건 통과였다. 전체 앱 링크·실제 키·네트워크는 사용하지 않았다.
최종 로그 build/n024-dpapi/tests.log, SHA-256 51586fb127be06321d02d094dc79e2d638e93287342a63c6d1a34777c072a476.
