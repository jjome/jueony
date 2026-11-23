# NR-18 Windows 업무·채팅 상태 저장 검증

2026-11-23 · Windows x64 GNU

업무와 채팅은 별도의 식별자와 활성 선택을 사용한다. 각 채팅의 기록을 저장하고 다른 업무를 연 뒤 마지막 선택을 복원한다. 앱 라이브러리 검사 5개에서 업무·채팅 재열기와 데이터 분리, 유효하지 않은 스키마·소유 관계·크기 거절을 검증했다. Windows의 실제 파일 교체 잠금에서 변경 전 상태와 바이트가 유지됐다. 별도 프로세스가 저장 잠금을 쥐고 있는 동안 다른 저장이 대기 상태를 반환하고 잠금 해제 뒤 재개되는 것도 확인했다. [업무 모델](../../../apps/editor-native/.dosa/workspaces/model.md) · [상태 저장소](../../../apps/editor-native/.dosa/workspaces/store.md)

`build/rhwp-wrap/test-editor-workspaces.log` SHA-256은 `b64caa628dcfdca5ebd71a128cd2429de428b9d41488339a2d1202afc61ce152`다. 모든 데이터는 전용 임시 폴더에서 만들었다. Windows 업무 전환 UI, 로컬 폴더 연결과 이전 데이터 이관은 후속 작업이다.
