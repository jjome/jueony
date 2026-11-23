# NR-18 Windows 업무·채팅 상태 저장 검증

2026-11-23 · Windows x64 GNU

업무와 채팅은 별도의 식별자와 활성 선택을 사용한다. 각 채팅의 기록을 저장하고 다른 업무를 연 뒤 마지막 선택을 복원한다. 앱 라이브러리 검사 5개에서 업무·채팅 재열기와 데이터 분리, 유효하지 않은 스키마·소유 관계·크기 거절을 검증했다. Windows의 실제 파일 교체 잠금에서 변경 전 상태와 바이트가 유지됐다. 별도 프로세스가 저장 잠금을 쥐고 있는 동안 다른 저장이 대기 상태를 반환하고 잠금 해제 뒤 재개되는 것도 확인했다. [업무 모델](../../../apps/editor-native/.dosa/workspaces/model.md) · [상태 저장소](../../../apps/editor-native/.dosa/workspaces/store.md)

`build/rhwp-wrap/test-editor-workspaces.log` SHA-256은 `b64caa628dcfdca5ebd71a128cd2429de428b9d41488339a2d1202afc61ce152`다. 모든 데이터는 전용 임시 폴더에서 만들었다. 이전 데이터 이관은 후속 작업이다.

편집기의 업무 메뉴와 `Ctrl+Shift+W`를 Windows 관리 창에 연결했다. Windows 바이너리 검사 71개 중 실제 모달 검증에서 한글·이모지 이름, 같은 이름의 항목 구별, 업무와 채팅 생성·이름 변경·전환, 종료 후 선택 복원을 확인했다. `build/rhwp-wrap/test-editor-workspace-window.log` SHA-256은 `112a77a065a27ee5fefb51af626dd84c3209bcfa19670716b23a2e1caaea6e8b`다. 실제 사용자의 저장 폴더는 테스트에서 쓰지 않았다. [업무 관리 창](../../../apps/editor-native/.dosa/workspace_dialog.md)

업무 생성·전환·이름 변경 자체의 Windows 완료 조건을 충족했다. 현재 최적화 라이브러리에서 실제 교체 실패 후 이전 상태의 보존 및 다른 프로세스의 경합을 재확인했다. Windows 화면의 전환·재실행은 위 모달 근거를 사용한다.
