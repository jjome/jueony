# 실계정 검수 진단

이 문서는 [진단 코드](../../src/model_runtime/live_diagnostics.rs), [응답 메타데이터 기록](../../src/model_runtime/response_observation.rs), [실계정 시험](../../tests/live_provider_accounts.rs)에 대응한다. 제품 요청은 `ModelFailure`만 돌려준다. 실제 계정과 기관망을 검수하는 사람에게는 키 거절, 권한 없음, 할당량, 모델 없음, 망 차단을 구분하는 한 단계가 더 필요하다.

## 자기 계약과 사용 계약

- `classify_failure`는 실패와 관측한 HTTP 상태로 분류한다. 401은 인증 실패, 403은 권한 없음, 402·429는 할당량, 404는 모델 없음, WinHTTP 연결·이름 해석·TLS 실패는 망 차단이다. HyperCLOVA X의 다섯 자리 상태 코드는 앞 세 자리를 HTTP 상태로 본다.
- 응답 기록은 `observe_responses(true)`를 호출한 스레드에서만 켜진다. HTTP 상태, 공급자의 요청 ID 헤더(`x-request-id`, `request-id`, `x-goog-request-id`, CLOVA Studio 요청 ID), 성공 응답 본문의 식별자(`id`, `responseId`)만 남긴다. 128자를 넘거나 영숫자와 `-_.:/=+` 밖의 문자가 있으면 버린다.
- 실계정 시험은 기본 실행에서 제외(`#[ignore]`)되고, `JUEONY_LIVE_ACCOUNT`가 해당 공급자를 지정할 때만 진행한다. 키는 편집기가 저장한 DPAPI 폴더에서, Google 계정은 등록별 기록에서 읽는다. 증거 행에는 키·토큰·요청 본문을 넣지 않는다.

## 로컬 IPR

1. [실행 스크립트](../../../../scripts/Invoke-NativeLiveProviderCheck.ps1)가 공급자·모델·증거 경로를 환경 변수로 넘기고 확인을 받은 뒤 시험을 하나씩 실행한다.
2. 각 시험은 최소 합성 요청, 구조화 교체 호출, 합성 잘못된 키·없는 모델·빈 요청, 전송 전·대기 중 취소와 짧은 시간 제한을 기록한다.
3. 스크립트는 로그와 증거에서 키 모양 문자열을 찾고, 찾으면 위치만 알리고 실패로 끝낸다.
