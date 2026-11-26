# NR-21 N032 업무 전환과 늦은 읽기 제안

기준 `8af124660c35ed7529abc48a21741f1e6d49e7ce`, 공식 257패치. [읽기 제안과 503 재계획](nr-21-n032-openai-read-menu.md), [게시 후 저장 충돌과 중복 완료](nr-21-n032-published-draft-save-conflict.md), [게시 불확실 시 재시도](nr-21-n032-uncertain-publication-retry.md)의 범위를 대조했다.

N032 읽기 제안은 기존에 활성 문서·선택을 검사했지만 요청 중 업무가 바뀌고 문서 탭과 선택이 그대로인 경우를 구분할 수 없었다. 요청 전에 업무 프로필 위치, 활성 업무·채팅 및 저장 리비전을 캡처하고 탭·선택 가드와 함께 전송 직전, 현재 작업 완료 직후, 503 재계획 확인 뒤 다시 대조한다. 업무를 왕복해 같은 업무 ID로 돌아와도 리비전이 다르면 늦은 결과는 표시하지 않는다. 기존 취소, 첫 503의 별도 승인, 단 한 번의 재계획 한도를 사용한다.

HWP·HWPX 정규 메뉴 표적에 합성 localhost 200 응답을 보류하고 다른 저장 핸들에서 업무를 왕복하는 시나리오를 추가했다. 완료 뒤 응답 창 또는 재계획 창이 열리지 않고 편집·Undo·원본 바이트가 유지되는지 검사한다. 기존 정상 응답·503·취소 사례도 같은 표적에 남아 있다.

이번 차수에서는 소스 검토와 `git diff --check`를 수행했다. 릴리스 및 19차 링크 이후 257패치의 격리 앱 바이너리에서 실행할 정확 표적은 아래와 같다. 타입 검사와 Win32 실행은 대기 중이다.

```powershell
& $isolatedExe --exact window::window_model_agent_test::n032_model_replan_test::n032_regular_menu_reads_and_replans_without_document_edits --include-ignored --nocapture --test-threads=1
```
