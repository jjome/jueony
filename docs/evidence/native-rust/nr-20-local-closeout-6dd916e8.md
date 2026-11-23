# NR-20 로컬 검증 마감과 실계정 확인 범위

2026-11-24 08:49 점검 기준 main은 `6dd916e8febbc32e8dce225e5acea000da3269c5`다. 아래 로컬 실행은 그 조상인 `07c4afce3e0069bf94016f0e77b69a11d48d1234`를 고정한 별도 Windows 테스트 빌드에서 수행했다. 두 기준 사이에 제공자 런타임, 작업자, 참고자료 처리 소스의 변경은 없었다. 공용 창·클립보드·편집기 변경과 독립 승인 경계 테스트가 추가됐으므로 아래 실행 결과를 `6dd916e8`의 신규 실행으로 집계하지 않는다. [추가 승인 경계 검증](nr-21-agent-offline-5fd.md)

| 구분 | 확인된 범위 |
| --- | --- |
| 로컬 합성 제품 경로 | 네 공급자의 실제 Win32 메뉴에서 구조화 요청과 검토·취소·Undo, 잘못된 응답 거절을 확인했다. 5개 통과. [공급자 로그 위치와 해시](nr-20-main-07c4afce-providers.md) |
| 자료 승인 경로 | 혼합 PDF·DOCX·XLSX의 순위, 승인한 발췌 한 건의 전송, 근거 부족 시 요청 차단, 중복·만료 인용 거절을 확인했다. 4개 통과. [인용 로그 위치와 해시](nr-22-main-07c4afce-citations.md) |
| 설치 확인 | `2162ff69`의 설치 GUI에서 공급자와 혼합 자료의 확인 화면 및 취소, 원본 보존을 확인한 기록이 있다. 설치 EXE의 전송은 실행되지 않았으며 이전 호스트 진단의 Winsock 10013이 남아 있다. [설치 검수](nr-25-main-2162ff69-providers.md) |

## 실계정 사전 조건

| 제공자 | 현재 앱에서 시험할 때 필요한 범위 |
| --- | --- |
| OpenAI | Responses API가 허용된 프로젝트, 그 프로젝트의 Bearer 자격증명, 일반 응답과 함수 호출에 사용할 정확한 모델 ID, `api.openai.com:443`. |
| Claude | 단일 Workspace 범위의 API 키, Messages와 도구 사용이 가능한 모델 ID, 앱의 `x-api-key` 및 `anthropic-version: 2026-10-21`, `api.anthropic.com:443`. |
| Gemini | Generative Language API가 활성화된 프로젝트와 그 API용 키, 일반 응답·함수 호출을 지원하는 모델 ID, `generativelanguage.googleapis.com:443`. |
| HyperCLOVA X | CLOVA Studio 테스트 또는 승인된 서비스 앱 권한과 Bearer 키, `clovastudio.stream.ntruss.com:443`. HCX-005는 일반·도구 경로, HCX-007과 HCX-DASH-002는 일반 텍스트 경로를 확인한다. |

공통 사전 조건은 계정 담당자의 호출·비용 범위 확정, 비민감 시험 입력, Windows에서 공식 호스트로의 직접 DNS·TLS 연결이다. 현재 앱의 서버 고정 경로와 기존 전송 확인을 사용한다. 기관 전용 서버나 프록시 전용 망은 별도 호환성 확인이 필요하다. 취소 후 제공자 측 처리와 과금 여부는 실계정에서만 확인할 수 있다. [기존 인증 계약과 근거](nr-20-provider-live-readiness.md)

## 남은 확인

- 최신 설치 빌드를 깨끗한 Windows 및 폐기 LocalAppData로 실행해 업무·채팅별 설정의 원자적 저장과 재시작 복원, 제공자별 DPAPI 저장·복원 및 사용자 간 접근 거부를 확인한다.
- 설치 EXE에서 격리 데스크톱과 허용된 IPv4 루프백으로 공급자 전송, 취소, 혼합 인용 및 근거 부족을 재현한다. PDF 확인 시 준비된 로컬 Poppler와 합성 PDF를 사용한다.
- 실계정 인증, 모델 접근 권한, 실제 약관·한도, 공개 DNS·TLS, 기관 폐쇄망 연결과 브라우저 계정 연결은 미확인이다. 이번 마감 기록을 위해 새 요청이나 키 조회를 수행하지 않았다.
