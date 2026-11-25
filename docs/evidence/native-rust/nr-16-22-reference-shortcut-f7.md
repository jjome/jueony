# NR-16/22 참고 자료 포커스 키 충돌 보정

기준 후보 `508b539f30876b83fd0c3010f59fb4342c05a5cd` 위의 후속 변경이다. 창, TSF 사전 라우팅, 메뉴와 문단 키를 대조했다. **Ctrl+Shift+F7**을 참고 자료 목록의 포커스 키로 사용한다. Ctrl+F6은 목록이 열려 있어도 문단 첫 줄 들여쓰기에 사용한다. Ctrl+Tab은 기존 탭 전환을 유지한다. 새 키는 가시 목록과 조합 중이 아닌 상태에서 포커스를 옮긴다.

제품 메시지 펌프의 디스패치 함수를 시험도 사용한다. Win32 큐로 게시한 키로 TSF 조합 중 초점 유지, Ctrl+F6의 직렬화된 들여쓰기 200단위 증가, Ctrl+Shift+F7의 목록 초점 이동과 Ctrl+Tab의 문서 전환을 확인한다. 파일·폴더 Shell 재연결, 취소, 업무 전환 중 거절 및 원본 보존은 같은 표적에서 연속 실행한다.

`build/rhwp-wrap/nr16-reference-shortcut-f7/link-only.ps1`로 Windows GNU 오프라인 캐시를 사용한다. 출력의 `profiles`를 `TEMP`·`TMP`로 지정하고 별도 데스크톱 생성이 가능한 셸에서 다음 표적을 실행한다.

```powershell
& "$out/window.exe" --exact window::window_chat_pane::reference_pane::tests::reference_pane_reloads_scoped_ids_and_stays_separate_from_work_tree --nocapture --test-threads=1
```
`reference-shortcut-f7.log`의 격리 Win32 표적 1건 통과. Windows GNU 링크도 통과했다. 물리 키보드·한글 IME 및 정규 설치본은 미실행이다.
