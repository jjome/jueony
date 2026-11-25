# NR-16/22 왼쪽 참고 자료 목록

기준 `88df8a80`. 왼쪽 업무 영역의 기존 작업 문서 트리 아래에 **참고 자료 · 읽기 전용**을 표시한다. 현재 업무의 `linked_folders`와 `linked_reference_files`에서 타입별 ID, 경로 및 기존 파일 표시명을 읽는다. 폴더 내부 항목이나 문서 내용은 조회하지 않는다. 표시 이름이나 경로가 같아도 ID를 변경하지 않는다.

업무 관리에서 쓰는 기존 연결·해제 경로를 유지한다. 왼쪽 패널 갱신 시 새 업무 스냅샷으로 목록을 교체한다. 별도 Win32 HWND를 사용하며, 가용 높이가 작으면 기존 작업 트리 공간을 보존하기 위해 참고 자료 영역을 숨긴다. 이 목록에는 파일 여는 동작이나 수정·해제 명령이 없다.

Windows GNU 1.93.1 오프라인 캐시로 `build/rhwp-wrap/nr16-reference-pane-88df8a80/build.ps1`을 실행한다. `TEMP`와 `TMP`를 해당 출력 폴더의 `profiles`로 설정하고 별도 데스크톱을 만들 수 있는 셸에서 다음 표적을 실행한다.

```powershell
& "$out/window.exe" --exact window::window_chat_pane::reference_pane::tests::reference_pane_reloads_scoped_ids_and_stays_separate_from_work_tree --nocapture --test-threads=1
```

오프라인 빌드와 격리 Win32 표적 2건이 통과했다. 새 표적에서 두 업무의 폴더·파일 ID와 한글 표시 이름, 업무 전환과 연결 해제 뒤 목록 교체, 하위 파일과 작업 문서가 참고 목록에 나타나지 않는 동작, 실제 두 컨트롤의 배치 분리, 합성 원본 바이트 및 미바인딩 상태 유지, 패널 닫기 때 컨트롤 파괴를 확인했다. 같은 바이너리에서 기존 HWP/HWPX 작업 문서 트리의 수정 금지 및 오래된 행 거절 표적도 통과했다. 원시 로그는 `reference-pane.log`, `work-tree-regression.log`, `build.log`다. 정규 설치본과 전체 검사는 미실행이다.
