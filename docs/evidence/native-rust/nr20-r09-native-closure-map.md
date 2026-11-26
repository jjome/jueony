# NR-20 R09 네이티브 완료 조건 대조

기준은 `e094c55d57ad6643d74cd9aef25e6e8ef1c220c4`이며 저장 슬롯 초기화 후보 `a700ebca21d91a51c3c2c20ca7e47e761907260c`의 후속이다. 여기서 canonical schema는 앱의 승인된 `ModelSelection`·`GenerationRequest`·자료 모델을 제공자별 요청 JSON으로 투영하는 계약으로 대조했다. 현재 브랜치에서 추가 실행한 범위와 기존 통합의 근거를 아래에 기록한다.

| 네이티브 제공자 | canonical schema·인증·목적지 | 승인·복원 근거 |
| --- | --- | --- |
| OpenAI | Responses, 고정 `api.openai.com`, Bearer, 함수 도구 및 응답 검사 | 네 제공자 Win32 검토·취소와 격리 재시작의 저장 슬롯 조회 |
| Claude | Messages, 고정 `api.anthropic.com`, API 버전·`x-api-key`, 도구·거절 투영 | 같은 Win32 및 저장 슬롯 근거 |
| Gemini | GenerateContent의 검증 모델 경로, `generativelanguage.googleapis.com`, Google 키 헤더 및 차단 처리 | 같은 Win32 및 저장 슬롯 근거. 이번 DPAPI 초기화 회귀의 손상 슬롯 |
| HyperCLOVA X | v3 모델 경로, `clovastudio.stream.ntruss.com`, 단일 Bearer. HCX-005 도구와 도구 미지원 모델 거절 | 같은 저장 슬롯 근거. 이번 HCX 저장 키 조회 후 승인 localhost 전송과 G131 재실행 |
| 호환 어댑터 | 승인한 `127.0.0.1` 포트의 `/v1/chat/completions` 텍스트 계약. 슬롯이나 키 없이 사용 | 기존 틀린 포트·자료 승인·리디렉션 거절과 세션 전용 설정. 이번 표적은 자격증명 헤더가 없고 도구 응답을 폐기함을 재확인 |

제공자별 JSON·거절과 별도 자료 블록은 [네 제공자 합성 회귀](nr-20-provider-loopback.md), 실제 Win32 선택 및 편집 확인은 [채팅 모델 Win32](nr-20-chat-model-win32.md), 활성 채팅·저장 범위는 [채팅 모델 설정](nr-20-chat-model-settings.md)에 있다. [공식 목적지·기관 정책](nr-20-connection-policy.md)과 [G131](nr-20-g131-native-676a0148.md)은 정확 목적지와 리디렉션 금지에 대한 근거다. Wire의 HTTP Host는 WinHTTP가 연결에 지정된 호스트·포트로 구성하며 앱이 사용자 Host 헤더를 받지 않는다. [격리 재시작](nr-20-credential-win32-f9f2639d.md)은 네 슬롯과 채팅 모델 복원 및 확인 취소를 검증했다. 이번 [오프라인 초기화](nr20-r09-provider-slot-init-e094c55d.md)는 손상 Gemini가 다른 제공자 슬롯에 영향을 주지 않음을 보강한다.

네이티브 구조 계약에는 새 미구현 경로를 확인하지 못했다. 한 최신 설치판에서 다섯 경로의 전체 UI·재시작·실제 전송을 묶은 회귀는 이번에 수행하지 않았다. N025·N026·N027은 등록한 OpenAI·Claude·Gemini 계정과 모델 승인 범위, N028은 승인된 기관 HyperCLOVA 서비스 주소·망·권한이 필요하다. 운영 승인과 실응답 증거는 [실계정 준비 조건](nr-20-provider-live-readiness.md)에 연결하며 구조 검증 완료 판단과 분리한다. 실제 자격증명이나 외부 서비스는 조회하지 않았다.

## 다른 격리 경로에서 재현

```powershell
pwsh -NoProfile -File <probe.ps1> -WorkspaceRoot <checkout> -ToolsRoot <tools> `
  -CacheTarget <cargo-target> -WindowsRlib <windows-rlib> -OutputDirectory build/nr20-r09-parameterized
```

[빌드 스크립트](nr20-provider-slot-init-probe.ps1)는 현재 고정 Rust/MinGW와 동일한 캐시 파일 이름을 사용하되 경로를 입력받는다. 폐기 프로필 경로를 `TEMP`, `TMP`, `APPDATA`, `LOCALAPPDATA`에 지정하고 결과 디렉터리에서 `g131.exe --ignored --test-threads=1`을 실행한다. 다른 cwd에서 명시적으로 작업트리·도구·캐시·Windows Rlib를 전달한 빌드와 실행은 종료 0이었다. 초기화·HCX G131·호환 어댑터 4개가 통과했다. `build/nr20-r09-parameterized/test.log` SHA-256 `f1ce685ae5defdd6cfa6eec0cdc72af2d29cd741f89f88b13159f96f5470cc57`.
