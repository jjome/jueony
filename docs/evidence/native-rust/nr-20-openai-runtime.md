# NR-20 Windows OpenAI Responses 연결 검증

2026-11-23 · Windows x64 GNU

네이티브 앱 라이브러리가 OpenAI Responses 제공자와 모델별 승인 계약을 포함한다. 작업 스레드의 WinHTTP 요청으로 설정한 모델과 사용자가 승인한 합성 한글 입력만 전송했다. `store: false`이며 자동 주소 이동과 쿠키를 사용하지 않는다. [제공자 공개 계약](../../../apps/editor-native/.dosa/model_runtime/mod.md) · [OpenAI 요청 형식](https://developers.openai.com/api/reference/resources/responses/methods/create)

잠금 빌드에서 네트워크를 쓰지 않는 검증 2개, Windows 루프백에서 실제 WinHTTP 검증 6개가 통과했다. 승인 없음·취소·시간 초과, 한글 프롬프트·선택 모델, 응답 크기, 주소 이동 차단과 오류 응답 비노출을 확인했다. 테스트는 고정 루프백 주소와 합성 키를 사용했다. 실제 계정·공개 API 호출, 앱 설정 화면과 다른 모델 공급자는 검증 대기다. [루프백 테스트 실행](../../../apps/editor-native/.dosa/model_runtime/tests.md)

| 로그 | SHA-256 |
| --- | --- |
| `test-editor-model-runtime.log` | `8e4390c48443c8a0314cd93ee66b0cf45c70ebf7be1d855a3a311473e8cb1a34` |
| `test-editor-model-loopback.log` | `5ad995de50d2d5eeaf054e192fabce55f4fb9049c047d2207798a5a21f6c1d34` |

로그 위치는 `build/rhwp-wrap`다.

앱 라이브러리 DPAPI 검사 5개에서 합성 OpenAI 키를 현재 Windows 사용자로 보호하고, 별도 프로세스에서 복원했다. 저장 파일은 평문 없이 읽기 검증을 거친다. 손상·다른 범위의 데이터 거절, Windows 잠금 중 이전 키 보존과 재시도, 지정한 키만 삭제하고 다른 파일은 유지하는 동작을 확인했다. 실제 키와 사용자 설정 폴더는 사용하지 않았다. `build/rhwp-wrap/test-editor-model-credentials.log` SHA-256은 `069d447ef8fb4428381cdc26decdff983f31bdd236a7f166c6b07105f83b702e`다. [DPAPI 저장 계약](../../../apps/editor-native/.dosa/model_credentials.md)
