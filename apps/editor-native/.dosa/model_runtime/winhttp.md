# Windows 모델 HTTP 요청

이 문서는 [WinHTTP 전송 코드](../../src/model_runtime/winhttp.rs)에 대응한다. 각 공급자의 공식 호스트 포트 443을 Windows TLS 인증서 검증으로 연결한다. UI에 표시하는 전송 확인 주소는 이 코드에서 생성한다. 시험 전용 주소는 루프백 IPv4와 설정한 포트다. [WinHTTP 요청 열기](https://learn.microsoft.com/en-us/windows/win32/api/winhttp/nf-winhttp-winhttpopenrequest)

## 자기 계약과 사용 계약

- 요청은 직접 연결을 사용하고 주소 이동, 쿠키와 자동 인증을 끈다. OpenAI와 HyperCLOVA X는 Bearer 인증을, Claude는 `x-api-key`와 API 버전을, Gemini는 `x-goog-api-key`를 사용한다. 연결된 Google 계정의 토큰은 Gemini에만 `Authorization: Bearer`와 `x-goog-user-project`로 보내고 다른 공급자 요청에서는 거절한다. HTTP 오류에는 상태 코드만 반환한다. 응답 본문은 2 MiB까지 읽는다. [WinHTTP 옵션](https://learn.microsoft.com/en-us/windows/win32/winhttp/option-flags) · [Google 계정 연결](google_account.md)
- 연결된 ChatGPT 계정의 토큰은 `post_event_stream` 하나로만 보낸다. 이 경로는 OpenAI Responses만 받고 `Accept: text/event-stream`과 같은 형식의 응답을 요구한다. JSON 경로에 계정 토큰이 오면 연결 전에 `AccountUnsupported`로 거절한다. [ChatGPT 계정 연결](chatgpt_account.md)
- 실계정 검수 실행이 켠 스레드에서만 HTTP 상태와 공급자의 요청 ID 헤더, 응답 본문의 식별자를 기록한다. 제품 요청 경로는 이 기록을 켜지 않는다.
- 비동기 상태 콜백을 사용하는 작업 스레드는 취소 또는 전체 시간 초과 시 요청 핸들을 닫는다. 전송 버퍼는 WinHTTP가 마지막 핸들 닫기 콜백을 보낼 때까지 보관한다. [WinHTTP 보내기](https://learn.microsoft.com/en-us/windows/win32/api/winhttp/nf-winhttp-winhttpsendrequest) · [WinHTTP 상태 콜백](https://learn.microsoft.com/en-us/windows/win32/api/winhttp/nc-winhttp-winhttp_status_callback)

## 로컬 IPR

1. 세션, 연결과 요청을 구성하고 요청 전용 버퍼와 콜백 수신부를 등록한다.
2. 전송 완료와 헤더 수신을 기다리고, 성공 상태에서 정해진 크기의 본문 읽기를 반복한다.
3. 응답 완료 또는 오류에서 핸들을 닫고, 마지막 콜백에서 버퍼를 해제한다.
