# NR-20 Windows 모델 공급자 선택·전송 확인 검증

2026-11-24 · Windows x64 GNU 릴리스

AI 메뉴에서 OpenAI·Claude·Gemini·HyperCLOVA X를 각각 선택한다. 전송 확인 창은 실제 요청을 만드는 로직의 전체 HTTPS 주소, 선택 모델과 사용자가 확인한 문장을 표시한다. 공급자별 세션 설정과 DPAPI 키를 분리하며, 명시적으로 전송을 선택한 뒤에 작업 스레드를 시작한다. [요청 창과 확인 계약](../../../apps/editor-native/.dosa/model_dialog.md) · [모델 작업](../../../apps/editor-native/.dosa/model_job.md)

Windows 릴리스 바이너리 검사 77개가 통과했다. 별도 Windows 프로브의 14가지 시나리오와 실제 소유 모달 22개에서는 네 공급자 모델, 전체 목적지, 한글 문장, 기본 취소 및 명시 승인, 양쪽 문구 검토와 변조 거절을 확인했다. 프로브는 합성 키만 사용했으며 외부 서비스 호출을 하지 않았다. [OpenAI 연결](nr-20-openai-runtime.md) · [Claude 연결](nr-20-claude-runtime.md) · [Gemini 연결](nr-20-gemini-runtime.md) · [HyperCLOVA X 연결](nr-20-hyperclova-runtime.md)

`build/rhwp-wrap/test-editor-provider-window.log` SHA-256은 `b31f21c647ecdedbee2e92b5f3df5e3d6064f39d447dba5262de76dcf6b2d886`이며 `model-provider-dialog-probe/modal.log`는 `36d7e6014c352da61c1e9d16e741e170b3b7781c7d7d59035c5c73accec28999`다. 공급자별 실계정 호출과 업무 채팅 이력 연동은 후속 범위다.
