# NR-17 R05 · 보호 원본 열기와 기존 복구 보존

고정 기준 d436c6ad5 위에 ad7533028, de6ff8b77을 순서대로 적용했다. 격리 기준은 e758d4b57 (앞선 체리픽 12e2ff206)이다.

정규 파일 열기와 메모리 열기는 암호 보호 파일을 ProtectedDocument로 거절한다. Host::register는 엔진 열기 성공 뒤에만 문서를 등록하며, Host::open_file도 그 뒤에 파일 바인딩을 추가한다. Preview::open_file 또한 성공 뒤 활성 문서를 바꾼다. 암호 사본 포트의 재열기는 래퍼 내부 검증이며 공개 결과에 편집 문서가 없다. 따라서 현재 제품에서 암호 보호 원본을 암호 입력 후 활성 또는 보관 탭의 dirty 문서로 만드는 진입점은 없다. 업무 수정 잠금에서 같은 오류 타입을 쓰지만 그 값은 열린 문서의 파일 암호 상태가 아니다.

활성 WindowState::poll_auto_recovery와 비활성 DocumentTabSession::poll_parked_recovery가 모두 Preview::recovery_snapshot을 거쳐 DraftSnapshot::capture의 평문 encode_document를 사용한다. 향후 암호 열기를 연결할 때 최소 실제 변경은 문서 등록 시 문서 인스턴스에 원본 보호 상태를 명시하고 공통 DraftSnapshot::capture에서 평문 인코딩 전 거절하는 것이다. 인스턴스 상태는 탭 이동과 Undo 이후에도 지속되어야 한다. 별도 사본 저장은 평문 원본의 보호 상태나 정상 복구본을 바꾸지 않는다. 기존 원본을 보호 저장으로 전환하는 경우에만 동일 문서의 기존 평문 기록과 진행 중 게시를 폐기·차단하는 별도 계약이 필요하다. 이번에는 도달 불가능한 상태에 제품 분기를 추가하지 않았다.

Windows GNU 소형 파일 흐름에서 HWP/HWPX 두 건 통과(1.26초). 각각 일반 dirty 원본의 기존 복구본을 게시한 뒤 별도 암호 사본 생성, 파일과 바이트 열기의 보호 거절, 기존 복구 ID 및 새 편집기 복구 내용, 원본·암호 사본 바이트, Undo 후 원본 저장을 확인했다. 실제 암호 입력 편집, 탭 이동·자동 타이머, 기존 원본의 보호 저장 전환은 실행하지 않았다.

build/r05-protected-open/file-flow.ps1 · Windows GNU 1.93.1, 읽기 전용 의존성 캐시, 단일 소형 파일 흐름 링크. 실행 로그 file-flow.log SHA-256 1d85c40c419bef7cccebd4dea86271287bfc6daa905030903d48e5e0706aeb6c. HWND나 제품 실행 파일은 링크하지 않았다.
