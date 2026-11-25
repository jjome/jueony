# NR-04 G019 한글 조합 중 Agent 적용 경계

기준 `6d8d408b`. 합성 HWP·HWPX에 별도 본문과 일반 2×2 표를 만든다. 실제 Win32 승인 창에서 본문 점 책갈피 또는 표 제목행 반복 변경을 승인하고, 게시된 편집 메시지를 처리하기 전에 스크립트 TSF 조합을 시작한다. 조합 중에는 모델 메뉴 요청과 예약된 적용의 차단, 본문 탭 전환 또는 이웃 셀 이동 지연, 원문·리비전·TSF 스테이징 유지와 적용 메시지 재사용 거절을 확인한다. 조합을 확정한 뒤 먼저 Undo로 한글 입력만 한 단계 기록됐는지 확인한다. 두 번째 승인에서는 종료 콜백을 받은 뒤 TSF 업데이트 메시지보다 먼저 Agent 메시지를 디스패치해, 확정 대기 입력을 보호해야 하는 경계를 재현한다. 공급자 호출이나 입력 언어 설정 변경은 없다.

고정 오프라인 Windows GNU 캐시에서 `build/rhwp-wrap/g019-agent-tsf-6d8d408b/wrapper.ps1` 및 `build.ps1`을 사용한다. 별도 데스크톱 생성이 가능한 셸에서 `TEMP`·`TMP`를 해당 출력의 `profiles`로 지정하고 아래 표적을 실행한다.

```powershell
& "$out/window.exe" --exact window::g019_test::g019_agent_approval_does_not_apply_during_tsf_composition --nocapture --test-threads=1
```

보정 전 `g019-agent-pending-repro.log`에서 HWP 일반 셀의 조합 종료 직후 제목행 반복이 먼저 적용됐다. TSF 업데이트를 처리하기 전 리비전이 2에서 3으로 바뀌고 선택이 셀에서 본문으로 이동했다. 예약 승인 소비 시 기존 게이트에 TSF 활성 잠금 및 `document_change_ready` 검사를 넣어 이 경계를 차단했다. 적용 순서·메시지 큐는 유지한다.

보정 후 오프라인 Windows GNU 앱 링크와 격리 Win32 표적 1건이 통과했다. `g019-agent-final.log`에 HWP/HWPX 각 본문·셀 네 사례가 기록됐다. 조합 중 요청 및 큐 적용, 조합 종료 뒤 미반영 상태의 큐 적용을 모두 거절했다. 조합 중 본문 탭·이웃 셀 이동을 지연했고, Agent는 TSF 스테이징·리비전·원본 바이트를 바꾸지 않았다. 사용자가 확정한 한글만 한 번 반영됐으며 한 번의 Undo로 돌아왔다. 재현 로그와 최종 링크는 `g019-agent-pending-repro.log`, `link-final.log`에 있다. 물리 두벌식 입력·설치본은 미실행이다.
