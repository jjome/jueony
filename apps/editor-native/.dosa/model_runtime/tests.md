# Windows 모델 연결 검증

[Windows 테스트](../../src/model_runtime/tests.rs)는 WinHTTP에서 합성 서버로 요청을 직접 전송한다. 서버는 `127.0.0.1`의 임의 포트에서만 실행하고 인증에는 시험용 문자열을 사용한다.

- OpenAI Responses, Claude Messages, Gemini GenerateContent와 HyperCLOVA X의 경로, 인증·버전 헤더와 정확한 모델 ID를 확인한다. HyperCLOVA X는 모델별 출력 토큰 필드도 확인한다. 한글, 이모지와 줄바꿈을 포함한 요청 및 완료 텍스트를 비교한다.
- 승인 불일치와 미승인, 시작 전 취소, 입력 크기 및 시간 조건을 검사한다. 주소 이동과 수신 제한을 확인하고 인증, 요청 한도, 본문 형식과 거절 오류를 검증한다.
- 응답의 일부를 받은 상태에서 취소하거나 기다린 시간이 끝나면 로컬 연결이 닫히고 콜백 버퍼가 해제되는지 확인한다.

기본 테스트는 네트워크 없이 승인 주소와 취소, 응답 형식 및 공급자별 DPAPI 키 분리를 확인한다. Windows 루프백 소켓을 열 수 있는 환경에서는 앱 Cargo 테스트의 `--features model-loopback-tests`를 켜고 `model_runtime::tests` 필터와 `--include-ignored`를 사용한다. 이 실행에는 합성 포트 검증 11건이 포함된다.
