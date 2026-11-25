# NR-22 N035 · 연결 폴더 변경 알림 경계

기준 `a31054ccd18ca1b3c0cf79f1eab322c797731904`. 기존 제품에 등록된 폴더 알림 작업자는 없다. 현재 선택 자료의 5초 타이머는 `schedule_probe`를 호출하고, 늘어난 요청은 한 번으로 합친다. 원문 확인은 현재 선택 파일에 한하며 두 안정 관측, 파일 ID·SHA, 단계별 64 MiB, 게시 시점의 업무·세대 대조를 유지한다.

합성 임시 폴더에서 `ReadDirectoryChangesW`의 비재귀 overlapped 요청을 직접 실행했다. 길이와 수정 시간을 복원한 내용 변경, 이름 변경에서 이전 이름, 삭제, `CancelIoEx`에 의한 미완료 읽기 종료를 관측했다. 미선택 파일도 디렉터리 알림 자체는 만들기 때문에, 선택 경로와 일치하는 경우에만 제품 확인 작업을 예약해야 한다. 발췌나 원문은 이 하니스에서 읽지 않는다.

기존 `CheckedDirectory`는 경로 구성 요소를 재분석점으로 따라가지 않고 각 조상 핸들을 짧게 유지한다. 디렉터리 핸들이 삭제 공유 없이 열려 있으면 폴더 이름 바꾸기가 실패하고, 해제하면 성공하는 것을 합성 폴더에서 확인했다. 이 핸들을 알림 기간 내내 보유하면 기존 읽기 동작의 잠금 수명이 달라진다. 파일 이름 신호에 사용할 별도 삭제 공유 핸들에는 동일한 검증과 결합을 제공하는 제품 포트가 아직 없다.

제품 연결에 필요한 최소 경계는 짧게 검증한 디렉터리와 새 알림 핸들의 ID를 같은 검증 구간에서 대조하고, 선택한 파일의 정확한 부모만 비재귀로 관찰하는 작업자다. 게시할 때는 이름이나 경로 대신 세대가 묶인 갱신 신호만 UI에 전달한다. 업무·채팅 전환, 승인 철회, 대화상자 종료에서 요청을 취소하고 완료를 회수할 때까지 버퍼를 소유한다. 알림 실패·손실이나 미지원 경로에서는 기존 타이머가 계속 담당하며, 신호를 받았을 때도 기존 `schedule_probe`와 예산·원본 검증을 거친다. 이 포트와 수명이 확보되기 전에는 제품 타이머에 알림을 연결하지 않는다.

```powershell
pwsh -NoProfile -File scripts/Test-NativeReferenceObserverBoundary.ps1
```

Win32 단독 실험 종료 0. 이전 Windows 바이너리 `ce4703395`에서 해당 기준과 동일한 검색·작업자·연결 폴더 모듈을 확인하고 `linked_worker_keeps_message_queue_live_and_rejects_stale_completion`과 `mixed_auto_refresh_reindexes_only_changed_workbook_and_expires_old_results`를 재실행해 2건 통과했다. 새 Rust 링크는 실행하지 않았다. 알림과 제품 UI를 연결한 상태의 응답성, 알림 유실·버퍼 넘침의 통합 회복, 비활성 업무에서의 알림 자체 중단은 미검증이다. 제품 코드 변경은 없다.

- `build/nr22-n035-observer/win32-notify-final.log` SHA-256 `40dbffbd715b4a228037329b7f2cfe56b1b7f2b25b52fa82ff7026dce3fe7e04`
- `build/nr22-n035-observer/fallback.log` SHA-256 `6dec13d7f966f08fef01a2416c0bff5c0b14bfba9e53a4a396f0e720e97470c2`
