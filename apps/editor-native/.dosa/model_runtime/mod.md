# 모델 공급자 실행 계약

이 문서는 [Rust 모델 제공자 계약](../../src/model_runtime/mod.rs)에 대응한다. 모델 선택, 외부 연결 승인, 요청, 결과, 취소와 오류를 편집기와 제공자 사이에서 전달한다.

## 자기 계약과 사용 계약

- 설정 서비스는 사용자가 선택한 공급자와 모델로 `ModelSelection`을 만든다. 사용자 확인을 받은 뒤 같은 선택에 대해 `NetworkConsent`를 만든다. 설정 변경 또는 연결 철회 시 호출자는 승인 교체와 진행 요청 취소를 처리한다.
- `ModelSelection::destination`은 선택한 모델의 공식 전송 주소를 반환한다. 연결 확인 화면과 WinHTTP는 같은 호스트 및 경로 구성을 사용한다.
- `ProviderPort::generate`는 작업 스레드에서 직접 전달한 문자열을 전송한다. 입력은 UTF-8 128 KiB 이하이며 요청 전체의 시간 제한은 120초 이하다. `Cancellation`은 호출 진행 중에도 다른 스레드에서 설정할 수 있다.
- `ProviderPort::generate_with_references`는 별도로 검토하고 승인한 인용문을 소비한다. 워커에서 모델·공식 주소와 프롬프트 전송 승인을 확인한 뒤 인용 데이터를 사용자 역할의 별도 텍스트 블록으로 전달한다. [인용 데이터 연결](reference_data.md)
- `ApiKey`는 헤더 제어 문자와 공백을 거부하고 소유 메모리를 해제할 때 지운다. 키의 디버그 표시와 결과의 디버그 표시에서 비밀 또는 응답 텍스트를 가린다. `ModelFailure`는 분류와 필요한 숫자 오류 코드만 전달한다.

## 로컬 IPR

1. 연결 승인이 선택한 모델과 일치하는지 확인한다.
2. 제공자 어댑터로 요청을 인코딩하고 시간 제한 및 취소를 전달한다.
3. 제공자가 완료한 텍스트와 선택한 모델을 반환한다. 연결 계정 보관, 문서 문맥 승인과 편집 명령 실행은 호출 서비스의 계약이다.

[OpenAI Responses 어댑터](openai.md) · [Claude Messages 어댑터](anthropic.md) · [Gemini GenerateContent 어댑터](gemini.md) · [HyperCLOVA X 어댑터](hyperclova.md) · [WinHTTP 연결](winhttp.md) · [Windows 검증](tests.md)

### N045 전송과 편집의 승인 경계

[Window 요청 준비](../../src/window.rs#L1105)는 기관 정책을 요청에 적용하고, [업무 채팅 승인](../../src/window.rs#L1141)은 현재 업무·채팅과 선택 모델에 연결된 전송 동의를 확인한다. N004·A051의 도구 응답과 A049의 로컬 검토는 [편집 계약](../agent_review.md)의 별도 적용 경계를 따른다. N031 선택 읽기는 로컬 결과에만 쓰인다. [N045 검증](../../../../docs/evidence/native-rust/nr-25-n045-local-closeout.md)
