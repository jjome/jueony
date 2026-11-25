# NR-25 공식 키트의 업무 CLI v1 가져오기

로컬 main 점검 기준 `ee934f3585431aab3559b7301a88c2c3bfbfc568`, 공식 제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`, 엔진 `2d33cc40da36477e` 256패치. 패키지와 실행 파일 3개 및 엔진 출처를 기존 영수증과 대조했다. 공식 오프라인 키트의 `package/jueony-workspace.exe` SHA-256은 `c581e04962550c1e81e4a8113e968770f9fa31af04fd5d2aa2ca0f51d0e36674`였다. [키트 출처와 전체 지문](nr-25-26b3b61d-installed-section-consent.md)

이전 근거에 적힌 스크래치 원본 경로가 없어 main 고정본의 기존 `Test-NativeWorkspaceExport.ps1`을 새 스크래치에 복사해 실행했다. 재생성한 합성 v1 내보내기의 SHA-256은 이전 기록과 동일한 `a8c9de70f3106e27da226af5ae7d9579d40707b288a5c0c6e00013c69f0f8d65`였다.

- `preview <source>`에서 원본 해시와 업무 두 개를 확인했다. `import <source> <empty-profile> <preview-sha256>`와 별도 프로세스의 `inspect <profile>`가 정상 종료했다. ‘합성 회계’는 활성 업무이고 활성 채팅은 ‘검토’였다. ‘합성 총무’는 비활성 업무이고 활성 채팅은 ‘기록’이었다. 각 업무에 채팅 하나와 원래 메시지 하나가 유지됐다.
- 모두 0인 SHA를 빈 폐기 경로에 넘기자 종료 코드 1로 거절됐고, 폴더는 비어 있었다. 올바른 SHA를 이미 가져온 경로에 넘겨도 종료 코드 1로 거절됐으며 파일 목록과 바이트 해시는 그대로였다. 원본 내보내기와 업무 CLI 지문도 유지됐다. 보존된 `workspaces.json`의 SHA-256은 `cd7842f9488dab7dffbfba2b4b7dd532aca7da2a295505baea55e7233a5dc3aa`다.

로그는 `build/task17/26b3b61d/workspace-v1-cli/` 아래에 있다. `original-harness.log` SHA-256 `09253f291f145f67ce11a56a6610b7745257dd1567005f4ab59b6d84ef8b7269`, `run.log` SHA-256 `bf461b4f17d65df438df3bc16cb4eafbdf5c1801c74dfa1cfbb99246dda44bcb`. CLI는 명시한 폐기 경로만 사용했다. 실제 사용자 프로필·OS 설정·네트워크·새 빌드·새 설치·공용 main·진행 문서·원격 변경은 없었다.
