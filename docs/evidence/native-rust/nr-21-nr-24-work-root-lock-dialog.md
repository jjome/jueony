# NR-21/NR-24 작업 폴더 관리의 수정 금지

기준 41509ead7eda138cec2566ef57f69eb6e6477ef7. 기존 작업 폴더 모달은 연결 여부와 보호 상태를 표시하고 수정 금지와 해제 명령을 제공한다. 명령은 업무 저장소를 새로 읽고 표시했던 루트가 여전히 일치하는지 확인한다. 저장이나 읽기가 실패하면 성공 메시지를 표시하지 않는다. 비어 있거나 상태를 읽지 못한 경우 보호 버튼을 비활성화한다.

기존 Windows 앱 Workspaces 프로필 아래 mutation-locks-<업무 ID>를 사용한다. 기존 CheckedDirectory 경계로 경로를 확인하고 핸들을 유지한다.

오프라인 Windows 소형 서비스 하니스 root-ui-policy.exe mutation --test-threads=1에서 7개 통과했다. 새 표적은 실제 합성 폴더 잠금, 새 서비스 인스턴스 재열기, 다른 업무 격리, 해제 후 재열기, 손상 정책 오류를 확인했다. 로그는 build/nr21-mutation-lock-store/root-ui-policy-tests.log다. 공용 창, 업무 관리 상위 모달 및 저장소 코드는 수정하지 않았다. 변경된 모달의 실제 버튼 구동과 전체 앱 빌드는 후속 검증이다.
