# NR-20 Windows Claude Messages 연결 검증

2026-11-23 · Windows x64 GNU

Claude Messages는 사용자가 선택한 모델과 승인한 프롬프트를 고정 TLS 주소로 보낸다. 공식 API 버전 `2026-10-21`과 워크스페이스 범위 API 키를 사용한다. 기존 OpenAI 동작과 키의 저장 위치를 유지하며 Claude는 별도 DPAPI 영역을 쓴다. [Claude 제공자 계약](../../../apps/editor-native/.dosa/model_runtime/anthropic.md) · [Anthropic API 버전](https://platform.claude.com/docs/en/api/versioning)

Windows 기본 검사 10개와 실제 WinHTTP 루프백 검사 7개가 통과했다. 합성 키의 헤더, 한글 프롬프트·선택 모델, 리디렉션 차단, 인증·오류 처리와 취소를 검증했다. DPAPI에서 Claude 키 저장·삭제가 기존 OpenAI 키에 영향을 주지 않는 것도 확인했다. `build/rhwp-wrap/claude-runtime-probe/localhost-final.log` SHA-256은 `476d7a1507ab02c417d8c104306367ddb2c0136a73205200982429d64c77efc0`다. Claude 선택·요청 화면과 실제 계정 연결은 후속 범위다.
