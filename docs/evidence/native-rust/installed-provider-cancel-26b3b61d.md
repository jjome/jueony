# 26b3b61d 설치본의 공급자별 전송 확인과 취소

근거 기준 `1f718625c15195f6c48b984df06d05d776405b3a`, 검증 제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`. 기존 오프라인 게시본의 매니페스트, 256패치 엔진 출처, GUI 지문을 이전 설치 근거와 대조했다. GUI SHA-256은 `d44455ac601c85703b39251dd6f2cbd2eb4f56c53576d45490877ecb44e0e2d2`이다. [설치 파일 지문](nr-25-26b3b61d-installed-section-consent.md)

`Test-InstalledProvidersAndMixedReferences.ps1`의 입력 및 취소 함수와 동일 제품 소스의 Win32 헬퍼를 재사용했다. 새 폐기 Known Folder에서 실제 편집기가 입력 창 및 전송 확인 창의 소유자인지 대조했다. 합성 요청 문구와 모델이 확인 창에 표시됐으며 아래 목적지 문자열이 정확히 일치했다. 각 확인 창은 취소 버튼으로 닫았다.

| 공급자 | 모델 | 표시된 목적지 |
| --- | --- | --- |
| OpenAI | `synthetic-openai` | `https://api.openai.com/v1/responses` |
| Claude | `claude-synthetic` | `https://api.anthropic.com/v1/messages` |
| Gemini | `gemini-synthetic` | `https://generativelanguage.googleapis.com/v1beta/models/gemini-synthetic:generateContent` |
| HyperCLOVA X | `HCX-005` | `https://clovastudio.stream.ntruss.com/v3/chat-completions/HCX-005` |

편집기와 검증 명령은 종료 코드 0을 반환했고 폐기 프로필에 자격증명 디렉터리가 생성되지 않았다. 외부 전송 승인, 네트워크 계측, Poppler, 혼합 자료, 새 빌드는 실행하지 않았다. 원시 로그는 `build/providers-only-26b3b61d/installed.log`이며 SHA-256은 `a5a369769b3abce3e4c30beec62d5c481553f3d1e145f22f4442eb98694ce6b3`이다.
