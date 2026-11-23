# Gemini GenerateContent 연결

이 문서는 [Gemini 어댑터 코드](../../src/model_runtime/gemini.rs)에 대응한다.

## 자기 계약과 사용 계약

- `GeminiGenerateContent::new`는 Google의 공식 `generativelanguage.googleapis.com` TLS 호스트와 `/v1beta/models/{model}:generateContent`를 사용한다. `ModelSelection::gemini`는 영문자와 숫자 묶음을 점, 밑줄 또는 하이픈으로 이은 모델 이름을 받는다. 경로 구분 문자와 이스케이프 문자는 입력 오류로 처리한다. [GenerateContent 요청](https://aistudio.google.com/api-reference/generate-content/generate-content)
- Gemini 슬롯에서 가져온 API 키는 `x-goog-api-key` 헤더에서만 사용한다. 선택한 모델 이름을 단일 경로 세그먼트로 넣고, 승인한 문장을 첫 사용자 텍스트 조각으로 전달한다. 따로 승인한 인용문은 두 번째 텍스트 조각이다. [Gemini API 키](https://aistudio.google.com/docs/api-key) · [DPAPI 키 보관](../model_credentials.md) · [인용 데이터 형식](reference_data.md)
- 한 후보의 완료 텍스트를 반환한다. 안전 필터, 빈 결과 및 출력 한도에 걸린 응답을 구분한다. 도구 호출이나 다른 종류의 출력은 응답 형식 오류로 처리한다. [GenerateContent 응답과 종료 이유](https://aistudio.google.com/api-reference/generate-content)

## 로컬 IPR

1. 모델 이름과 같은 공급자에 대한 승인을 확인한다.
2. 고정 주소에 사용자 텍스트를 보내고 공통 WinHTTP의 제한과 취소를 사용한다.
3. 프롬프트 및 후보 종료 상태를 확인한다. 완료된 모델 텍스트 조각만 연결한다.

Windows 검증은 합성 키로 모델 경로의 정확한 대소문자와 구분자, 인증 헤더, 한글·이모지 요청, 빈 결과와 안전 필터, 취소 및 리디렉션 거부를 확인한다.
