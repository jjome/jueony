# NR-20 Windows Gemini GenerateContent 검증

2026-11-24 · Windows x64 GNU

Gemini GenerateContent는 승인한 모델과 프롬프트를 Google의 고정 TLS 주소로 보낸다. 검증된 모델 이름을 요청 경로에 사용하며 API 키는 `x-goog-api-key` 헤더와 별도 Windows DPAPI 슬롯으로 처리한다. [Gemini 제공자 계약](../../../apps/editor-native/.dosa/model_runtime/gemini.md) · [Google GenerateContent](https://aistudio.google.com/api-reference/generate-content/generate-content)

Windows 기본 검사 14개와 합성 루프백 9개가 통과했다. 안전 필터, 빈 응답·출력 제한·취소, 다른 두 공급자와 인증 헤더 및 키 파일의 분리를 확인했다. `build/rhwp-wrap/gemini-runtime-probe/localhost-final.log` SHA-256은 `f28b8a0cb2582f902205ded1db873d8fc1de397de5154c6a6e7b28700453c894`다. 실제 Gemini 계정 호출과 앱 모델 선택은 후속 범위다.
