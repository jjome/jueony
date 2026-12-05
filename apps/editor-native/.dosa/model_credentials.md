# Windows 모델 API 키 보관

이 문서는 [DPAPI 키 저장 코드](../src/model_credentials.rs)에 대응한다. 설정 서비스가 지정한 전용 절대 경로에서 공급자별 키를 현재 Windows 사용자 계정으로 보호한다. OpenAI Responses, Claude Messages, Gemini GenerateContent와 HyperCLOVA X는 `openai-responses.dpapi`, `anthropic-messages.dpapi`, `gemini-generate-content.dpapi`, `hyperclova-chat-completions.dpapi`에 각각 보관한다.

## 자기 계약과 사용 계약

- `CredentialStore::open`은 호출자가 준비한 전용 폴더를 열고, `set`, `get`, `delete`는 선택한 공급자의 고정 파일에 적용한다. 파일 이름과 DPAPI 추가 엔트로피는 공급자 슬롯에서 결정한다.
- `set_if_absent`는 빈 슬롯에만 게시한다. 슬롯에 파일이 있거나 게시 중에 생기면 그 파일을 두고 `false`를 반환한다. [이전 실행기 키 가져오기](model_runtime/legacy_connections.md)가 사용한다.
- Windows DPAPI를 현재 사용자 범위로 호출한다. 디스크에는 버전 표시와 DPAPI로 보호된 바이트만 쓴다. 내부 체크섬으로 앱용 데이터와 공급자 범위를 검증하고 복원 결과를 `ApiKey`로 전달한다. [Windows DPAPI 보호](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata) · [Windows DPAPI 복원](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptunprotectdata)
- 연결된 Google 계정의 토큰은 같은 폴더의 등록별 파일(`google-desktop-account-v2-<지문>.dpapi`)에 따로 보관한다. 공급자 키 슬롯은 계정 토큰 저장을 거절한다. [Google 계정 연결](model_runtime/google_account.md)
- 연결된 ChatGPT 계정의 토큰은 `chatgpt-account-v1.dpapi`에, 설치 ID와 발급 client ID는 `chatgpt-agent-v1.dpapi`에 따로 보관한다. 보호 데이터 최대 크기는 계정 기록을 담도록 8 KiB다. [ChatGPT 계정 연결](model_runtime/chatgpt_account.md)
- 파일 오류와 손상은 오류 분류로 반환한다. 오류에는 운영 파일 경로, 주소 또는 키 문자열을 담지 않는다. 복원 버퍼는 사용 후 지운 다음 Windows API로 해제한다. [모델 실행 계약](model_runtime/mod.md)

## 로컬 IPR

1. 보호된 데이터를 같은 폴더의 새 임시 파일에 쓰고 동기화한다.
2. 임시 파일을 다시 읽고 DPAPI 복원 결과를 검증한 뒤 이름을 바꿔 게시한다. 실패하면 이전 파일을 보존한다.
3. 삭제는 설정 서비스가 명시적으로 선택한 공급자 슬롯에만 적용한다. 디렉터리나 재분석 지점이 키 파일 자리를 차지하면 설정 서비스에 오류를 반환한다.

테스트는 전용 임시 경로에서 합성 키 저장·복원·교체·삭제, 다른 프로세스 재시작, 손상과 공급자 범위 불일치, Windows 공유 잠금에 의한 실제 교체 실패를 다룬다.
