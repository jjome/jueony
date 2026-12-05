# Gemini Google 계정 연결

이 문서는 [계정 연결 코드](../../src/model_runtime/google_account.rs), [고정 주소 폼 전송](../../src/model_runtime/google_oauth_transport.rs), [등록별 DPAPI 기록](../../src/model_credentials_google_account.rs), [창 메뉴 처리](../../src/window_google_account.rs)에 대응한다. Claude·HyperCLOVA X는 공급자가 발급한 키로 인증한다. 브라우저 인증은 Google 계정(Gemini)과 [ChatGPT 계정](chatgpt_account.md)(OpenAI 텍스트 요청)에 제공한다. [Google 설치형 앱 OAuth](https://developers.google.com/identity/protocols/oauth2/native-app) · [Gemini API OAuth](https://aistudio.google.com/docs/oauth)

## 자기 계약과 사용 계약

- 등록은 `JUEONY_GOOGLE_DESKTOP_REGISTRATION` 환경 변수가 가리키는 절대 경로의 JSON 파일에서 읽는다. `{client_id, project, client_secret}` 형식과 Google Cloud 콘솔이 내려 주는 데스크톱 클라이언트 파일(`installed`)을 받는다. 다른 인증 서버 주소가 적힌 파일은 거절한다. 변수가 없으면 연결 메뉴는 안내만 표시한다.
- 연결은 사용자가 네 주소(동의 화면, 토큰 교환, 철회, Gemini API)와 요청 권한을 확인하고 승인한 뒤에만 시작한다. 기관 전송 정책(`JUEONY_INSTITUTION_POLICY`)이 설정된 환경에서는 연결·갱신을 시작하지 않는다.
- 동의 링크는 PKCE S256 challenge와 임의 state를 싣고 기본 브라우저에서 연다. 돌아오는 응답은 127.0.0.1의 일회용 포트에서 한 번만 받는다. 계정 비밀번호는 편집기에 입력하지 않는다.
- 토큰 교환·갱신·철회는 `https://oauth2.googleapis.com/token`과 `/revoke` 두 주소에만 보낸다. 호출자는 호스트, 경로, 헤더를 지정할 수 없다. 주소 이동·쿠키·자동 인증을 끄고 응답은 8 KiB까지 읽는다. 오류 응답의 본문 문구는 화면이나 오류 값에 싣지 않는다.
- 받은 access token과 refresh token은 등록(client ID와 할당량 프로젝트)별 파일에 현재 Windows 사용자 DPAPI로 보호해 저장한다. 공급자 API 키 슬롯과 파일·엔트로피가 다르고, 계정 토큰은 키 슬롯에 쓸 수 없다.
- 결과 저장은 시작할 때 본 암호문 지문과 현재 지문이 같을 때만 한다. 다른 창이 같은 연결을 저장하거나 삭제했으면 늦게 도착한 결과를 버리고 Google에 철회를 요청한다. 연결을 시작한 창·탭·업무가 바뀐 경우도 저장하지 않는다.
- Gemini 요청은 저장된 API 키가 있으면 키를 쓴다. 키가 없고 계정이 연결돼 있으면 `Authorization: Bearer`와 `x-goog-user-project`로 보낸다. 기관 전송 정책이 설정돼 있으면 계정 토큰을 쓰지 않는다.
- 창 스레드는 저장된 토큰의 유효 기간만 확인하고 네트워크를 기다리지 않는다. 만료 5분 전부터는(에이전트 실행 최대 180초를 덮는 여유) 저장된 refresh token으로 갱신하는 작업 스레드를 하나만 띄우고 다시 요청하라고 안내한다. 갱신이 실패하면 다음 요청에서 그 이유를 한 번 보여 준다. refresh token이 없으면 다시 연결하라고 안내한다.

## 로컬 IPR

1. 등록과 정책을 확인하고 승인 창을 띄운다. 승인하면 수신 포트를 열고 브라우저를 연다.
2. 작업 스레드가 돌아온 code를 한 번 교환한다. 취소, 거절, 3분 만료에서는 수신 포트를 닫고 기록을 만들지 않는다.
3. 창 스레드가 소유 범위와 저장소 지문을 다시 확인한 뒤 DPAPI 기록을 원자적으로 게시한다.
4. 해제는 Google 철회 응답을 확인한 뒤 기록을 지운다. 철회를 확인하지 못하면 사용자에게 이 PC의 기록만 지울지 묻는다.

시험은 합성 등록과 합성 토큰만 쓴다. 저장소·기록·응답 해석 시험은 임시 폴더와 실제 DPAPI에서 돌고, 브라우저 복귀와 토큰 교환·갱신·철회는 `model-loopback-tests`의 127.0.0.1 모의 서버로 돈다. 메뉴 흐름은 격리 Win32 데스크톱 시험(`native-isolated-desktop-tests`와 `model-loopback-tests`를 함께 켠 빌드)이 실제 메뉴 처리·메시지 상자·작업 스레드로 돌린다. 이 빌드에서만 `route_to_loopback_for_desktop_tests`가 토큰·철회 주소를 127.0.0.1로 바꾼다. 실제 Google 계정 동의는 [검수 절차](../../../../docs/evidence/native-rust/impl-nr20-accounts-20261201.md)에 따라 사용자가 실행한다.
