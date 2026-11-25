# NR-16/22 참고 자료 선택 행의 연결 관리

기준 `39e246c4`. 참고 자료 영역에서 Ctrl+F6으로 목록에 들어가 화살표로 행을 선택하고 Enter로 관리 창을 연다. 더블클릭도 같은 명령을 호출한다. 목록에서 Esc는 문서 창으로 포커스를 돌린다. 연결이 아직 없다면 기존 **업무 관리**에서 참고 파일 또는 폴더를 연결할 수 있다.

선택 행의 업무 ID, 스냅샷 리비전과 파일·폴더 ID를 새 저장소 상태와 대조한다. 일치하면 해당 ID가 미리 선택된 기존 파일 또는 폴더 관리 창을 연다. 관리 창의 연결·재연결·해제 서비스를 공유한다. 변경이 있었던 행은 거절하고 새 목록을 표시한다. 왼쪽 목록이 원본을 직접 열거나 재귀 열거하지 않으며 검색 자동 갱신에는 새 처리를 추가하지 않았다.

검증은 Windows GNU 1.93.1 오프라인 기존 캐시와 폐기용 프로필을 사용한다. `build/rhwp-wrap/nr16-reference-management-39e246c4/build.ps1`을 실행한 다음, 별도 데스크톱을 만들 수 있는 셸에서 `TEMP`·`TMP`를 해당 출력의 `profiles`로 지정해 아래 표적을 실행한다.

```powershell
& "$out/window.exe" --exact window::window_chat_pane::reference_pane::tests::reference_pane_reloads_scoped_ids_and_stays_separate_from_work_tree --nocapture --test-threads=1
```

격리 Win32 표적 2건 통과. 목록에 포커스를 놓고 Enter를 보냈을 때 실제 폴더 창과 두 번째 파일이 미리 선택된 실제 파일 창이 열렸다. 양쪽 창을 취소하고 기존 등록을 확인했다. 활성 업무 변경 및 같은 업무에서 선택 행이 이미 해제된 경우 진입을 거절하고 최신 행으로 바뀌었다. 파일 해제 뒤에는 다시 연 목록과 검색 소스가 사용하는 등록 목록·읽기 경로에서 해당 ID가 사라졌고, 이웃 등록과 외부 원본 바이트는 유지됐다. 기존 폴더 모달의 연결·탐색·해제 확인 회귀도 통과했다. 실제 재연결 파일 선택기와 자동 검색 갱신은 이 표적에서 실행하지 않았다. 원시 로그는 `reference-management.log`와 `folder-management-regression.log`다.
