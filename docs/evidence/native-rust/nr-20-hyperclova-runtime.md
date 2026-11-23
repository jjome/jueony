# NR-20 Windows HyperCLOVA X 연결 검증

2026-11-24 · Windows x64 GNU

HyperCLOVA X는 네이버 클라우드 CLOVA Studio Chat Completions V3의 공식 HTTPS 경로를 사용한다. HCX‑005, HCX‑007, HCX‑DASH‑002의 모델별 요청 필드를 구별한다. 승인 화면에 사용할 주소는 네 제공자의 실제 전송 경로에서 생성한다. Windows 사용자 DPAPI는 HyperCLOVA 키를 별도로 보관한다. [제공자 계약](../../../apps/editor-native/.dosa/model_runtime/hyperclova.md) · [공식 API](https://api.ncloud-docs.com/docs/clovastudio-chatcompletionsv3)

Windows 기본 검사 19개와 실제 WinHTTP 루프백 11개를 통과했다. CLOVA 모델별 경로·인증·한글 프롬프트, 안전 필터와 미완료 응답, 네 공급자의 승인·리디렉션 차단·취소·시간 초과와 기존 키 보존을 확인했다. 실제 서비스와 계정에 호출하지 않았다.

`build/rhwp-wrap/clova-runtime-probe/test.log` SHA-256은 `efa0e1256c47a3ed74bcaadb3b28e84e3538ba5b83fd475d7b3ffcad59ae0c93`이며 `localhost-final.log` SHA-256은 `3b3ae3e4b45694ed36a089a34d8dc8e854eac0ef65f224f8c7bff2bf39074bd6`다.
