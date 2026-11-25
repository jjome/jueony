# NR-16/22 참고 자료 키보드와 재연결 검수

기준 `f24cdfbd`. Ctrl+F6을 받을 수 있는 조건을 목록 포커스 처리와 TSF 사전 라우팅이 공유한다. 목록이 보이고 파일 모달이나 한글 조합이 없을 때만 Ctrl+F6을 문서 창의 명령으로 보낸다. 기존 Ctrl+Shift+F6과 Ctrl+Tab 분기는 유지한다.

기존 파일·폴더 재연결은 선택창에 들어가기 전 캡처한 업무 리비전과 재연결 직전 저장소의 활성 업무를 비교한다. 이 계약을 재사용한다. 합성 표적은 Win32 큐에 Ctrl+F6을 게시하고 TSF 라우팅 및 실제 창 디스패치를 거친다. Shell 파일·폴더 선택기는 기존 이벤트 드라이버로 열며 취소, 선택, 실제 선택창이 열린 상태에서 다른 업무로 갔다 돌아오기까지 포함한다. 양쪽 파일 형식과 폴더 경로의 원본 바이트, 등록 ID, 이전 인용 거절을 검사한다.

Windows GNU 오프라인 기존 캐시의 `build/rhwp-wrap/nr16-reference-tsf-f24cdfbd/build.ps1`, `check.ps1`, `link-only.ps1`을 사용한다. 별도 데스크톱을 만들 수 있는 셸에서 `TEMP`와 `TMP`를 출력 폴더의 `profiles`로 설정하고 다음 표적을 실행한다.

```powershell
& "$out/window.exe" --exact window::window_chat_pane::reference_pane::tests::reference_pane_reloads_scoped_ids_and_stays_separate_from_work_tree --nocapture --test-threads=1
```

격리 Win32 표적 1건 통과. 메시지 큐에서 Ctrl+F6을 꺼낸 뒤 스크립트 TSF 조합 중에는 문서 포커스를 유지했고, 조합 확정 뒤에는 목록으로 이동했다. Ctrl+Tab이 원래 탭과 한글 입력을 복원하는 것도 확인했다. 초기 실제 창 실행에서 문단 들여쓰기 처리기가 이 키를 먼저 소비하던 원인을 확인해, 목록이 보이는 경우에만 참고 자료 처리를 먼저 적용했다. 실제 Shell 선택창에서 파일과 폴더 각각 취소, 성공, 업무를 전환하고 돌아온 뒤 확인한 경우의 거절을 검증했다. HWP/HWPX 원본 바이트, 등록 ID, 다시 연결된 파일·폴더의 새 읽기 결과, 이전 폴더 인용 거절을 확인했다. 원시 로그는 `reference-tsf-relink.log`, `paragraph-shortcut-conflict.log`, `link.log`다. 물리 키보드·한글 IME 입력 및 정규 설치본은 미실행이다.
